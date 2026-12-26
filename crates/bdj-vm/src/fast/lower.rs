//! Lowering: typed stack bytecode to register operations.
//!
//! Registers are numbered parameters first (one each, whatever their width), then
//! the other locals, then one "home" register per operand-stack depth. The
//! operand stack is tracked symbolically: loads and constants emit nothing until
//! something consumes them, so `iload a; iload b; iadd; istore c` becomes a single
//! `AddI c, a, b`. At block boundaries every entry is forced into its home.
//!
//! Invariant on symbolic entries: the entry at depth `k` is a constant, a local, its
//! own home, or the home of a lower entry that still lives there. So the home of
//! the next push is never referenced and results can be written there directly.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use bdj_classfile::{Constant, ConstantPool};

use super::flow::{self, Flow, Insn, Kind, State};
use super::op::{FloatTest, Jump, Op, Opc};
use crate::decoder::{ArrayKind, Cond, Ins, InvokeKind, RetKind};
use crate::resolve::{ClassEntry, CodeData, MethodData};

/// A method's template once some thread has needed it; `None` if it has none.
#[derive(Default)]
pub(crate) struct Translation(OnceLock<Option<Arc<Template>>>);

impl std::fmt::Debug for Translation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Translation")
    }
}

impl Translation {
    pub(super) fn template(&self, owner: &ClassEntry, method: &MethodData) -> Option<Arc<Template>> {
        let translated = || {
            let code = method.code.as_ref().filter(|_| !method.is_native)?;
            translate(owner, method, code).map(Arc::new)
        };
        self.0.get_or_init(translated).clone()
    }
}

/// A translated method, before any resolution.
pub(super) struct Template {
    pub(super) ops: Vec<Op>,
    pub(super) nregs: u16,
    /// Source instructions executed from the entry up to the first control transfer.
    pub(super) entry_cost: u16,
    /// Per op: its bytecode pc.
    pub(super) pcs: Vec<u16>,
    /// Per op: source instructions already charged but not run if it throws.
    pub(super) refunds: Vec<u16>,
    pub(super) switches: Vec<SwitchTable>,
    /// Handler pc to its op and entry cost.
    pub(super) handlers: HashMap<u16, (u32, u16)>,
    /// Where a handler finds the caught exception.
    pub(super) exception_reg: u16,
    pub(super) maps: RefMaps,
}

pub(super) struct SwitchTable {
    /// Sorted, unique keys and their (op, cost).
    pub(super) cases: Vec<(i32, u32, u16)>,
    pub(super) default: (u32, u16),
    /// Set when the keys are consecutive.
    pub(super) dense: bool,
}

impl SwitchTable {
    #[inline]
    pub(super) fn find(&self, key: i32) -> (u32, u16) {
        let slot = if self.dense {
            let low = self.cases[0].0;
            self.cases.get(key.wrapping_sub(low) as u32 as usize)
        } else {
            self.cases.binary_search_by_key(&key, |c| c.0).ok().map(|i| &self.cases[i])
        };
        slot.map_or(self.default, |&(_, op, cost)| (op, cost))
    }
}

/// When a frame's registers are scanned relative to its current op.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Phase {
    /// The op has not consumed its operands.
    Before = 0,
    /// A call is in progress: the arguments belong to the callee.
    During = 1,
}

/// Which registers hold references, for every op a collection can observe.
#[derive(Default)]
pub(super) struct RefMaps {
    /// (op << 1 | phase, start in `bits`), sorted.
    index: Vec<(u32, u32)>,
    bits: Vec<u64>,
    stride: usize,
}

impl RefMaps {
    fn new(registers: usize) -> RefMaps {
        RefMaps { stride: registers.div_ceil(64).max(1), ..RefMaps::default() }
    }

    /// Start the map `key`, the last one so far: a taken-back op leaves a map behind.
    fn open(&mut self, key: u32) {
        while self.index.last().is_some_and(|&(k, _)| k >= key) {
            self.index.pop();
        }
        let end = self.index.last().map_or(0, |&(_, start)| start as usize + self.stride);
        self.bits.truncate(end);
        self.bits.resize(end + self.stride, 0);
        self.index.push((key, end as u32));
    }

    fn add(&mut self, register: u16) {
        let word = usize::from(register) / 64;
        if word >= self.stride {
            self.widen(word + 1);
        }
        let start = self.bits.len() - self.stride;
        self.bits[start + word] |= 1 << (register % 64);
    }

    #[cold]
    fn widen(&mut self, stride: usize) {
        let maps = self.bits.chunks(self.stride);
        self.bits = maps.flat_map(|m| m.iter().copied().chain(std::iter::repeat_n(0, stride - m.len()))).collect();
        for (_, start) in &mut self.index {
            *start = (*start as usize / self.stride * stride) as u32;
        }
        self.stride = stride;
    }

    /// Let the last map up to `key` be the one for `key`.
    fn extend_to(&mut self, key: u32) {
        while self.index.last().is_some_and(|&(k, _)| k > key) {
            self.index.pop();
        }
        if let Some(&(last, start)) = self.index.last() {
            if last != key {
                self.index.push((key, start));
            }
        }
    }

