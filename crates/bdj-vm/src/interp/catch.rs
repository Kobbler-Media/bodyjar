//! Exception dispatch, shared by both execution tiers.

use std::sync::Arc;

use super::linkage::class_descriptor;
use super::{Machine, HANDLER_ENTRY_CAP};
use crate::error::{JavaFault, StackElement, Thrown, VmError};
use crate::mem::JRef;
use crate::resolve::{ClassEntry, MethodData, ScopeId};
use crate::trace::Switch;
use crate::values::Value;

static FAULT_TRACE: Switch = Switch::new("BDJ_FAULT_TRACE");
static CATCH_DEBUG: Switch = Switch::new("BODYJAR_CATCH_DEBUG");

/// Where a method catches an exception.
pub(crate) struct Caught {
    pub(crate) handler_pc: usize,
    pub(crate) exception: Value,
}

struct Row {
    handler_pc: usize,
    /// The handler lies inside the range it protects.
    self_covering: bool,
}

impl Machine {
    /// Find the handler for `e` raised at `pc`. `Err` is what propagates to the caller; the method
    /// is then added to the pending stack trace. `entries` counts this activation's entries into
    /// handlers that lie inside their own range.
    pub(crate) fn catch(
        &mut self,
        owner: &Arc<ClassEntry>,
        method: &Arc<MethodData>,
        pc: usize,
        e: VmError,
        entries: &mut usize,
    ) -> Result<Caught, VmError> {
        let mark = self.mem.open_locals(true);
        self.carry(&e);
        let caught = self.find_catch(owner, method, pc, e, entries);
        self.mem.close_locals(mark);
        caught
    }

    fn find_catch(
        &mut self,
        owner: &Arc<ClassEntry>,
        method: &Arc<MethodData>,
        pc: usize,
        e: VmError,
        entries: &mut usize,
    ) -> Result<Caught, VmError> {
        if FAULT_TRACE.is_on() {
            if let VmError::Java(f) = &e {
                eprintln!("[fault-trace] frame={}.{}{} pc={pc}: {f}", owner.name, method.name, method.descriptor);
            }
        }
        // A trap ends execution; nothing in Java can catch it.
        let class = match &e {
            VmError::Trap(_) => return Err(e),
            VmError::Java(f) => match f.java_class() {
                Some(c) => c.to_string(),
                None => return Err(e),
            },
            VmError::Thrown(t) => t.class_name.clone(),
        };
        let Some(row) = self.find_handler(owner, method, pc, self.exception_scope(&e), &class)? else {
            self.unwind_trace.push(StackElement {
                class: owner.name.clone(),
                method: method.name.clone(),
                bci: pc,
            });
            return Err(e);
        };
        if row.self_covering {
            *entries += 1;
            if *entries > HANDLER_ENTRY_CAP {
                return Err(JavaFault::StackOverflowError.into());
            }
        }
        self.unwind_trace.clear();
        let exception = self.exception_object(e, &class);
        if CATCH_DEBUG.is_on() {
            eprintln!(
                "[catch-debug] handler entry {}.{} -> pc={} pushing {exception:?} ({class})",
                owner.name, method.name, row.handler_pc
            );
        }
        Ok(Caught { handler_pc: row.handler_pc, exception })
    }

    /// The scope of the class of `e`.
    pub(super) fn exception_scope(&self, e: &VmError) -> ScopeId {
        match e {
            VmError::Thrown(Thrown { obj: Some(obj), .. }) => self.runtime_scope(*obj),
            _ => ScopeId::ROOT,
        }
    }

    /// The object `e`, an instance of `class`, stands for.
    pub(super) fn exception_object(&mut self, e: VmError, class: &str) -> Value {
        match e {
            VmError::Thrown(mut t) => match t.obj.take() {
                Some(obj) => Value::Ref(obj),
                None => self.materialize_throwable(&t.class_name, None),
            },
            VmError::Java(f) => self.materialize_throwable(class, f.java_message().as_deref()),
            VmError::Trap(_) => Value::Ref(JRef::NULL),
        }
    }

    /// The first exception-table row covering `pc` whose type matches.
    fn find_handler(
        &mut self,
        owner: &Arc<ClassEntry>,
        method: &Arc<MethodData>,
        pc: usize,
        scope: ScopeId,
        thrown: &str,
    ) -> Result<Option<Row>, VmError> {
        let rows = method.code.as_ref().map_or(&[][..], |c| &c.exception_table);
        for r in rows {
            let range = usize::from(r.start_pc())..usize::from(r.end_pc());
            if !range.contains(&pc) {
                continue;
            }
            let matched = r.catch_type() == 0 || {
                let target = class_descriptor(owner.cf.constant_pool(), r.catch_type())?;
                self.catch_matches(scope, thrown, owner.scope, &target)?
            };
            if CATCH_DEBUG.is_on() {
                eprintln!(
                    "[catch-debug] {}.{} pc={pc} thrown={thrown} row {range:?} -> {} matched={matched}",
                    owner.name,
                    method.name,
                    r.handler_pc()
                );
            }
            if matched {
                let handler_pc = usize::from(r.handler_pc());
                return Ok(Some(Row { handler_pc, self_covering: range.contains(&handler_pc) }));
            }
        }
        Ok(None)
    }
}
