//! One method activation of the checked interpreter: locals, operand stack and pc.
//!
//! The operand stack may grow past `max_stack`, which some compilers declare too small, up to
//! `interp::OPERAND_STACK_HARD_CAP`.

use std::sync::Arc;

use crate::error::{JavaFault, Trap};
use crate::resolve::{CodeData, ClassEntry, MethodData};
use crate::values::Value;

/// The most locals a frame gets, so that a crafted `max_locals` cannot use up memory in deep
/// recursion. Access past it is a trap.
const LOCALS_RESERVE_CAP: usize = 1024;

pub struct Frame {
    /// The class that declares `method`.
    pub owner: Arc<ClassEntry>,
    pub method: Arc<MethodData>,
    pub code: Arc<Vec<u8>>,
    pub major: u16,
    pub locals: Vec<Value>,
    pub stack: Vec<Value>,
    /// Bytecode offset of the next instruction.
    pub pc: usize,
    /// Entries into handlers that lie inside the range they protect, limited by
    /// `interp::HANDLER_ENTRY_CAP`.
    pub(crate) handler_entries: usize,
    /// The pc of the caller's invoke instruction, where an exception leaving this frame is raised
    /// again. 0 when there is no caller.
    pub(crate) raise_pc: usize,
    /// Held while a synchronized method runs. Dropping the frame releases it.
    pub(crate) sync: Option<crate::monitor::MonitorGuard>,
}

impl core::fmt::Debug for Frame {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Frame")
            .field("method", &format!("{}.{}", self.owner.name, self.method.name))
            .field("pc", &self.pc)
            .field("locals", &self.locals.len())
            .field("stack", &self.stack.len())
            .finish()
    }
}

impl Frame {
    /// A frame for `method` with `args` in its locals, receiver first for an instance method. Fails
    /// when the arguments do not match the descriptor or do not fit in the locals.
    pub fn build(
        owner: Arc<ClassEntry>,
        method: Arc<MethodData>,
        code: Arc<CodeData>,
        args: &[Value],
    ) -> Result<Frame, JavaFault> {
        let params = method.parsed.params();
        let recv_base = usize::from(method.access_flags & bdj_classfile::AccessFlags::STATIC == 0);
        if args.len() != params.len() + recv_base {
            return Err(JavaFault::IncompatibleClassChangeError {
                what: format!(
                    "{}.{}{}: {} argument(s) for {} parameter(s)",
                    owner.name,
                    method.name,
                    method.descriptor,
                    args.len(),
                    params.len() + recv_base
                ),
            });
        }
        let declared = code.max_locals as usize;
        let reserve = declared.min(LOCALS_RESERVE_CAP);
        let mut locals = vec![Value::Int(0); reserve];
        let param_slots = method.parsed.param_slots();
        if param_slots + recv_base > locals.len() {
            return Err(JavaFault::IncompatibleClassChangeError {
                what: format!(
                    "{}.{}{}: {} local slot(s) (parameters + receiver) exceed the \
                     reserved local area ({} of {} declared)",
                    owner.name,
                    method.name,
                    method.descriptor,
                    param_slots + recv_base,
                    locals.len(),
                    declared
                ),
            });
        }
        if recv_base == 1 {
            locals[0] = args[0].clone();
        }
        // From the last parameter back, so that each second slot of a `long` or `double` is marked.
        let mut slot = recv_base + param_slots;
        for (i, p) in params.iter().enumerate().rev() {
            let width = usize::from(p.stack_slots());
            slot = slot
                .checked_sub(width)
                .ok_or_else(|| JavaFault::IncompatibleClassChangeError {
                    what: "parameter slot layout overflow".into(),
                })?;
            locals[slot] = args[i + recv_base].clone();
            if width == 2 {
                if let Some(h) = locals.get_mut(slot + 1) {
                    *h = Value::SlotHole;
                }
            }
        }
        Ok(Frame {
            major: owner.major_version,
            owner,
            method,
            code: code.bytes.clone(),
            locals,
            stack: Vec::with_capacity(
                (code.max_stack as usize).min(crate::interp::OPERAND_STACK_HARD_CAP),
            ),
            pc: 0,
            handler_entries: 0,
            raise_pc: 0,
            sync: None,
        })
    }

    /// Read a local. Fails for an index out of range and for the second slot of a `long` or
    /// `double`.
    pub fn local(&self, idx: u16) -> Result<&Value, Trap> {
        self.locals
            .get(idx as usize)
            .filter(|v| !matches!(v, Value::SlotHole))
            .map_or_else(
                || {
                    if idx as usize >= self.locals.len() {
                        Err(Trap::LocalIndexOutOfBounds { index: idx })
                    } else {
                        Err(Trap::LocalSlotHole { index: idx })
                    }
                },
                Ok,
            )
    }

    /// Write a local; a `long` or `double` also takes the next slot.
    pub fn set_local(&mut self, idx: u16, v: Value) -> Result<(), Trap> {
        if idx as usize >= self.locals.len() {
            return Err(Trap::LocalIndexOutOfBounds { index: idx });
        }
        self.locals[idx as usize] = v.clone();
        if v.is_category2() {
            if let Some(h) = self.locals.get_mut(idx as usize + 1) {
                *h = Value::SlotHole;
            }
            // A `long` or `double` in the last slot has no second one to mark.
        }
        Ok(())
    }

    /// Fails at the hard cap, not at the declared `max_stack`.
    pub fn push(&mut self, v: Value) -> Result<(), Trap> {
        if self.stack.len() >= crate::interp::OPERAND_STACK_HARD_CAP {
            return Err(Trap::OperandStackOverflow { pc: self.pc });
        }
        self.stack.push(v);
        Ok(())
    }

    pub fn pop(&mut self) -> Result<Value, Trap> {
        self.stack.pop().ok_or(Trap::StackUnderflow { pc: self.pc })
    }

    pub fn pop_int(&mut self) -> Result<i32, Trap> {
        match self.pop()? {
            Value::Int(i) => Ok(i),
            other => Err(self.type_mismatch("int", &other)),
        }
    }

    pub fn pop_long(&mut self) -> Result<i64, Trap> {
        match self.pop()? {
            Value::Long(l) => Ok(l),
            other => Err(self.type_mismatch("long", &other)),
        }
    }

    pub fn pop_float(&mut self) -> Result<f32, Trap> {
        match self.pop()? {
            Value::Float(f) => Ok(f),
            other => Err(self.type_mismatch("float", &other)),
        }
    }

    pub fn pop_double(&mut self) -> Result<f64, Trap> {
        match self.pop()? {
            Value::Double(d) => Ok(d),
            other => Err(self.type_mismatch("double", &other)),
        }
    }

    fn type_mismatch(&self, expected: &'static str, got: &Value) -> Trap {
        Trap::StackTypeMismatch {
            pc: self.pc,
            expected,
            got: got.kind_name(),
        }
    }

    /// Append every non-null reference in the locals and on the stack, as collection roots.
    pub(crate) fn push_roots(&self, out: &mut Vec<crate::mem::JRef>) {
        for v in self.locals.iter().chain(self.stack.iter()) {
            if let Value::Ref(r) = v {
                if !r.is_null() {
                    out.push(*r);
                }
            }
        }
    }
}