    pub(super) fn refs(&self, op: usize, phase: Phase) -> impl Iterator<Item = usize> + '_ {
        let key = (op as u32) << 1 | phase as u32;
        let words = match self.index.binary_search_by_key(&key, |e| e.0) {
            Ok(i) => {
                let start = self.index[i].1 as usize;
                &self.bits[start..start + self.stride]
            }
            Err(_) => {
                debug_assert!(false, "no reference map for op {op} {phase:?}");
                &[]
            }
        };
        words.iter().enumerate().flat_map(|(w, &word)| {
            let mut left = word;
            std::iter::from_fn(move || {
                let bit = (left != 0).then(|| left.trailing_zeros() as usize)?;
                left &= left - 1;
                Some(w * 64 + bit)
            })
        })
    }
}

#[derive(Copy, Clone, PartialEq, Debug)]
enum Src {
    Reg(u16),
    Imm(u64),
}

#[derive(Copy, Clone, Debug)]
struct Ent {
    src: Src,
    kind: Kind,
}

/// A branch operand to patch once every block has an address.
struct Fixup {
    op: usize,
    taken: usize,
    /// `None`: the fall-through path charges nothing (it is a synthetic `Jmp`).
    fall: Option<usize>,
}

/// Inline-cache word of an op that has seen no class yet. Not 0: that is the class
/// id a null reference reads.
const UNSEEN: u64 = u32::MAX as u64;

/// Inline a `goto` target of at most this many instructions when it is a loop test.
const LOOP_TEST_MAX: usize = 8;

struct Lower<'a> {
    flow: &'a Flow,
    pool: &'a ConstantPool,
    method: &'a MethodData,
    local_regs: Vec<u16>,
    nlocals: u16,
    max_depth: usize,
    locals: Vec<Kind>,
    stack: Vec<Ent>,

    ops: Vec<Op>,
    pcs: Vec<u16>,
    /// Per op: source instructions counted when it was emitted.
    counted: Vec<u32>,
    refunds: Vec<u16>,
    /// Source instructions seen so far, inlined copies included.
    count: u32,
    pc: usize,
    /// The op defining the home register of the stack top and the index after it,
    /// while nothing has been emitted since.
    last_def: Option<(usize, usize)>,

    /// Block pc to (op, cost); the cost is filled at its segment's end.
    blocks: HashMap<usize, (u32, u16)>,
    /// Blocks started since the last control transfer, with `count` at their start.
    open: Vec<(usize, u32)>,
    fixups: Vec<Fixup>,
    switches: Vec<PendingSwitch>,
    maps: RefMaps,
    /// Lowering an inlined loop test: fall through to this pc instead of the next op.
    inline_fall: Option<usize>,
}

/// Case keys with target pcs, then the default pc.
type PendingSwitch = (Vec<(i32, usize)>, usize);

/// Translate `method`, or `None` if it must stay on the checked interpreter.
fn translate(owner: &ClassEntry, method: &MethodData, code: &CodeData) -> Option<Template> {
    let flow = flow::analyze(owner, method, code)?;
    let (local_regs, nlocals) = number_locals(method, usize::from(code.max_locals))?;
    let mut l = Lower {
        flow: &flow,
        pool: owner.cf.constant_pool(),
        method,
        local_regs,
        nlocals,
        max_depth: 0,
        locals: Vec::new(),
        stack: Vec::new(),
        ops: Vec::new(),
        pcs: Vec::new(),
        counted: Vec::new(),
        refunds: Vec::new(),
        count: 0,
        pc: 0,
        last_def: None,
        blocks: HashMap::new(),
        open: Vec::new(),
        fixups: Vec::new(),
        switches: Vec::new(),
        maps: RefMaps::new(usize::from(nlocals) + 8),
        inline_fall: None,
    };
    for (&start, state) in &flow.blocks {
        l.block(start, state)?;
    }
    l.finish()
}

/// Give parameters registers 0.. in argument order and the other locals the rest.
fn number_locals(method: &MethodData, max_locals: usize) -> Option<(Vec<u16>, u16)> {
    let mut regs = vec![u16::MAX; max_locals];
    let (mut next, mut at) = (0u16, 0usize);
    for kind in flow::param_kinds(method) {
        *regs.get_mut(at)? = next;
        next += 1;
        at += if kind.is_wide() { 2 } else { 1 };
    }
    for r in regs.iter_mut().filter(|r| **r == u16::MAX) {
        *r = next;
        next += 1;
    }
    Some((regs, next))
}

