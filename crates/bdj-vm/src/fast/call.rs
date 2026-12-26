//! Calls that leave the dispatch loop: host entries, natives, synchronized
//! methods, methods on the checked tier, and monitor instructions.
#![allow(unsafe_code)] // Moves arguments between register windows.

use std::sync::Arc;

use super::body::{Callee, FastFrame};
use super::exec::{copy_args, execute};
use super::flow::Kind;
use super::op::{CallArgs, Op};
use crate::error::{JavaFault, Thrown, Trap, VmError};
use crate::interp::Machine;
use crate::leaf::{Leaf, LeafFn, MAX_ARGS};
use crate::monitor::MonitorGuard;
use crate::objects::KIND_CLASS;
use crate::resolve::{ClassEntry, MethodData};
use crate::values::Value;
use bdj_classfile::AccessFlags;

pub(super) enum Entered {
    /// The callee ran; its result is in the caller's register.
    Done,
    /// The callee's frame is on top, ready to run.
    Pushed,
}

impl Machine {
    /// Run a method that has code from the host, a native or the checked tier.
    pub(crate) fn run_method(
        &mut self,
        owner: &Arc<ClassEntry>,
        method: &Arc<MethodData>,
        args: &[Value],
    ) -> Result<Option<Value>, VmError> {
        let _hold = self.mem.hold();
        let _own = self.mem.own();
        self.fast.thread = crate::monitor::current_thread();
        self.sync_epoch();
        let callee = self.callee(owner, method);
        self.run_held(callee, args)
    }

    /// [`Self::run_method`] for a known callee.
    pub(super) fn run_callee(&mut self, callee: *const Callee, args: &[Value]) -> Result<Option<Value>, VmError> {
        let _hold = self.mem.hold();
        let _own = self.mem.own();
        self.fast.thread = crate::monitor::current_thread();
        self.run_held(callee, args)
    }

    fn run_held(&mut self, callee: *const Callee, args: &[Value]) -> Result<Option<Value>, VmError> {
        // SAFETY: callees live as long as their class.
        let c = unsafe { &*callee };
        if c.is_translated() && !self.fast.disabled && args.len() == c.params.len() {
            self.entry_safepoint(args);
            let mut short = [0; 8];
            let mut long = Vec::new();
            let words = if args.len() <= short.len() {
                &mut short[..args.len()]
            } else {
                long.resize(args.len(), 0);
                &mut long[..]
            };
            let typed = c.params.iter().zip(args).zip(&mut *words).all(|((&k, v), word)| match self.to_word(k, v) {
                Some(w) => {
                    *word = w;
                    true
                }
                None => false,
            });
            if typed {
                return self.run_translated(callee, args, words);
            }
        }
        // Untranslatable, or the host passed values that contradict the descriptor:
        // the checked tier faults at the first wrong use.
        let frame = self.build_frame(&c.owner, &c.method, args)?;
        self.run_frame(frame)
    }

    fn run_translated(&mut self, callee: *const Callee, args: &[Value], words: &[u64]) -> Result<Option<Value>, VmError> {
        // SAFETY: callees live as long as their class.
        let c = unsafe { &*callee };
        self.mem.reserve_arena().map_err(crate::objects::heap_fault)?;
        let sync = self.enter_method_monitor(&c.owner, &c.method, args)?;
        if self.depth >= self.max_depth {
            return Err(JavaFault::StackOverflowError.into());
        }
        let entry = self.fast.frames.len();
        let fp = self.push_frame(callee, sync, true);
        // SAFETY: `push_frame` made room for `nregs >= params.len()` registers.
        unsafe { std::ptr::copy_nonoverlapping(words.as_ptr(), fp, words.len()) };
        let mark = self.mem.open_locals(false);
        // SAFETY: the frame was just pushed and the heap is held.
        let result = unsafe { execute(self, entry) };
        self.mem.close_locals(mark);
        self.pop_frames(entry);
        self.carry(&result);
        result.map(|word| c.ret.map(|k| self.to_value(k, word)))
    }

    fn push_frame(&mut self, callee: *const Callee, sync: Option<MonitorGuard>, is_entry: bool) -> *mut u64 {
        // SAFETY: callees live as long as their class.
        let c = unsafe { &*callee };
        let fp = self.fast.reserve(c.nregs);
        self.depth += 1;
        self.fast.frames.push(FastFrame {
            callee,
            ip: c.entry,
            fp,
            sync,
            handler_entries: 0,
            is_entry,
            depth: self.depth as u32,
        });
        fp
    }

