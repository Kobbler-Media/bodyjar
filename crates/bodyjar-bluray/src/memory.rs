//! Memory that C code reads, and in part frees.

use std::any::Any;
use std::ffi::{c_char, c_void, CString};

/// Text for C; anything after an embedded NUL is lost.
pub fn c_string(text: &str) -> CString {
    let end = text.find('\0').unwrap_or(text.len());
    CString::new(&text[..end]).unwrap_or_default()
}

/// Copies into memory that the caller releases with `free()`.
pub fn malloc_copy(data: &[u8]) -> *mut c_void {
    // SAFETY: the block is at least as long as what is copied into it.
    unsafe {
        let block = libc::malloc(data.len().max(1));
        if !block.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), block.cast(), data.len());
        }
        block
    }
}

/// Keeps alive what a C structure points to.
#[derive(Default)]
pub struct Arena(Vec<Box<dyn Any>>);

impl Arena {
    /// Null if there are no items.
    pub fn array<T: 'static>(&mut self, mut items: Vec<T>) -> *mut T {
        if items.is_empty() {
            return std::ptr::null_mut();
        }
        let start = items.as_mut_ptr();
        self.0.push(Box::new(items));
        start
    }

    pub fn text(&mut self, text: &str) -> *mut c_char {
        let mut bytes = c_string(text).into_bytes_with_nul();
        let start = bytes.as_mut_ptr().cast();
        self.0.push(Box::new(bytes));
        start
    }
}

/// A structure for C together with everything it points to.
#[repr(C)]
pub struct Tree<T> {
    root: T,
    arena: Arena,
}

impl<T> Tree<T> {
    pub fn build(fill: impl FnOnce(&mut Arena) -> T) -> Self {
        let mut arena = Arena::default();
        Self { root: fill(&mut arena), arena }
    }

    /// Hands it to C, to be released with [`Tree::release`].
    pub fn into_raw(self) -> *mut T {
        Box::into_raw(Box::new(self)).cast()
    }

    pub fn as_ptr(&self) -> *const T {
        &self.root
    }

    /// # Safety
    /// `root` is null or came from [`Tree::into_raw`], once.
    pub unsafe fn release(root: *mut T) {
        if !root.is_null() {
            drop(Box::from_raw(root.cast::<Self>()));
        }
    }
}

/// Fills a fixed character array, always ending it with a NUL.
pub fn char_array<const N: usize>(text: &str) -> [c_char; N] {
    let mut out = [0; N];
    for (to, from) in out[..N - 1].iter_mut().zip(text.bytes()) {
        *to = from as c_char;
    }
    out
}