impl Lower<'_> {
    fn block(&mut self, start: usize, state: &State) -> Option<()> {
        self.locals.clone_from(&state.locals);
        self.stack.clear();
        for (d, &kind) in state.stack.iter().enumerate() {
            self.stack.push(Ent { src: Src::Reg(self.nlocals + d as u16), kind });
        }
        self.max_depth = self.max_depth.max(self.stack.len());
        self.last_def = None;
        self.blocks.insert(start, (self.ops.len() as u32, 0));
        self.open.push((start, self.count));
        self.record(Phase::Before);
        let mut pc = start;
        loop {
            let insn = self.flow.insns.get(&pc)?;
            self.insn(insn)?;
            if !insn.falls_through() || insn.is_branch() {
                return Some(());
            }
            pc = insn.next;
            if self.flow.blocks.contains_key(&pc) {
                self.flush();
                return Some(());
            }
        }
    }

    fn home(&self, depth: usize) -> u16 {
        self.nlocals + depth as u16
    }

    fn emit(&mut self, code: Opc, a: u16, b: u16, c: u16, imm: u64) -> usize {
        self.emit_op(Op::new(code, a, b, c, imm))
    }

    fn emit_op(&mut self, op: Op) -> usize {
        self.ops.push(op);
        self.pcs.push(self.pc as u16);
        self.counted.push(self.count);
        self.last_def = None;
        self.ops.len() - 1
    }

    /// Record the reference map of the next op.
    fn record(&mut self, phase: Phase) {
        self.maps.open((self.ops.len() as u32) << 1 | phase as u32);
        for (&kind, &r) in self.locals.iter().zip(&self.local_regs) {
            if kind == Kind::Ref {
                self.maps.add(r);
            }
        }
        for e in &self.stack {
            if let (Src::Reg(r), Kind::Ref) = (e.src, e.kind) {
                self.maps.add(r);
            }
        }
    }

    fn pop(&mut self) -> Option<Ent> {
        self.stack.pop()
    }

    /// The register holding a just-popped entry, which sat at depth `stack.len() + above`.
    fn reg(&mut self, e: Ent, above: usize) -> u16 {
        match e.src {
            Src::Reg(r) => r,
            Src::Imm(v) => {
                let home = self.home(self.stack.len() + above);
                self.emit(Opc::Const, home, 0, 0, v);
                home
            }
        }
    }

    fn push(&mut self, src: Src, kind: Kind) {
        self.stack.push(Ent { src, kind });
        self.max_depth = self.max_depth.max(self.stack.len());
        self.last_def = None;
    }

    /// Emit an op whose result becomes the new stack top.
    fn define(&mut self, kind: Kind, code: Opc, b: u16, c: u16, imm: u64) -> usize {
        let dst = self.home(self.stack.len());
        let at = self.emit(code, dst, b, c, imm);
        self.push(Src::Reg(dst), kind);
        self.last_def = Some((at, self.ops.len()));
        at
    }

    /// Copy entry `k` to its home register.
    fn settle(&mut self, k: usize) {
        let home = self.home(k);
        match self.stack[k].src {
            Src::Reg(r) if r == home => return,
            Src::Reg(r) => self.emit(Opc::Mov, home, r, 0, 0),
            Src::Imm(v) => self.emit(Opc::Const, home, 0, 0, v),
        };
        self.stack[k].src = Src::Reg(home);
    }

    /// Force the whole stack into home registers.
    fn flush(&mut self) {
        for k in 0..self.stack.len() {
            self.settle(k);
        }
    }

    /// Save pending uses of a register about to be overwritten.
    fn save_uses(&mut self, reg: u16) {
        for k in 0..self.stack.len() {
            if self.stack[k].src == Src::Reg(reg) {
                self.settle(k);
            }
        }
    }

    /// Restore the entry invariant after a shuffle: move every entry that names a home register
    /// other than its own, as if all moved at once.
    fn rehome(&mut self) {
        let (first_home, scratch) = (self.nlocals, self.home(self.max_depth));
        let mut moves: Vec<(u16, u16)> = Vec::new();
        for k in 0..self.stack.len() {
            let home = self.home(k);
            if let Src::Reg(r) = self.stack[k].src {
                if r >= first_home && r != home {
                    moves.push((home, r));
                    self.stack[k].src = Src::Reg(home);
                }
            }
        }
        while !moves.is_empty() {
            let free = moves.iter().position(|&(dst, _)| moves.iter().all(|&(_, src)| src != dst));
            let (dst, src) = match free {
                Some(i) => moves.swap_remove(i),
                None => {
                    // A cycle: save one source and point its readers at the copy.
                    let src = moves[0].1;
                    self.emit(Opc::Mov, scratch, src, 0, 0);
                    for m in moves.iter_mut().filter(|m| m.1 == src) {
                        m.1 = scratch;
                    }
                    continue;
                }
            };
            self.emit(Opc::Mov, dst, src, 0, 0);
        }
    }

    /// Close the current segment after a control transfer.
    fn control(&mut self) -> Option<()> {
        let end = self.count;
        for (pc, start) in std::mem::take(&mut self.open) {
            self.blocks.get_mut(&pc)?.1 = u16::try_from(end - start).ok()?;
        }
        for i in self.refunds.len()..self.ops.len() {
            self.refunds.push(u16::try_from(end - self.counted[i]).ok()?);
        }
        Some(())
    }

    /// Emit a conditional branch; `inverted` builds the op for the opposite test.
    fn branch(&mut self, taken: usize, next: usize, op: Op, inverted: Op) -> Option<()> {
        match self.inline_fall.take() {
            None => {
                let at = self.emit_op(op);
                self.fixups.push(Fixup { op: at, taken, fall: Some(next) });
            }
            Some(body) => {
                let at = self.emit_op(inverted);
                self.fixups.push(Fixup { op: at, taken: body, fall: None });
                self.control()?;
                self.jump(taken);
            }
        }
        self.control()
    }

    fn jump(&mut self, target: usize) {
        let at = self.emit(Opc::Jmp, 0, 0, 0, 0);
        self.fixups.push(Fixup { op: at, taken: target, fall: None });
    }

    fn insn(&mut self, insn: &Insn) -> Option<()> {
        self.pc = insn.pc;
        self.count += 1;
        let abs = |rel: i32| (insn.pc as i64 + i64::from(rel)) as usize;
        match &insn.ins {
            Ins::Nop => {}
            Ins::AconstNull => self.push(Src::Imm(0), Kind::Ref),
            Ins::Iconst(v) | Ins::Bipush(v) | Ins::Sipush(v) => self.push(Src::Imm(int(*v)), Kind::Int),
            Ins::Lconst(v) => self.push(Src::Imm(*v as u64), Kind::Long),
            Ins::Fconst(v) => self.push(Src::Imm(u64::from(v.to_bits())), Kind::Float),
            Ins::Dconst(v) => self.push(Src::Imm(v.to_bits()), Kind::Double),
            Ins::Ldc(i) | Ins::LdcW(i) | Ins::Ldc2W(i) => self.constant(*i)?,
            Ins::LoadLocal(i) => {
                let (reg, kind) = (self.local_regs[usize::from(*i)], self.locals[usize::from(*i)]);
                self.push(Src::Reg(reg), kind);
            }
            Ins::StoreLocal(i) => self.store_local(*i)?,
            Ins::Iinc { idx, inc } => {
                let reg = self.local_regs[usize::from(*idx)];
                self.save_uses(reg);
                self.emit(Opc::AddIK, reg, reg, 0, int(*inc));
            }
            Ins::Pop => {
                self.pop()?;
                self.last_def = None;
            }
            Ins::Pop2 | Ins::Dup | Ins::DupX1 | Ins::DupX2 | Ins::Dup2 | Ins::Dup2X1 | Ins::Dup2X2
            | Ins::Swap => {
                flow::shuffle(&insn.ins, &mut self.stack, |e| e.kind.is_wide())?;
                self.max_depth = self.max_depth.max(self.stack.len());
                self.last_def = None;
                if !matches!(insn.ins, Ins::Pop2 | Ins::Dup | Ins::Dup2) {
                    self.rehome();
                }
            }
            Ins::ArrayLoad(kind) => {
                self.record(Phase::Before);
                let idx = self.pop()?;
                let arr = self.pop()?;
                let arr = self.reg(arr, 0);
                let idx = self.reg(idx, 1);
                self.rerecord();
                self.define(Kind::of_array(*kind), array_load(*kind), arr, idx, UNSEEN);
            }
            Ins::ArrayStore(kind) => {
                self.record(Phase::Before);
                let val = self.pop()?;
                let idx = self.pop()?;
                let arr = self.pop()?;
                let arr = self.reg(arr, 0);
                let idx = self.reg(idx, 1);
                let val = self.reg(val, 2);
                self.rerecord();
                self.emit(array_store(*kind), val, arr, idx, UNSEEN);
            }
            Ins::If { cond, target } => self.if_zero(*cond, abs(*target), insn.next)?,
            Ins::IfICmp { cond, target } => {
                let b = self.pop()?;
                let a = self.pop()?;
                self.compare(*cond, a, b, abs(*target), insn.next)?;
            }
            Ins::IfAcmp { ne, target } => {
                let b = self.pop()?;
                let a = self.pop()?;
                let cond = if *ne { Cond::Ne } else { Cond::Eq };
                self.compare(cond, a, b, abs(*target), insn.next)?;
            }
            Ins::IfNull { non, target } => {
                let v = self.pop()?;
                let cond = if *non { Cond::Ne } else { Cond::Eq };
                let zero = Ent { src: Src::Imm(0), kind: Kind::Ref };
                self.compare(cond, v, zero, abs(*target), insn.next)?;
            }
            Ins::Goto(rel) | Ins::GotoW(rel) => self.goto(abs(*rel))?,
            Ins::TableSwitch { default, low, targets } => {
                let cases = targets.iter().enumerate().map(|(i, t)| (low.wrapping_add(i as i32), abs(*t)));
                self.switch(cases.collect(), abs(*default))?;
            }
            Ins::LookupSwitch { default, pairs } => {
                self.switch(pairs.iter().map(|&(k, t)| (k, abs(t))).collect(), abs(*default))?;
            }
            Ins::Return(RetKind::Void) => {
                self.emit(Opc::RetVoid, 0, 0, 0, 0);
                self.control()?;
            }
            Ins::Return(_) => {
                let v = self.pop()?;
                let v = self.reg(v, 0);
                self.emit(Opc::Ret, v, 0, 0, 0);
                self.control()?;
            }
            Ins::GetStatic(i) => {
                self.record(Phase::Before);
                self.define(self.field_kind(*i)?, Opc::GetStatic, 0, *i, 0);
            }
            Ins::PutStatic(i) => {
                self.record(Phase::Before);
                let v = self.pop()?;
                let v = self.reg(v, 0);
                self.rerecord();
                self.emit(Opc::PutStatic, v, 0, *i, 0);
            }
            Ins::GetField(i) => {
                self.record(Phase::Before);
                let kind = self.field_kind(*i)?;
                let obj = self.pop()?;
                let obj = self.reg(obj, 0);
                self.rerecord();
                self.define(kind, if kind.is_wide() { Opc::Get64 } else { Opc::Get32 }, obj, *i, UNSEEN);
            }
            Ins::PutField(i) => {
                self.record(Phase::Before);
                let kind = self.field_kind(*i)?;
                let val = self.pop()?;
                let obj = self.pop()?;
                let obj = self.reg(obj, 0);
                let val = self.reg(val, 1);
                self.rerecord();
                self.emit(if kind.is_wide() { Opc::Put64 } else { Opc::Put32 }, val, obj, *i, UNSEEN);
            }
            Ins::Invoke(kind, i) => self.invoke(*kind, *i)?,
            Ins::New(i) => {
                self.record(Phase::Before);
                self.define(Kind::Ref, Opc::New, 0, *i, 0);
            }
            Ins::NewArray(atype) => self.new_array(Opc::NewArray, u16::from(*atype))?,
            Ins::ANewArray(i) => self.new_array(Opc::ANewArray, *i)?,
            Ins::MultiANewArray { index, dims } => {
                self.record(Phase::Before);
                let first = self.stack.len().checked_sub(usize::from(*dims))?;
                for k in first..self.stack.len() {
                    self.settle(k);
                }
                self.stack.truncate(first);
                self.rerecord();
                let base = self.home(first);
                self.define(Kind::Ref, Opc::MultiNewArray, u16::from(*dims), *index, u64::from(base));
            }
            Ins::ArrayLength => {
                self.record(Phase::Before);
                let arr = self.pop()?;
                let arr = self.reg(arr, 0);
                self.rerecord();
                self.define(Kind::Int, Opc::ArrLen, arr, 0, UNSEEN);
            }
            Ins::CheckCast(i) => {
                if self.stack.last()?.src != Src::Imm(0) {
                    self.record(Phase::Before);
                    let v = self.pop()?;
                    let v = self.reg(v, 0);
                    self.define(Kind::Ref, Opc::CheckCast, v, *i, 0);
                }
            }
            Ins::InstanceOf(i) => {
                self.record(Phase::Before);
                let v = self.pop()?;
                let v = self.reg(v, 0);
                self.rerecord();
                self.define(Kind::Int, Opc::InstanceOf, v, *i, 0);
            }
            Ins::AThrow => {
                self.unary_effect(Opc::Throw)?;
                self.control()?;
            }
            Ins::MonitorEnter => self.unary_effect(Opc::MonitorEnter)?,
            Ins::MonitorExit => self.unary_effect(Opc::MonitorExit)?,
            other => self.arithmetic(other)?,
        }
        Some(())
    }

    /// Operands may have emitted ops since `record`: move the map recorded at the instruction's
    /// start to the op about to be emitted.
    fn rerecord(&mut self) {
        self.maps.extend_to((self.ops.len() as u32) << 1);
    }

    fn unary_effect(&mut self, code: Opc) -> Option<()> {
        self.record(Phase::Before);
        let v = self.pop()?;
        let v = self.reg(v, 0);
        self.rerecord();
        self.emit(code, v, 0, 0, 0);
        Some(())
    }

    fn new_array(&mut self, code: Opc, c: u16) -> Option<()> {
        self.record(Phase::Before);
        let len = self.pop()?;
        let len = self.reg(len, 0);
        self.rerecord();
        self.define(Kind::Ref, code, len, c, 0);
        Some(())
    }

    fn field_kind(&self, idx: u16) -> Option<Kind> {
        Kind::of_descriptor(flow::member_descriptor(self.pool, idx)?)
    }

    fn constant(&mut self, idx: u16) -> Option<()> {
        let (bits, kind) = match self.pool.slot(idx)? {
            Constant::Integer(v) => (int(*v), Kind::Int),
            Constant::Float(v) => (u64::from(v.to_bits()), Kind::Float),
            Constant::Long(v) => (*v as u64, Kind::Long),
            Constant::Double(v) => (v.to_bits(), Kind::Double),
            _ => {
                self.record(Phase::Before);
                self.define(Kind::Ref, Opc::Ldc, 0, idx, 0);
                return Some(());
            }
        };
        self.push(Src::Imm(bits), kind);
        Some(())
    }

    fn store_local(&mut self, idx: u16) -> Option<()> {
        let def = self.last_def;
        let e = self.pop()?;
        let reg = self.local_regs[usize::from(idx)];
        let ops = self.ops.len();
        self.save_uses(reg);
        match (def, e.src) {
            // The value was just computed into its home: compute it into the local instead.
            (Some((at, end)), Src::Reg(_)) if end == ops && self.ops.len() == ops => self.ops[at].a = reg,
            (_, Src::Reg(r)) if r == reg => {}
            (_, Src::Reg(r)) => {
                self.emit(Opc::Mov, reg, r, 0, 0);
            }
            (_, Src::Imm(v)) => {
                self.emit(Opc::Const, reg, 0, 0, v);
            }
        }
        self.last_def = None;
        let i = usize::from(idx);
        self.locals[i] = e.kind;
        if e.kind.is_wide() {
            if let Some(hole) = self.locals.get_mut(i + 1) {
                *hole = Kind::Top;
            }
        }
        Some(())
    }

    fn arithmetic(&mut self, ins: &Ins) -> Option<()> {
        if let Some((_, to)) = flow::unary(ins) {
            let v = self.pop()?;
            let v = self.reg(v, 0);
            self.define(to, unary_op(ins)?, v, 0, 0);
            return Some(());
        }
        let (_, _, to) = flow::binary(ins)?;
        let mut b = self.pop()?;
        let mut a = self.pop()?;
        if matches!(a.src, Src::Imm(_)) && commutes(ins) {
            std::mem::swap(&mut a, &mut b);
        }
        if let (Src::Reg(a), Src::Imm(k)) = (a.src, b.src) {
            if let Some((code, k)) = constant_op(ins, k) {
                self.define(to, code, a, 0, k);
                return Some(());
            }
        }
        let a = self.reg(a, 0);
        let b = self.reg(b, 1);
        let nan = match ins {
            Ins::FCmpL | Ins::DCmpL => int(-1),
            _ => int(1),
        };
        self.define(to, binary_op(ins)?, a, b, nan);
        Some(())
    }

    fn if_zero(&mut self, cond: Cond, taken: usize, next: usize) -> Option<()> {
        let def = self.last_def.filter(|&(_, end)| end == self.ops.len());
        let v = self.pop()?;
        // Fuse `lcmp/fcmp/dcmp; if<cond>`.
        if let Some((at, _)) = def {
            let op = self.ops[at];
            if let Some((test, inverted)) = fused_compare(&op, cond) {
                self.ops.pop();
                self.pcs.pop();
                self.counted.pop();
                self.flush();
                return self.branch(taken, next, test, inverted);
            }
        }
        let zero = Ent { src: Src::Imm(0), kind: Kind::Int };
        self.compare(cond, v, zero, taken, next)
    }

    /// Branch on a comparison of two just-popped 32-bit entries.
    fn compare(&mut self, cond: Cond, a: Ent, b: Ent, taken: usize, next: usize) -> Option<()> {
        let (cond, a, b) = match (a.src, b.src) {
            (Src::Imm(_), Src::Reg(_)) => (mirror(cond), b, a),
            _ => (cond, a, b),
        };
        let small = match b.src {
            Src::Imm(k) => i16::try_from(k as u32 as i32).ok(),
            Src::Reg(_) => None,
        };
        let a = self.reg(a, 0);
        let (rhs, table) = match small {
            Some(k) => ((0, k as u16), &JUMPS_K),
            None => ((self.reg(b, 1), 0), &JUMPS),
        };
        self.flush();
        let op = |c: Cond| Op::new(table[c as usize], a, rhs.0, rhs.1, 0);
        self.branch(taken, next, op(cond), op(negate(cond)))
    }

    fn goto(&mut self, target: usize) -> Option<()> {
        if let Some(body) = self.loop_test(target) {
            // Repeat the loop test here instead of jumping back to it: one branch
            // per iteration, and the test's operands are used in place.
            let mut pc = target;
            loop {
                let insn = self.flow.insns.get(&pc)?;
                if insn.is_branch() {
                    self.inline_fall = Some(body);
                    return self.insn(insn);
                }
                self.insn(insn)?;
                pc = insn.next;
            }
        }
        self.flush();
        self.jump(target);
        self.control()
    }

    /// If `target` is a short block ending in a conditional branch, entered with an
    /// empty stack: the pc of that branch's fall-through.
    fn loop_test(&self, target: usize) -> Option<usize> {
        if !self.stack.is_empty() || !self.flow.blocks.get(&target)?.stack.is_empty() {
            return None;
        }
        let mut pc = target;
        for _ in 0..LOOP_TEST_MAX {
            let insn = self.flow.insns.get(&pc)?;
            match insn.ins {
                Ins::If { .. } | Ins::IfICmp { .. } | Ins::IfAcmp { .. } | Ins::IfNull { .. } => {
                    return Some(insn.next);
                }
                _ if !insn.falls_through() => return None,
                _ => pc = insn.next,
            }
            if self.flow.blocks.contains_key(&pc) {
                return None;
            }
        }
        None
    }

    fn switch(&mut self, mut cases: Vec<(i32, usize)>, default: usize) -> Option<()> {
        let key = self.pop()?;
        let key = self.reg(key, 0);
        self.flush();
        // Stable: the first of several equal keys wins, as in a linear scan.
        cases.sort_by_key(|c| c.0);
        cases.dedup_by_key(|c| c.0);
        let table = self.switches.len() as u64;
        self.switches.push((cases, default));
        self.emit(Opc::Switch, key, 0, 0, table);
        self.control()
    }

    fn invoke(&mut self, kind: InvokeKind, idx: u16) -> Option<()> {
        self.record(Phase::Before);
        let (params, ret) = flow::call_shape(self.pool, idx)?;
        let n = params.len() + usize::from(kind != InvokeKind::Static);
        let first = self.stack.len().checked_sub(n)?;
        let args = self.stack.split_off(first);
        // Words 0-1 are the inline cache's class id.
        let mut words = vec![0u16; super::op::arg_words(n) * 8];
        for (i, e) in args.into_iter().enumerate() {
            words[2 + i] = self.reg(e, i);
        }
        self.rerecord();
        self.record(Phase::During);
        let code = match kind {
            InvokeKind::Virtual => Opc::InvokeVirtual,
            InvokeKind::Special => Opc::InvokeSpecial,
            InvokeKind::Static => Opc::InvokeStatic,
            InvokeKind::Interface => Opc::InvokeInterface,
        };
        let dst = self.home(first);
        let at = self.emit(code, dst, u16::try_from(n).ok()?, idx, 0);
        for w in words.as_chunks::<8>().0 {
            self.emit_op(Op::words(*w));
        }
        if let Some(kind) = ret {
            self.push(Src::Reg(dst), kind);
            self.last_def = Some((at, self.ops.len()));
        }
        Some(())
    }

    fn finish(mut self) -> Option<Template> {
        let at = |pc: usize| self.blocks.get(&pc).copied();
        for f in &self.fixups {
            let (op, cost) = at(f.taken)?;
            let fall = match f.fall {
                Some(pc) => at(pc)?.1,
                None => 0,
            };
            self.ops[f.op].imm = Jump::new(op as i32 - f.op as i32, cost, fall).0;
        }
        let mut switches = Vec::with_capacity(self.switches.len());
        for (cases, default) in &self.switches {
            let cases = cases
                .iter()
                .map(|&(k, pc)| at(pc).map(|(op, cost)| (k, op, cost)))
                .collect::<Option<Vec<_>>>()?;
            let dense = cases.windows(2).all(|w| w[0].0.wrapping_add(1) == w[1].0) && !cases.is_empty();
            switches.push(SwitchTable { cases, default: at(*default)?, dense });
        }
        let handlers = self
            .method
            .code
            .iter()
            .flat_map(|c| &c.exception_table)
            .filter_map(|r| Some((r.handler_pc(), at(usize::from(r.handler_pc()))?)))
            .collect();
        let nregs = u16::try_from(usize::from(self.nlocals) + self.max_depth + 1).ok()?;
        Some(Template {
            entry_cost: at(0)?.1,
            nregs,
            switches,
            handlers,
            exception_reg: self.nlocals,
            maps: self.maps,
            ops: self.ops,
            pcs: self.pcs,
            refunds: self.refunds,
        })
    }
}

