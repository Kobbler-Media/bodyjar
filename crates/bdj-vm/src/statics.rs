//! Storage for a class's static fields.
//!
//! Each field is one atomic word whose type is fixed by its descriptor, so the
//! interpreter reads and writes statics without a lock while host threads can
//! still look at them. References are stored as handle bits.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LockResult, Mutex, MutexGuard};

use crate::mem::JRef;
use crate::values::Value;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum CellKind {
    Int,
    Long,
    Float,
    Double,
    Ref,
    /// The second slot of a `long`/`double`.
    Hole,
}

/// The static fields of one class, indexed by slot.
#[derive(Debug)]
pub struct Statics {
    cells: Box<[AtomicU64]>,
    kinds: Box<[CellKind]>,
    editor: Mutex<()>,
}

fn encode(v: &Value) -> (CellKind, u64) {
    match v {
        Value::Int(i) => (CellKind::Int, u64::from(*i as u32)),
        Value::Long(l) => (CellKind::Long, *l as u64),
        Value::Float(f) => (CellKind::Float, u64::from(f.to_bits())),
        Value::Double(d) => (CellKind::Double, d.to_bits()),
        Value::Ref(r) => (CellKind::Ref, u64::from(r.0)),
        Value::SlotHole | Value::ReturnAddr(_) => (CellKind::Hole, 0),
    }
}

fn decode(kind: CellKind, bits: u64) -> Value {
    match kind {
        CellKind::Int => Value::Int(bits as u32 as i32),
        CellKind::Long => Value::Long(bits as i64),
        CellKind::Float => Value::Float(f32::from_bits(bits as u32)),
        CellKind::Double => Value::Double(f64::from_bits(bits)),
        CellKind::Ref => Value::Ref(JRef(bits as u32)),
        CellKind::Hole => Value::SlotHole,
    }
}

impl Statics {
    /// Fields with these initial values; each value also fixes its slot's type.
    pub fn new(initial: &[Value]) -> Statics {
        let (kinds, cells): (Vec<_>, Vec<_>) =
            initial.iter().map(encode).map(|(k, bits)| (k, AtomicU64::new(bits))).unzip();
        Statics {
            cells: cells.into(),
            kinds: kinds.into(),
            editor: Mutex::new(()),
        }
    }

    pub fn get(&self, slot: usize) -> Option<Value> {
        let bits = self.cells.get(slot)?.load(Ordering::Relaxed);
        Some(decode(self.kinds[slot], bits))
    }

    /// Write a slot; `false` when it does not exist or holds another type.
    pub fn set(&self, slot: usize, v: &Value) -> bool {
        let (kind, bits) = encode(v);
        match self.cells.get(slot) {
            Some(cell) if self.kinds[slot] == kind && kind != CellKind::Hole => {
                cell.store(bits, Ordering::Relaxed);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn cell(&self, slot: usize) -> Option<&AtomicU64> {
        self.cells.get(slot)
    }

    /// The non-null references, as collection roots.
    pub(crate) fn refs(&self) -> impl Iterator<Item = JRef> + '_ {
        let cells = self.cells.iter().zip(&self.kinds);
        cells
            .filter(|(_, k)| **k == CellKind::Ref)
            .map(|(c, _)| JRef(c.load(Ordering::Relaxed)  as u32))
            .filter(|r| !r.is_null())
    }

    /// Edit all slots as one `Vec`. The guard works on a copy; dropping it stores the
    /// slots that changed. Never fails.
    pub fn lock(&self) -> LockResult<StaticsGuard<'_>> {
        let editor = self.editor.lock().unwrap_or_else(|e| e.into_inner());
        let values: Vec<Value> = (0..self.cells.len()).filter_map(|i| self.get(i)).collect();
        Ok(StaticsGuard { statics: self, before: values.clone(), values, _editor: editor })
    }
}

/// See [`Statics::lock`].
#[derive(Debug)]
pub struct StaticsGuard<'a> {
    statics: &'a Statics,
    before: Vec<Value>,
    values: Vec<Value>,
    _editor: MutexGuard<'a, ()>,
}

impl Deref for StaticsGuard<'_> {
    type Target = Vec<Value>;

    fn deref(&self) -> &Vec<Value> {
        &self.values
    }
}

impl DerefMut for StaticsGuard<'_> {
    fn deref_mut(&mut self) -> &mut Vec<Value> {
        &mut self.values
    }
}

impl Drop for StaticsGuard<'_> {
    fn drop(&mut self) {
        for (i, (v, before)) in self.values.iter().zip(&self.before).enumerate() {
            if v != before {
                self.statics.set(i, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_keep_their_type_and_guard_writes_back() {
        let s = Statics::new(&[Value::Int(1), Value::Long(-2), Value::SlotHole, Value::Ref(JRef::NULL)]);
        assert!(s.set(0, &Value::Int(-7)));
        assert!(!s.set(0, &Value::Float(1.0)), "type confusion is refused");
        assert!(!s.set(2, &Value::SlotHole) && !s.set(9, &Value::Int(0)));
        s.lock().unwrap()[3] = Value::Ref(JRef(0x101));
        assert_eq!(s.refs().collect::<Vec<_>>(), vec![JRef(0x101)]);
        let all = [Value::Int(-7), Value::Long(-2), Value::SlotHole, Value::Ref(JRef(0x101))];
        assert_eq!(**s.lock().unwrap(), all);
    }
}
