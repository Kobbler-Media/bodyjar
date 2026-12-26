//! Exceptions leaving an op, and the collection roots of fast frames.
#![allow(unsafe_code)] // Reads registers named by the reference maps.

use std::sync::Arc;

use super::body::FastFrame;
use super::flow::Kind;
use super::lower::Phase;
use crate::error::{Trap, VmError};
use crate::interp::Machine;
use crate::mem::JRef;

impl Machine {
    /// Deliver `err`, raised by the top frame's current op: enter the first handler
    /// at or above frame `entry`, or pop them all and return what propagates.
    /// Returns the fuel to give back (negative: to charge).
    pub(super) fn unwind_fast(&mut self, entry: usize, mut err: VmError) -> Result<i64, VmError> {
        if matches!(err, VmError::Trap(Trap::StepBudgetExhausted)) {
            // Uncatchable, and the step count is already exact.
            self.pop_frames(entry);
            return Err(err);
        }
        let mut fuel = 0;
        loop {
            let f = self.fast.frames.last().expect("a frame to unwind");
            // SAFETY: a frame's callee outlives it.
            let callee = unsafe { &*f.callee };
            let body = callee.body.as_ref().expect("a translated method");
            let op = body.index_of(f.ip);
            let mut entries = f.handler_entries;
            fuel += i64::from(body.template.refunds[op]);
            let pc = usize::from(body.template.pcs[op]);
            let (owner, method) = (Arc::clone(&callee.owner), Arc::clone(&callee.method));
            match self.catch(&owner, &method, pc, err, &mut entries) {
                Ok(caught) => {
                    let (op, cost) = body.template.handlers[&(caught.handler_pc as u16)];
                    let exception = self.to_word(Kind::Ref, &caught.exception).unwrap_or(0);
                    let f = self.fast.frames.last_mut().expect("the catching frame");
                    f.handler_entries = entries;
                    f.ip = body.op(op as usize);
                    // SAFETY: the exception register is below the frame's register count.
                    unsafe { *f.fp.add(usize::from(body.template.exception_reg)) = exception };
                    self.steps = self.steps.wrapping_sub(fuel as u64).wrapping_add(u64::from(cost));
                    return Ok(fuel - i64::from(cost));
                }
                Err(e) => err = e,
            }
            self.fast.frames.pop();
            self.depth -= 1;
            if self.fast.frames.len() == entry {
                self.steps = self.steps.wrapping_sub(fuel as u64);
                return Err(err);
            }
        }
    }

    pub(super) fn pop_frames(&mut self, entry: usize) {
        while self.fast.frames.len() > entry {
            self.fast.frames.pop();
            self.depth -= 1;
        }
    }

    /// Append every object the fast frames' registers refer to.
    pub(crate) fn push_fast_roots(&self, out: &mut Vec<JRef>) {
        let frames = &self.fast.frames;
        let held = self.mem.held_here();
        for (i, f) in frames.iter().enumerate() {
            let in_call = frames.get(i + 1).is_some_and(|above| !above.is_entry);
            let phase = if in_call { Phase::During } else { Phase::Before };
            self.push_registers(f, phase, held, out);
        }
    }

    /// `held`: this thread owns the heap.
    fn push_registers(&self, f: &FastFrame, phase: Phase, held: bool, out: &mut Vec<JRef>) {
        // SAFETY: a frame's callee outlives it.
        let body = unsafe { &*f.callee }.body.as_ref().expect("a translated method");
        for reg in body.template.maps.refs(body.index_of(f.ip), phase) {
            // SAFETY: the maps only name registers of this frame.
            let addr = unsafe { *f.fp.add(reg) } as u32;
            if held && addr != 0 {
                // SAFETY: a register the maps name holds 0 or a live object.
                out.push(unsafe { self.mem.owned_handle(addr) });
            } else {
                out.extend(self.mem.handle_at(addr));
            }
        }
    }

    /// (depth, class, method, descriptor, pc) of the fast frames, for stack samples.
    pub(crate) fn fast_frame_lines(&self) -> impl Iterator<Item = (usize, String)> + '_ {
        self.fast.frames.iter().map(|f| {
            // SAFETY: a frame's callee outlives it.
            let c = unsafe { &*f.callee };
            let pc = c.body.as_ref().map_or(0, |b| b.template.pcs[b.index_of(f.ip)]);
            (f.depth as usize, format!("{}.{}{}@{pc}", c.owner.name, c.method.name, c.method.descriptor))
        })
    }
}