/// An `int` as a register holds it: zero-extended.
fn int(v: i32) -> u64 {
    u64::from(v as u32)
}

fn negate(c: Cond) -> Cond {
    match c {
        Cond::Eq => Cond::Ne,
        Cond::Ne => Cond::Eq,
        Cond::Lt => Cond::Ge,
        Cond::Ge => Cond::Lt,
        Cond::Gt => Cond::Le,
        Cond::Le => Cond::Gt,
    }
}

/// The condition after swapping the operands.
fn mirror(c: Cond) -> Cond {
    match c {
        Cond::Lt => Cond::Gt,
        Cond::Gt => Cond::Lt,
        Cond::Ge => Cond::Le,
        Cond::Le => Cond::Ge,
        same => same,
    }
}

// Indexed by `Cond` (Eq, Ne, Lt, Ge, Gt, Le).
const JUMPS: [Opc; 6] = [Opc::JEq, Opc::JNe, Opc::JLt, Opc::JGe, Opc::JGt, Opc::JLe];
const JUMPS_K: [Opc; 6] = [Opc::JEqK, Opc::JNeK, Opc::JLtK, Opc::JGeK, Opc::JGtK, Opc::JLeK];
const JUMPS_L: [Opc; 6] = [Opc::JEqL, Opc::JNeL, Opc::JLtL, Opc::JGeL, Opc::JGtL, Opc::JLeL];

