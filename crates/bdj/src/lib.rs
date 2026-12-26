//! Where the VM, the disc reader and the platform come together: `bdj-vm` and
//! `bdj-disc` do not know each other, so tests that need both live here.
//! Players use the `bodyjar` crate.
#![forbid(unsafe_code)]

pub use bdj_platform::discvfs;
pub use bdj_platform::DiscVfs;