    /// Call `callee` from the call op at `ip`. The caller's frame is saved.
    #[inline(never)]
    pub(super) fn enter(&mut self, callee: *const Callee, ip: *mut Op, fp: *mut u64) -> Result<Entered, VmError> {
        // SAFETY: callees live as long as their class.
        let c = unsafe { &*callee };
        if c.method.is(AccessFlags::ABSTRACT) {
            let method = format!("{}.{}{}", c.owner.name, c.method.name, c.method.descriptor);
            return Err(JavaFault::AbstractMethodError { method }.into());
        }
        if c.method.is_native {
            return self.enter_native(c, ip, fp);
        }
        if self.depth >= self.max_depth {
            return Err(JavaFault::StackOverflowError.into());
        }
        if c.is_translated() {
            let sync = if c.method.is(AccessFlags::SYNCHRONIZED) {
                self.guard_call(c, ip, fp)?
            } else {
                None
            };
            let to = self.push_frame(callee, sync, false);
            let caller = &self.fast.frames[self.fast.frames.len() - 2];
            // SAFETY: the registers may have moved; `caller.fp` is current.
            unsafe { copy_args(ip, caller.fp, to) };
            return Ok(Entered::Pushed);
        }
        let mut args = Vec::with_capacity(c.params.len());
        self.read_args(c, ip, fp, &mut args);
        let frame = self.build_frame(&c.owner, &c.method, &args)?;
        let result = self.run_frame(frame)?;
        self.finish_call(c, ip, result)?;
        Ok(Entered::Done)
    }

    /// Enter the monitor of the synchronized method the op at `ip` calls.
    fn guard_call(&mut self, c: &Callee, ip: *mut Op, fp: *mut u64) -> Result<Option<MonitorGuard>, VmError> {
        if c.method.is(AccessFlags::STATIC) {
            return self.enter_method_monitor(&c.owner, &c.method, &[]);
        }
        // SAFETY: an instance call has at least one argument word and register.
        let addr = unsafe { *fp.add(usize::from((*ip.add(1).cast::<CallArgs>()).regs[0])) } as u32;
        let receiver = self.handle_of(addr);
        if addr != 0 {
            if let Some(guard) = self.try_guard_monitor(receiver, self.fast.thread) {
                return Ok(Some(guard));
            }
        }
        self.enter_method_monitor(&c.owner, &c.method, &[Value::Ref(receiver)])
    }

    fn read_args(&self, c: &Callee, ip: *mut Op, fp: *mut u64, out: &mut Vec<Value>) {
        // SAFETY: the argument words name one register per parameter.
        unsafe {
            let regs = (&raw const (*ip.add(1).cast::<CallArgs>()).regs).cast::<u16>();
            for (i, &kind) in c.params.iter().enumerate() {
                out.push(self.to_value(kind, *fp.add(usize::from(*regs.add(i)))));
            }
        }
    }

    /// Store a call's result in the caller's register.
    fn finish_call(&mut self, c: &Callee, ip: *mut Op, result: Option<Value>) -> Result<(), VmError> {
        if let Some(kind) = c.ret {
            let word = result.as_ref().and_then(|v| self.to_word(kind, v)).ok_or_else(|| {
                Trap::StackTypeMismatch {
                    pc: 0,
                    expected: "a result matching the method descriptor",
                    got: result.as_ref().map_or("void", Value::kind_name),
                }
            })?;
            let f = self.fast.frames.last().expect("the calling frame");
            // SAFETY: a call's result register is in the caller's window.
            unsafe { *f.fp.add(usize::from((*ip).a)) = word };
        }
        Ok(())
    }

    fn enter_native(&mut self, c: &Callee, ip: *mut Op, fp: *mut u64) -> Result<Entered, VmError> {
        if let Some(leaf) = c.leaf.get() {
            if self.run_leaf(leaf, c, ip, fp) {
                return Ok(Entered::Done);
            }
        }
        let mut args = self.arg_buffers.pop().unwrap_or_default();
        self.read_args(c, ip, fp, &mut args);
        let result = self.call_native_fast(c, &args);
        args.clear();
        self.arg_buffers.push(args);
        let result = result?;
        self.finish_call(c, ip, result)?;
        self.sync_epoch();
        Ok(Entered::Done)
    }

    /// Whether `leaf` did the call at `ip`.
    #[inline]
    fn run_leaf(&mut self, leaf: LeafFn, c: &Callee, ip: *mut Op, fp: *mut u64) -> bool {
        let mut args = [(Kind::Top, 0); MAX_ARGS];
        // SAFETY: the argument words name one register per parameter, and the result
        // register is in the same window, which a leaf cannot move.
        unsafe {
            let regs = (&raw const (*ip.add(1).cast::<CallArgs>()).regs).cast::<u16>();
            for (i, (arg, &kind)) in args.iter_mut().zip(&c.params).enumerate() {
                *arg = (kind, *fp.add(usize::from(*regs.add(i))));
            }
            let Some(reply) = leaf(&mut Leaf::new(self, args)) else { return false };
            let word = Leaf::word(&reply, c.ret).expect("a leaf replies with its method's return type");
            if c.ret.is_some() {
                *fp.add(usize::from((*ip).a)) = word;
            }
        }
        true
    }