/// The branch (and its inverse) replacing a comparison op followed by `if<cond>`.
fn fused_compare(op: &Op, cond: Cond) -> Option<(Op, Op)> {
    let code = [Opc::CmpL, Opc::CmpF, Opc::CmpD].into_iter().find(|&c| op.is(c))?;
    let build = |cond: Cond, test: FloatTest| match code {
        Opc::CmpL => Op::new(JUMPS_L[cond as usize], op.b, op.c, 0, 0),
        Opc::CmpF => Op::new(Opc::JF, op.b, op.c, test.0, 0),
        _ => Op::new(Opc::JD, op.b, op.c, test.0, 0),
    };
    let test = FloatTest::new(cond, op.imm as u32 as i32);
    Some((build(cond, test), build(negate(cond), test.negate())))
}

fn commutes(ins: &Ins) -> bool {
    matches!(
        ins,
        Ins::IAdd | Ins::IMul | Ins::IAnd | Ins::IOr | Ins::IXor
            | Ins::LAdd | Ins::LMul | Ins::LAnd | Ins::LOr | Ins::LXor
    )
}

/// The constant-operand form of `ins` with its (possibly adjusted) constant.
fn constant_op(ins: &Ins, k: u64) -> Option<(Opc, u64)> {
    let code = match ins {
        Ins::IAdd => Opc::AddIK,
        Ins::ISub => return Some((Opc::AddIK, int((k as i32).wrapping_neg()))),
        Ins::IMul => Opc::MulIK,
        Ins::IDiv if k as u32 != 0 => Opc::DivIK,
        Ins::IRem if k as u32 != 0 => Opc::RemIK,
        Ins::IAnd => Opc::AndIK,
        Ins::IOr => Opc::OrIK,
        Ins::IXor => Opc::XorIK,
        Ins::IShl => Opc::ShlIK,
        Ins::IShr => Opc::ShrIK,
        Ins::IUShr => Opc::UshrIK,
        Ins::LAdd => Opc::AddLK,
        Ins::LSub => return Some((Opc::AddLK, (k as i64).wrapping_neg() as u64)),
        Ins::LMul => Opc::MulLK,
        Ins::LDiv if k != 0 => Opc::DivLK,
        Ins::LRem if k != 0 => Opc::RemLK,
        Ins::LAnd => Opc::AndLK,
        Ins::LOr => Opc::OrLK,
        Ins::LXor => Opc::XorLK,
        Ins::LShl => Opc::ShlLK,
        Ins::LShr => Opc::ShrLK,
        Ins::LUShr => Opc::UshrLK,
        Ins::FAdd => Opc::AddFK,
        Ins::FSub => Opc::SubFK,
        Ins::FMul => Opc::MulFK,
        Ins::FDiv => Opc::DivFK,
        Ins::DAdd => Opc::AddDK,
        Ins::DSub => Opc::SubDK,
        Ins::DMul => Opc::MulDK,
        Ins::DDiv => Opc::DivDK,
        _ => return None,
    };
    Some((code, k))
}

