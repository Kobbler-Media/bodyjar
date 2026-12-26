//! Small reference lists kept in a Java `Object[]` field, replaced on every change.

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::objects::heap_fault;
use bdj_vm::{JavaFault, Machine, Value};

use crate::natutil::{fget_ref, fset};

const DESC: &str = "[Ljava/lang/Object;";

/// The list's items; empty when the field is null or missing.
pub fn items(machine: &mut Machine, owner: JRef, name: &str) -> Vec<JRef> {
    let Ok(arr) = fget_ref(machine, owner, name) else { return Vec::new() };
    array_items(machine, arr)
}

pub fn array_items(machine: &Machine, arr: JRef) -> Vec<JRef> {
    if arr.is_null() {
        return Vec::new();
    }
    let len = machine.arr_len_of(arr).unwrap_or(0);
    (0..len).filter_map(|i| machine.ref_slot(arr, i).ok()).collect()
}

pub fn set(
    machine: &mut Machine,
    owner: JRef,
    name: &str,
    items: &[JRef],
) -> Result<(), JavaFault> {
    let arr = new_array(machine, "java/lang/Object", items)?;
    fset(machine, owner, name, DESC, Value::Ref(arr))
}

/// Null is ignored.
pub fn add(machine: &mut Machine, owner: JRef, name: &str, item: JRef) -> Result<(), JavaFault> {
    if item.is_null() {
        return Ok(());
    }
    let mut v = items(machine, owner, name);
    v.push(item);
    set(machine, owner, name, &v)
}

/// Remove the last occurrence of an item.
pub fn remove(machine: &mut Machine, owner: JRef, name: &str, item: JRef) -> Result<(), JavaFault> {
    let mut v = items(machine, owner, name);
    if let Some(i) = v.iter().rposition(|x| *x == item) {
        v.remove(i);
        set(machine, owner, name, &v)?;
    }
    Ok(())
}

/// A new Java array of `elem` (an internal class name).
pub fn new_array(machine: &mut Machine, elem: &str, items: &[JRef]) -> Result<JRef, JavaFault> {
    let arr_cls = machine.class_id(&format!("[L{elem};"));
    let elem_cls = machine.class_id(elem);
    let len = i32::try_from(items.len()).unwrap_or(i32::MAX);
    let arr = objmodel::alloc_ref_array(machine.memory_mut(), arr_cls, elem_cls, len)
        .map_err(heap_fault)?;
    for (i, item) in items.iter().enumerate() {
        machine.set_ref_slot(arr, i as u32, *item)?;
    }
    Ok(arr)
}

pub fn new_int_array(machine: &mut Machine, items: &[i32]) -> Result<JRef, JavaFault> {
    let cls = machine.class_id("[I");
    let len = i32::try_from(items.len()).unwrap_or(i32::MAX);
    let arr = objmodel::alloc_prim_array(machine.memory_mut(), cls, len).map_err(heap_fault)?;
    write_ints(machine, arr, 0, items)?;
    Ok(arr)
}

pub fn read_ints(machine: &Machine, arr: JRef, at: i32, len: i32) -> Result<Vec<i32>, JavaFault> {
    if arr.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    Ok(machine.prim_words(arr, at, len)?.into_iter().map(|w| w as i32).collect())
}

pub fn write_ints(
    machine: &mut Machine,
    arr: JRef,
    at: i32,
    items: &[i32],
) -> Result<(), JavaFault> {
    let words: Vec<i64> = items.iter().map(|v| i64::from(*v)).collect();
    machine.set_prim_words(arr, at, &words)
}
