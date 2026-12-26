//! Dataflow over one method's bytecode: which instructions are reachable, where
//! blocks start, and the type of every local and operand at each block start.
//!
//! The load-time verifier checks no types, so this pass doubles as the gate for
//! the fast tier: anything it cannot type exactly (`jsr`/`ret`, mismatched
//! merges, reads of an unset local, operands of the wrong kind) yields `None` and
//! the method stays on the checked interpreter, which reports the precise fault.

use std::collections::BTreeMap;

use bdj_classfile::{Constant, ConstantPool, Type};

use crate::decoder::{decode, ArrayKind, Ins, RetKind};
use crate::resolve::{ClassEntry, CodeData, MethodData};

/// The machine-level type of a local or operand.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// Unset, or merged from different kinds: unreadable.
    Top,
    Int,
    Float,
    Long,
    Double,
    Ref,
}

impl Kind {
    pub(super) fn of(ty: &Type) -> Option<Kind> {
        Some(match ty {
            Type::Void => return None,
            Type::Long => Kind::Long,
            Type::Float => Kind::Float,
            Type::Double => Kind::Double,
            Type::Object { .. } | Type::Array { .. } => Kind::Ref,
            _ => Kind::Int,
        })
    }

    pub(super) fn of_descriptor(desc: &str) -> Option<Kind> {
        Some(match desc.as_bytes().first()? {
            b'J' => Kind::Long,
            b'F' => Kind::Float,
            b'D' => Kind::Double,
            b'L' | b'[' => Kind::Ref,
            b'Z' | b'B' | b'C' | b'S' | b'I' => Kind::Int,
            _ => return None,
        })
    }

    pub(super) fn of_array(kind: ArrayKind) -> Kind {
        match kind {
            ArrayKind::Long => Kind::Long,
            ArrayKind::Float => Kind::Float,
            ArrayKind::Double => Kind::Double,
            ArrayKind::Ref => Kind::Ref,
            _ => Kind::Int,
        }
    }

    pub(super) fn is_wide(self) -> bool {
        matches!(self, Kind::Long | Kind::Double)
    }
}

/// Locals and operand stack at one point.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct State {
    pub(super) locals: Vec<Kind>,
    pub(super) stack: Vec<Kind>,
}

impl State {
    pub(super) fn pop(&mut self) -> Option<Kind> {
        self.stack.pop()
    }

    fn expect(&mut self, kind: Kind) -> Option<()> {
        (self.stack.pop()? == kind).then_some(())
    }

    pub(super) fn set_local(&mut self, idx: u16, kind: Kind) -> Option<()> {
        *self.locals.get_mut(usize::from(idx))? = kind;
        if kind.is_wide() {
            if let Some(hole) = self.locals.get_mut(usize::from(idx) + 1) {
                *hole = Kind::Top;
            }
        }
        Some(())
    }

    /// Merge `other` in; `Some(changed)`, or `None` when the stacks disagree.
    fn merge(&mut self, other: &State) -> Option<bool> {
        if self.stack != other.stack {
            return None;
        }
        Some(self.merge_locals(&other.locals))
    }

    fn merge_locals(&mut self, other: &[Kind]) -> bool {
        let mut changed = false;
        for (a, &b) in self.locals.iter_mut().zip(other) {
            if *a != b && *a != Kind::Top {
                *a = Kind::Top;
                changed = true;
            }
        }
        changed
    }
}

pub(super) struct Insn {
    pub(super) pc: usize,
    pub(super) next: usize,
    pub(super) ins: Ins,
}

pub(super) struct Flow {
    /// Reachable instructions by pc.
    pub(super) insns: BTreeMap<usize, Insn>,
    /// State on entry to every reachable block start.
    pub(super) blocks: BTreeMap<usize, State>,
}

/// Kinds of the parameters, receiver first.
pub(super) fn param_kinds(method: &MethodData) -> Vec<Kind> {
    let is_static = method.access_flags & bdj_classfile::AccessFlags::STATIC != 0;
    let receiver = (!is_static).then_some(Kind::Ref);
    receiver.into_iter().chain(method.parsed.params().iter().filter_map(Kind::of)).collect()
}