fn binary_op(ins: &Ins) -> Option<Opc> {
    Some(match ins {
        Ins::IAdd => Opc::AddI,
        Ins::ISub => Opc::SubI,
        Ins::IMul => Opc::MulI,
        Ins::IDiv => Opc::DivI,
        Ins::IRem => Opc::RemI,
        Ins::IAnd => Opc::AndI,
        Ins::IOr => Opc::OrI,
        Ins::IXor => Opc::XorI,
        Ins::IShl => Opc::ShlI,
        Ins::IShr => Opc::ShrI,
        Ins::IUShr => Opc::UshrI,
        Ins::LAdd => Opc::AddL,
        Ins::LSub => Opc::SubL,
        Ins::LMul => Opc::MulL,
        Ins::LDiv => Opc::DivL,
        Ins::LRem => Opc::RemL,
        Ins::LAnd => Opc::AndL,
        Ins::LOr => Opc::OrL,
        Ins::LXor => Opc::XorL,
        Ins::LShl => Opc::ShlL,
        Ins::LShr => Opc::ShrL,
        Ins::LUShr => Opc::UshrL,
        Ins::FAdd => Opc::AddF,
        Ins::FSub => Opc::SubF,
        Ins::FMul => Opc::MulF,
        Ins::FDiv => Opc::DivF,
        Ins::FRem => Opc::RemF,
        Ins::DAdd => Opc::AddD,
        Ins::DSub => Opc::SubD,
        Ins::DMul => Opc::MulD,
        Ins::DDiv => Opc::DivD,
        Ins::DRem => Opc::RemD,
        Ins::LCmp => Opc::CmpL,
        Ins::FCmpL | Ins::FCmpG => Opc::CmpF,
        Ins::DCmpL | Ins::DCmpG => Opc::CmpD,
        _ => return None,
    })
}