    pub(super) fn call_native_fast(&mut self, c: &Callee, args: &[Value]) -> Result<Option<Value>, VmError> {
        let caller_scope = self.fast.frames.last().map_or(c.owner.scope, |f| {
            // SAFETY: a frame's callee outlives it.
            unsafe { &(*f.callee).owner }.scope
        });
        let scope = match args.first() {
            Some(Value::Ref(r)) if !r.is_null() && !c.method.is(AccessFlags::STATIC) => {
                let class = self.obj_class_id(*r)?;
                match self.class_info(class) {
                    Some(i) if i.kind & KIND_CLASS != 0 => self.receiver_scope(*r),
                    i => i.map_or(caller_scope, |i| i.scope),
                }
            }
            _ => caller_scope,
        };
        let sync = self.enter_method_monitor(&c.owner, &c.method, args)?;
        // SAFETY: no reference into the slot outlives its statement.
        let known = unsafe { &*c.native.get() }.as_ref().map(Arc::as_ptr);
        let f = match known {
            Some(f) => f,
            None => {
                let f = self.find_native(&c.owner, &c.method)?;
                let raw = Arc::as_ptr(&f);
                // SAFETY: as above.
                unsafe { *c.native.get() = Some(f) };
                c.leaf.set(self.find_leaf(&c.owner, &c.method));
                raw
            }
        };
        // SAFETY: if the call redefines natives, the closure is retired, not freed,
        // until no frame is running.
        let result = self.run_native(unsafe { &*f }, &c.owner, &c.method, args, scope);
        drop(sync);
        result
    }

    /// The error an `athrow` of the object at `addr` raises.
    pub(super) fn throw_object(&mut self, addr: u32) -> VmError {
        if addr == 0 {
            return JavaFault::NullPointerException.into();
        }
        let obj = self.handle_of(addr);
        match self.runtime_type_name(obj) {
            Ok(class_name) => VmError::Thrown(Thrown { class_name, obj: Some(obj), trace: Vec::new() }),
            Err(e) => e.into(),
        }
    }

    /// Leave the monitor the synchronized method on top holds.
    #[inline(never)]
    pub(super) fn leave_method_monitor(&mut self) {
        drop(self.fast.frames.last_mut().and_then(|f| f.sync.take()));
    }

    pub(super) fn enter_object_monitor(&mut self, addr: u32) -> Result<(), VmError> {
        if addr == 0 {
            return Err(JavaFault::NullPointerException.into());
        }
        let obj = self.handle_of(addr);
        if !self.try_enter_monitor(obj, self.fast.thread) {
            self.enter_monitor(obj, &[]);
        }
        Ok(())
    }

    pub(super) fn exit_object_monitor(&mut self, addr: u32) -> Result<(), VmError> {
        if addr == 0 {
            return Err(JavaFault::NullPointerException.into());
        }
        let obj = self.handle_of(addr);
        if self.leave_monitor(obj, self.fast.thread) {
            return Ok(());
        }
        self.monitor_exit(obj).map_err(VmError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::f2_race_tests::Asm;
    use crate::resolve::{MapClassLoader, ScopeId};

    fn bench_scope() -> (Machine, ScopeId) {
        let class = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/classes/bench/Bench.class");
        let mut loader = MapClassLoader::new();
        loader.insert("java/lang/Object", Asm::build("java/lang/Object", None));
        let mut m = Machine::new(Box::new(loader));
        let scope = m.open_scope(ScopeId::ROOT);
        m.add_host_classes_in(scope, [("bench/Bench", std::fs::read(class).unwrap())]);
        (m, scope)
    }

    fn bench_loop(m: &mut Machine, scope: ScopeId) -> (*const Callee, Arc<ClassEntry>) {
        let owner = m.load_class_in(scope, "bench/Bench").unwrap();
        let (owner, method) = m.find_virtual(&owner, "loop", "(II)J").unwrap();
        (m.callee(&owner, &method), owner)
    }

    #[test]
    fn threads_share_a_translation_but_not_what_they_resolved() {
        let (mut m, scope) = bench_scope();
        let mut other = Machine::from_parts(m.fork_parts());
        let [ours, theirs] = [&mut m, &mut other].map(|m| {
            let callee = bench_loop(m, scope).0;
            // SAFETY: both machines and the class live to the end of the test.
            unsafe { &*callee }.body.as_ref().unwrap()
        });
        assert!(Arc::ptr_eq(&ours.template, &theirs.template));
        assert_ne!(ours.op(0), theirs.op(0));
    }

    /// A collection can run between looking a method up and pushing its frame.
    #[test]
    fn a_method_entered_after_its_scope_went_stays_until_it_returns() {
        let (mut m, scope) = bench_scope();
        let (callee, owner) = bench_loop(&mut m, scope);
        let class = Arc::downgrade(&owner);
        drop(owner);
        m.close_scope(scope);
        m.stw_collect();
        assert_eq!(m.scope_parent(scope), None);

        m.run_callee(callee, &[Value::Int(5000), Value::Int(1)]).unwrap();
        assert!(class.strong_count() > 0, "freed while it ran");
        m.sync_epoch();
        assert_eq!(class.strong_count(), 0);
    }
}
