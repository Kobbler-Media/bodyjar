//! Entry points that exist so that programs link, and fail.
//!
//! The registers and parsed files are libbluray's private structures: nothing
//! outside of it can get or read one.

use std::ffi::{c_char, c_int, c_uint, c_void};
use std::ptr::null_mut;

macro_rules! no_file {
    ($($read:ident, $free:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $read(_path: *const c_char) -> *mut c_void {
            null_mut()
        }

        #[no_mangle]
        pub extern "C" fn $free(_file: *mut c_void) {}
    )*};
}

no_file! {
    bd_read_mpls, bd_free_mpls;
    bd_read_mobj, bd_free_mobj;
    bd_read_bdjo, bd_free_bdjo;
}

#[no_mangle]
pub extern "C" fn bd_psr_read(_registers: *mut c_void, _number: c_uint) -> u32 {
    u32::MAX
}

#[no_mangle]
pub extern "C" fn bd_psr_write(_registers: *mut c_void, _number: c_uint, _value: u32) -> c_int {
    -1
}

#[no_mangle]
pub extern "C" fn bd_gpr_read(_registers: *mut c_void, _number: c_uint) -> u32 {
    0
}

#[no_mangle]
pub extern "C" fn bd_gpr_write(_registers: *mut c_void, _number: c_uint, _value: u32) -> c_int {
    -1
}

#[no_mangle]
pub extern "C" fn bd_psr_register_cb(
    _registers: *mut c_void,
    _callback: *const c_void,
    _handle: *mut c_void,
) {
}

#[no_mangle]
pub extern "C" fn bd_psr_unregister_cb(
    _registers: *mut c_void,
    _callback: *const c_void,
    _handle: *mut c_void,
) {
}