/// More operands than this and the checked interpreter's hard cap applies.
const MAX_STACK: usize = crate::interp::OPERAND_STACK_HARD_CAP;
/// Mirrors the checked interpreter's cap on reserved locals.
const MAX_LOCALS: usize = 1024;

pub(super) fn analyze(owner: &ClassEntry, method: &MethodData, code: &CodeData) -> Option<Flow> {
    let mut locals = vec![Kind::Top; usize::from(code.max_locals)];
    if locals.len() > MAX_LOCALS {
        return None;
    }
    let mut at = 0;
    for kind in param_kinds(method) {
        *locals.get_mut(at)? = kind;
        at += if kind.is_wide() { 2 } else { 1 };
    }
    if at > locals.len() {
        return None;
    }
    let insns = reachable(owner, code)?;
    let mut flow = Flow { insns, blocks: BTreeMap::new() };
    let entry = State { locals, stack: Vec::new() };
    flow.solve(owner, method, code, entry)?;
    Some(flow)
}

/// Decode everything reachable from the entry and from handlers.
fn reachable(owner: &ClassEntry, code: &CodeData) -> Option<BTreeMap<usize, Insn>> {
    let mut insns = BTreeMap::new();
    let mut work = vec![0usize];
    work.extend(code.exception_table.iter().map(|r| usize::from(r.handler_pc())));
    while let Some(pc) = work.pop() {
        if insns.contains_key(&pc) {
            continue;
        }
        let (ins, next) = decode(&code.bytes, pc, owner.major_version).ok()?;
        let insn = Insn { pc, next, ins };
        insn.for_each_target(|t| work.push(t))?;
        if insn.falls_through() {
            work.push(next);
        }
        insns.insert(pc, insn);
    }
    // Two instructions sharing bytes means a branch into the middle of one.
    let mut end = 0;
    for i in insns.values() {
        if i.pc < end {
            return None;
        }
        end = i.next;
    }
    Some(insns)
}

impl Insn {
    /// Absolute branch targets; `None` for a negative one.
    pub(super) fn for_each_target(&self, mut f: impl FnMut(usize)) -> Option<()> {
        let abs = |rel: i32| usize::try_from(self.pc as i64 + i64::from(rel)).ok();
        match &self.ins {
            Ins::If { target, .. }
            | Ins::IfICmp { target, .. }
            | Ins::IfAcmp { target, .. }
            | Ins::IfNull { target, .. }
            | Ins::Goto(target)
            | Ins::GotoW(target) => f(abs(*target)?),
            Ins::TableSwitch { default, targets, .. } => {
                f(abs(*default)?);
                for t in targets {
                    f(abs(*t)?);
                }
            }
            Ins::LookupSwitch { default, pairs } => {
                f(abs(*default)?);
                for (_, t) in pairs {
                    f(abs(*t)?);
                }
            }
            _ => {}
        }
        Some(())
    }

    pub(super) fn falls_through(&self) -> bool {
        !matches!(
            self.ins,
            Ins::Goto(_)
                | Ins::GotoW(_)
                | Ins::TableSwitch { .. }
                | Ins::LookupSwitch { .. }
                | Ins::Return(_)
                | Ins::AThrow
        )
    }

    pub(super) fn is_branch(&self) -> bool {
        matches!(
            self.ins,
            Ins::If { .. }
                | Ins::IfICmp { .. }
                | Ins::IfAcmp { .. }
                | Ins::IfNull { .. }
                | Ins::Goto(_)
                | Ins::GotoW(_)
                | Ins::TableSwitch { .. }
                | Ins::LookupSwitch { .. }
        )
    }
}