fn unary_op(ins: &Ins) -> Option<Opc> {
    Some(match ins {
        Ins::INeg => Opc::NegI,
        Ins::LNeg => Opc::NegL,
        Ins::FNeg => Opc::NegF,
        Ins::DNeg => Opc::NegD,
        Ins::I2L => Opc::I2L,
        Ins::I2F => Opc::I2F,
        Ins::I2D => Opc::I2D,
        Ins::L2I => Opc::L2I,
        Ins::L2F => Opc::L2F,
        Ins::L2D => Opc::L2D,
        Ins::F2I => Opc::F2I,
        Ins::F2L => Opc::F2L,
        Ins::F2D => Opc::F2D,
        Ins::D2I => Opc::D2I,
        Ins::D2L => Opc::D2L,
        Ins::D2F => Opc::D2F,
        Ins::I2B => Opc::I2B,
        Ins::I2C => Opc::I2C,
        Ins::I2S => Opc::I2S,
        _ => return None,
    })
}

fn array_load(kind: ArrayKind) -> Opc {
    match kind {
        ArrayKind::Int | ArrayKind::Float => Opc::LoadI,
        ArrayKind::Long | ArrayKind::Double => Opc::LoadL,
        // Resolution switches to `LoadZ` for a boolean array.
        ArrayKind::Byte => Opc::LoadB,
        ArrayKind::Char => Opc::LoadC,
        ArrayKind::Short => Opc::LoadS,
        ArrayKind::Ref => Opc::LoadA,
    }
}

