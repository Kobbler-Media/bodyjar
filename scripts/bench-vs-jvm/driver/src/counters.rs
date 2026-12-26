//! User-mode instruction and cycle counts for the timed region, through
//! `perf_event_open` (works at perf_event_paranoid 2, no `perf` binary needed).

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

const TYPE_HARDWARE: u32 = 0;
pub const CYCLES: u64 = 0;
pub const INSTRUCTIONS: u64 = 1;
/// `exclude_kernel | exclude_hv` in the attr's flag word.
const USER_ONLY: u64 = (1 << 5) | (1 << 6);

/// `struct perf_event_attr`, first published size (64 bytes).
#[repr(C)]
#[derive(Default)]
struct Attr {
    kind: u32,
    size: u32,
    config: u64,
    sample: u64,
    sample_type: u64,
    read_format: u64,
    flags: u64,
    wakeup: u32,
    bp_type: u32,
    bp_addr: u64,
}

pub struct Counter(Option<OwnedFd>);

impl Counter {
    pub fn start(config: u64) -> Counter {
        let attr = Attr {
            kind: TYPE_HARDWARE,
            size: std::mem::size_of::<Attr>() as u32,
            config,
            flags: USER_ONLY,
            ..Attr::default()
        };
        // SAFETY: `attr` is a live, correctly sized attr; pid 0/cpu -1 is this thread.
        let fd = unsafe { libc::syscall(libc::SYS_perf_event_open, &attr, 0, -1, -1, 0) };
        // SAFETY: a non-negative return is a descriptor we own.
        Counter((fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as i32) }))
    }

    pub fn read(&self) -> u64 {
        let mut v = 0u64;
        if let Some(fd) = &self.0 {
            // SAFETY: reads 8 bytes into `v`.
            unsafe { libc::read(fd.as_raw_fd(), (&raw mut v).cast(), 8) };
        }
        v
    }
}