impl Flow {
    fn solve(&mut self, owner: &ClassEntry, method: &MethodData, code: &CodeData, entry: State) -> Option<()> {
        // Every branch target, branch fall-through and handler starts a block.
        let mut starts = std::collections::BTreeSet::from([0usize]);
        for i in self.insns.values() {
            i.for_each_target(|t| {
                starts.insert(t);
            })?;
            if i.is_branch() && i.falls_through() {
                starts.insert(i.next);
            }
        }
        starts.extend(code.exception_table.iter().map(|r| usize::from(r.handler_pc())));

        let pool = owner.cf.constant_pool();
        let mut work = vec![0usize];
        self.blocks.insert(0, entry);
        while let Some(start) = work.pop() {
            let mut state = self.blocks.get(&start)?.clone();
            let mut pc = start;
            loop {
                let insn = self.insns.get(&pc)?;
                for row in &code.exception_table {
                    if (usize::from(row.start_pc())..usize::from(row.end_pc())).contains(&pc) {
                        let handler = State { locals: state.locals.clone(), stack: vec![Kind::Ref] };
                        merge_into(&mut self.blocks, &mut work, usize::from(row.handler_pc()), &handler)?;
                    }
                }
                effect(&insn.ins, pool, method, &mut state)?;
                if state.stack.len() > MAX_STACK {
                    return None;
                }
                let mut ok = Some(());
                insn.for_each_target(|t| {
                    ok = ok.and_then(|()| merge_into(&mut self.blocks, &mut work, t, &state));
                })?;
                ok?;
                if !insn.falls_through() {
                    break;
                }
                pc = insn.next;
                if starts.contains(&pc) {
                    merge_into(&mut self.blocks, &mut work, pc, &state)?;
                    break;
                }
            }
        }
        Some(())
    }
}

fn merge_into(blocks: &mut BTreeMap<usize, State>, work: &mut Vec<usize>, at: usize, state: &State) -> Option<()> {
    match blocks.get_mut(&at) {
        Some(known) => {
            if known.merge(state)? {
                work.push(at);
            }
        }
        None => {
            blocks.insert(at, state.clone());
            work.push(at);
        }
    }
    Some(())
}

/// The kind an `ldc`/`ldc2_w` constant pushes.
pub(super) fn constant_kind(pool: &ConstantPool, idx: u16) -> Option<Kind> {
    Some(match pool.slot(idx)? {
        Constant::Integer(_) => Kind::Int,
        Constant::Float(_) => Kind::Float,
        Constant::Long(_) => Kind::Long,
        Constant::Double(_) => Kind::Double,
        Constant::String { .. } | Constant::Class { .. } => Kind::Ref,
        _ => return None,
    })
}

pub(super) fn member_descriptor(pool: &ConstantPool, idx: u16) -> Option<&str> {
    let nat = match pool.slot(idx)? {
        Constant::FieldRef { name_and_type_index, .. }
        | Constant::MethodRef { name_and_type_index, .. }
        | Constant::InterfaceMethodRef { name_and_type_index, .. } => *name_and_type_index,
        _ => return None,
    };
    pool.name_and_type_descriptor(nat)
}

/// Parameter kinds (receiver excluded) and result kind of a method reference.
pub(super) fn call_shape(pool: &ConstantPool, idx: u16) -> Option<(Vec<Kind>, Option<Kind>)> {
    let desc = member_descriptor(pool, idx)?;
    match bdj_classfile::MethodDescriptor::parse(desc).ok()? {
        bdj_classfile::descriptor::MemberDescriptor::Method(m) => {
            let params = m.params().iter().map(Kind::of).collect::<Option<Vec<_>>>()?;
            Some((params, Kind::of(m.ret())))
        }
        _ => None,
    }
}

/// The source and result kinds of a unary numeric instruction.
pub(super) fn unary(ins: &Ins) -> Option<(Kind, Kind)> {
    use Kind::{Double, Float, Int, Long};
    Some(match ins {
        Ins::INeg | Ins::I2B | Ins::I2C | Ins::I2S => (Int, Int),
        Ins::LNeg => (Long, Long),
        Ins::FNeg => (Float, Float),
        Ins::DNeg => (Double, Double),
        Ins::I2L => (Int, Long),
        Ins::I2F => (Int, Float),
        Ins::I2D => (Int, Double),
        Ins::L2I => (Long, Int),
        Ins::L2F => (Long, Float),
        Ins::L2D => (Long, Double),
        Ins::F2I => (Float, Int),
        Ins::F2L => (Float, Long),
        Ins::F2D => (Float, Double),
        Ins::D2I => (Double, Int),
        Ins::D2L => (Double, Long),
        Ins::D2F => (Double, Float),
        _ => return None,
    })
}