fn array_store(kind: ArrayKind) -> Opc {
    match kind {
        ArrayKind::Int | ArrayKind::Float => Opc::StoreI,
        ArrayKind::Long | ArrayKind::Double => Opc::StoreL,
        ArrayKind::Byte => Opc::StoreB,
        ArrayKind::Char => Opc::StoreC,
        ArrayKind::Short => Opc::StoreS,
        ArrayKind::Ref => Opc::StoreA,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(maps: &RefMaps, op: usize) -> Vec<usize> {
        maps.refs(op, Phase::Before).collect()
    }

    #[test]
    fn maps_widen_for_registers_past_the_estimate() {
        let mut maps = RefMaps::new(8);
        for (key, registers) in [(0, vec![1, 63]), (2, vec![0, 64, 200])] {
            maps.open(key);
            registers.into_iter().for_each(|r| maps.add(r));
        }
        maps.extend_to(6);
        assert_eq!([0, 1, 3].map(|op| refs(&maps, op)), [vec![1, 63], vec![0, 64, 200], vec![0, 64, 200]]);
    }

    #[test]
    fn a_taken_back_op_leaves_no_map() {
        let mut maps = RefMaps::new(8);
        for (key, register) in [(0, 1), (4, 2), (2, 3)] {
            maps.open(key);
            maps.add(register);
        }
        assert_eq!(maps.index, [(0, 0), (2, 1)]);
        assert_eq!(refs(&maps, 1), [3]);
    }
}
