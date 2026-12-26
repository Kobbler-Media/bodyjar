//! Encoded pictures, which a host may keep with `bd_refcnt_inc`.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;

use crate::handle::{guard, lock};
use crate::types::Run;

struct Shared {
    owners: usize,
    _runs: Vec<Run>,
}

/// By address.
static SHARED: Mutex<BTreeMap<usize, Shared>> = Mutex::new(BTreeMap::new());

/// A picture with one owner, this.
pub struct SharedRuns(*const Run);

impl SharedRuns {
    pub fn new(runs: Vec<Run>) -> Self {
        let start = runs.as_ptr();
        lock(&SHARED).insert(start as usize, Shared { owners: 1, _runs: runs });
        Self(start)
    }

    pub fn as_ptr(&self) -> *const Run {
        self.0
    }
}

impl Drop for SharedRuns {
    fn drop(&mut self) {
        release(self.0 as usize);
    }
}

fn release(address: usize) {
    let mut shared = lock(&SHARED);
    if let Some(entry) = shared.get_mut(&address) {
        entry.owners -= 1;
        if entry.owners == 0 {
            shared.remove(&address);
        }
    }
}

/// Keeps a `BD_OVERLAY.img` past the callback.
#[no_mangle]
pub extern "C" fn bd_refcnt_inc(object: *const c_void) -> *const c_void {
    guard((), || {
        if let Some(entry) = lock(&SHARED).get_mut(&(object as usize)) {
            entry.owners += 1;
        }
    });
    object
}

#[no_mangle]
pub extern "C" fn bd_refcnt_dec(object: *const c_void) {
    guard((), || release(object as usize));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_lives_until_its_last_owner_lets_go() {
        let runs = SharedRuns::new(vec![Run { len: 1, color: 2 }]);
        let object = runs.as_ptr().cast();
        let alive = || lock(&SHARED).contains_key(&(object as usize));
        assert_eq!(bd_refcnt_inc(object), object);
        drop(runs);
        assert!(alive());
        bd_refcnt_dec(object);
        assert!(!alive());
        bd_refcnt_dec(object);
        bd_refcnt_dec(std::ptr::null());
    }
}