/// Left operand, right operand and result kinds of a binary instruction.
pub(super) fn binary(ins: &Ins) -> Option<(Kind, Kind, Kind)> {
    use Kind::{Double, Float, Int, Long};
    Some(match ins {
        Ins::IAdd | Ins::ISub | Ins::IMul | Ins::IDiv | Ins::IRem | Ins::IShl | Ins::IShr
        | Ins::IUShr | Ins::IAnd | Ins::IOr | Ins::IXor => (Int, Int, Int),
        Ins::LAdd | Ins::LSub | Ins::LMul | Ins::LDiv | Ins::LRem | Ins::LAnd | Ins::LOr
        | Ins::LXor => (Long, Long, Long),
        Ins::LShl | Ins::LShr | Ins::LUShr => (Long, Int, Long),
        Ins::FAdd | Ins::FSub | Ins::FMul | Ins::FDiv | Ins::FRem => (Float, Float, Float),
        Ins::DAdd | Ins::DSub | Ins::DMul | Ins::DDiv | Ins::DRem => (Double, Double, Double),
        Ins::LCmp => (Long, Long, Int),
        Ins::FCmpL | Ins::FCmpG => (Float, Float, Int),
        Ins::DCmpL | Ins::DCmpG => (Double, Double, Int),
        _ => return None,
    })
}

/// Apply one instruction to `s`; `None` when it does not type-check.
pub(super) fn effect(ins: &Ins, pool: &ConstantPool, method: &MethodData, s: &mut State) -> Option<()> {
    if let Some((from, to)) = unary(ins) {
        s.expect(from)?;
        s.stack.push(to);
        return Some(());
    }
    if let Some((a, b, to)) = binary(ins) {
        s.expect(b)?;
        s.expect(a)?;
        s.stack.push(to);
        return Some(());
    }
    match ins {
        Ins::Nop | Ins::Goto(_) | Ins::GotoW(_) => {}
        Ins::AconstNull => s.stack.push(Kind::Ref),
        Ins::Iconst(_) | Ins::Bipush(_) | Ins::Sipush(_) => s.stack.push(Kind::Int),
        Ins::Lconst(_) => s.stack.push(Kind::Long),
        Ins::Fconst(_) => s.stack.push(Kind::Float),
        Ins::Dconst(_) => s.stack.push(Kind::Double),
        Ins::Ldc(i) | Ins::LdcW(i) | Ins::Ldc2W(i) => s.stack.push(constant_kind(pool, *i)?),
        Ins::LoadLocal(i) => {
            let kind = *s.locals.get(usize::from(*i))?;
            if kind == Kind::Top {
                return None;
            }
            s.stack.push(kind);
        }
        Ins::StoreLocal(i) => {
            let kind = s.pop()?;
            s.set_local(*i, kind)?;
        }
        Ins::Iinc { idx, .. } => {
            if *s.locals.get(usize::from(*idx))? != Kind::Int {
                return None;
            }
        }
        Ins::Pop => {
            s.pop()?;
        }
        Ins::Pop2 | Ins::Dup | Ins::DupX1 | Ins::DupX2 | Ins::Dup2 | Ins::Dup2X1 | Ins::Dup2X2
        | Ins::Swap => shuffle(ins, &mut s.stack, |k| k.is_wide())?,
        Ins::ArrayLoad(kind) => {
            s.expect(Kind::Int)?;
            s.expect(Kind::Ref)?;
            s.stack.push(Kind::of_array(*kind));
        }
        Ins::ArrayStore(kind) => {
            s.expect(Kind::of_array(*kind))?;
            s.expect(Kind::Int)?;
            s.expect(Kind::Ref)?;
        }
        Ins::If { .. } | Ins::TableSwitch { .. } | Ins::LookupSwitch { .. } => s.expect(Kind::Int)?,
        Ins::IfICmp { .. } => {
            s.expect(Kind::Int)?;
            s.expect(Kind::Int)?;
        }
        Ins::IfAcmp { .. } => {
            s.expect(Kind::Ref)?;
            s.expect(Kind::Ref)?;
        }
        Ins::IfNull { .. } | Ins::AThrow | Ins::MonitorEnter | Ins::MonitorExit => s.expect(Kind::Ref)?,
        Ins::Return(kind) => {
            let (want, got) = (Kind::of(method.parsed.ret()), return_kind(*kind));
            if want != got {
                return None;
            }
            if let Some(kind) = got {
                s.expect(kind)?;
            }
        }
        Ins::GetStatic(i) => s.stack.push(Kind::of_descriptor(member_descriptor(pool, *i)?)?),
        Ins::PutStatic(i) => s.expect(Kind::of_descriptor(member_descriptor(pool, *i)?)?)?,
        Ins::GetField(i) => {
            s.expect(Kind::Ref)?;
            s.stack.push(Kind::of_descriptor(member_descriptor(pool, *i)?)?);
        }
        Ins::PutField(i) => {
            s.expect(Kind::of_descriptor(member_descriptor(pool, *i)?)?)?;
            s.expect(Kind::Ref)?;
        }
        Ins::Invoke(kind, i) => {
            let (params, ret) = call_shape(pool, *i)?;
            for p in params.iter().rev() {
                s.expect(*p)?;
            }
            if *kind != crate::decoder::InvokeKind::Static {
                s.expect(Kind::Ref)?;
            }
            s.stack.extend(ret);
        }
        Ins::New(_) => s.stack.push(Kind::Ref),
        Ins::NewArray(_) | Ins::ANewArray(_) => {
            s.expect(Kind::Int)?;
            s.stack.push(Kind::Ref);
        }
        Ins::MultiANewArray { dims, .. } => {
            for _ in 0..*dims {
                s.expect(Kind::Int)?;
            }
            s.stack.push(Kind::Ref);
        }
        Ins::ArrayLength | Ins::InstanceOf(_) => {
            s.expect(Kind::Ref)?;
            s.stack.push(Kind::Int);
        }
        Ins::CheckCast(_) => {
            s.expect(Kind::Ref)?;
            s.stack.push(Kind::Ref);
        }
        _ => return None,
    }
    Some(())
}

