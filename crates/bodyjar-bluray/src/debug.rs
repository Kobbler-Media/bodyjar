//! Messages, filtered by the mask players and `BD_DEBUG_MASK` set.

use std::ffi::c_char;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Once};

use bodyjar::{LogLevel, LogSink};

use crate::handle::lock;
use crate::memory::c_string;

const BLURAY: u32 = 0x40;
const CRITICAL: u32 = 0x800;
const BDJ: u32 = 0x2000;

type Handler = unsafe extern "C" fn(*const c_char);

static MASK: AtomicU32 = AtomicU32::new(CRITICAL);
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);
static FROM_ENVIRONMENT: Once = Once::new();

fn mask() -> &'static AtomicU32 {
    FROM_ENVIRONMENT.call_once(|| {
        if let Some(value) = std::env::var("BD_DEBUG_MASK").ok().and_then(|v| parse(&v)) {
            MASK.store(value, Ordering::Relaxed);
        }
    });
    &MASK
}

/// Decimal, or hexadecimal after `0x`.
fn parse(value: &str) -> Option<u32> {
    match value.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    }
}

pub fn sink() -> LogSink {
    Arc::new(|level, message| {
        let wanted = match level {
            LogLevel::Error => CRITICAL,
            LogLevel::Info => BLURAY,
            LogLevel::Disc => BDJ,
        };
        if mask().load(Ordering::Relaxed) & wanted != 0 {
            write(message);
        }
    })
}

pub fn error(message: impl std::fmt::Display) {
    sink()(LogLevel::Error, &message.to_string());
}

fn write(message: &str) {
    let handler = *lock(&HANDLER);
    match handler {
        // SAFETY: the host set it for this, and the text ends with a NUL.
        Some(handler) => unsafe { handler(c_string(&format!("{message}\n")).as_ptr()) },
        None => eprintln!("{message}"),
    }
}

#[no_mangle]
pub extern "C" fn bd_set_debug_handler(handler: Option<Handler>) {
    *lock(&HANDLER) = handler;
}

#[no_mangle]
pub extern "C" fn bd_set_debug_mask(value: u32) {
    mask().store(value, Ordering::Relaxed);
}

#[no_mangle]
pub extern "C" fn bd_get_debug_mask() -> u32 {
    mask().load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn masks_are_decimal_or_hexadecimal() {
        assert_eq!(["0x2800", "10240", "all"].map(super::parse), [Some(0x2800), Some(0x2800), None]);
    }
}