fn return_kind(kind: RetKind) -> Option<Kind> {
    match kind {
        RetKind::Void => None,
        RetKind::Int => Some(Kind::Int),
        RetKind::Long => Some(Kind::Long),
        RetKind::Float => Some(Kind::Float),
        RetKind::Double => Some(Kind::Double),
        RetKind::Ref => Some(Kind::Ref),
    }
}

/// The untyped stack instructions, over any entry type. `None` when the operands fit no form in the
/// JVMS.
pub(super) fn shuffle<T: Clone>(ins: &Ins, stack: &mut Vec<T>, wide: impl Fn(&T) -> bool) -> Option<()> {
    /// Pop one wide or two narrow entries.
    fn group<T>(stack: &mut Vec<T>, wide: &impl Fn(&T) -> bool) -> Option<Vec<T>> {
        let top = stack.pop()?;
        if wide(&top) {
            return Some(vec![top]);
        }
        let below = stack.pop().filter(|b| !wide(b))?;
        Some(vec![below, top])
    }
    fn narrow<T>(stack: &mut Vec<T>, wide: &impl Fn(&T) -> bool) -> Option<Vec<T>> {
        stack.pop().filter(|v| !wide(v)).map(|v| vec![v])
    }
    if matches!(ins, Ins::Dup) {
        // The checked interpreter also accepts a wide `dup`; real code never has one.
        let v = narrow(stack, &wide)?;
        stack.extend(v.iter().cloned());
        stack.extend(v);
        return Some(());
    }
    let (top, below) = match ins {
        Ins::Pop2 => {
            group(stack, &wide)?;
            return Some(());
        }
        Ins::Swap => {
            let a = narrow(stack, &wide)?;
            let b = narrow(stack, &wide)?;
            stack.extend(a);
            stack.extend(b);
            return Some(());
        }
        Ins::Dup2 => (group(stack, &wide)?, Vec::new()),
        Ins::DupX1 => (narrow(stack, &wide)?, narrow(stack, &wide)?),
        Ins::DupX2 => (narrow(stack, &wide)?, group(stack, &wide)?),
        Ins::Dup2X1 => (group(stack, &wide)?, narrow(stack, &wide)?),
        Ins::Dup2X2 => (group(stack, &wide)?, group(stack, &wide)?),
        _ => return None,
    };
    stack.extend(top.iter().cloned());
    stack.extend(below);
    stack.extend(top);
    Some(())
}
