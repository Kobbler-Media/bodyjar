//! Discs that the host reads for us.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Arc, Mutex};

use bdj_disc::{DirEntry, DiscFiles, DiscSource, Error, Result, SECTOR_SIZE};

use crate::gate::Gate;
use crate::handle::lock;
use crate::memory::c_string;
use crate::types::{self, Dir, File, ReadBlocks, RelativeDirOpener, RelativeFileOpener};

const FROM_START: i32 = 0;
const FROM_END: i32 = 2;

fn failure(what: impl Into<String>) -> Error {
    Error::Io(std::io::Error::other(what.into()))
}

/// An image behind a `read_blocks` callback.
pub struct BlockSource {
    pub handle: *mut c_void,
    pub read_blocks: ReadBlocks,
    pub gate: Arc<Gate>,
}

// SAFETY: the callback is only called through the gate, by one thread at a
// time, which is all that hosts of this interface have to provide for.
unsafe impl Send for BlockSource {}
unsafe impl Sync for BlockSource {}

impl BlockSource {
    fn read_sectors(&self, first: u64, buf: &mut [u8]) -> Result<()> {
        let mut done = 0;
        while done < buf.len() {
            let left = &mut buf[done..];
            let lba = c_int::try_from(first + (done / SECTOR_SIZE) as u64);
            let lba = lba.map_err(|_| failure("sector number out of range"))?;
            let wanted = c_int::try_from(left.len() / SECTOR_SIZE).unwrap_or(c_int::MAX);
            // SAFETY: `left` holds `wanted` sectors.
            let read = self.gate.pass(|| unsafe {
                (self.read_blocks)(self.handle, left.as_mut_ptr().cast(), lba, wanted)
            });
            match read {
                Some(n) if n > 0 && n <= wanted => done += n as usize * SECTOR_SIZE,
                Some(_) => return Err(failure(format!("the host cannot read sector {lba}"))),
                None => return Err(failure("the disc was closed")),
            }
        }
        Ok(())
    }
}

impl DiscSource for BlockSource {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let sector = SECTOR_SIZE as u64;
        let skip = (offset % sector) as usize;
        if skip == 0 && buf.len().is_multiple_of(SECTOR_SIZE) {
            return self.read_sectors(offset / sector, buf);
        }
        let mut whole = vec![0; (skip + buf.len()).next_multiple_of(SECTOR_SIZE)];
        self.read_sectors(offset / sector, &mut whole)?;
        buf.copy_from_slice(&whole[skip..skip + buf.len()]);
        Ok(())
    }

    /// The interface has no way to ask, so this is as far as it can reach.
    fn len(&self) -> u64 {
        c_int::MAX as u64 * SECTOR_SIZE as u64
    }
}

enum Openers {
    /// Paths relative to the disc's root.
    Relative { handle: *mut c_void, dir: RelativeDirOpener, file: RelativeFileOpener },
    /// Whole paths, below `root`.
    Absolute { root: String, dir: types::DirOpener, file: types::FileOpener },
}

/// A disc whose files the host opens.
pub struct HostFiles {
    openers: Openers,
    gate: Arc<Gate>,
}

// SAFETY: as for `BlockSource`.
unsafe impl Send for HostFiles {}
unsafe impl Sync for HostFiles {}

impl HostFiles {
    pub fn relative(
        handle: *mut c_void,
        dir: RelativeDirOpener,
        file: RelativeFileOpener,
        gate: Arc<Gate>,
    ) -> Self {
        Self { openers: Openers::Relative { handle, dir, file }, gate }
    }

    pub fn absolute(
        root: String,
        dir: types::DirOpener,
        file: types::FileOpener,
        gate: Arc<Gate>,
    ) -> Self {
        Self { openers: Openers::Absolute { root, dir, file }, gate }
    }

    fn open_dir(&self, path: &str) -> Option<HostDir> {
        let path = path.trim_matches('/');
        // SAFETY: the host registered these for such paths.
        let dir = self.gate.pass(|| unsafe {
            match &self.openers {
                Openers::Relative { handle, dir, .. } => dir(*handle, c_string(path).as_ptr()),
                Openers::Absolute { root, dir, .. } => {
                    dir(c_string(&format!("{root}/{path}")).as_ptr())
                }
            }
        })?;
        (!dir.is_null()).then(|| HostDir { dir, gate: self.gate.clone() })
    }
}

impl DiscFiles for HostFiles {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>> {
        let relative = path.trim_matches('/');
        // SAFETY: the host registered these for such paths.
        let file = self.gate.pass(|| unsafe {
            match &self.openers {
                Openers::Relative { handle, file, .. } => {
                    file(*handle, c_string(relative).as_ptr())
                }
                Openers::Absolute { root, file, .. } => {
                    let path = c_string(&format!("{root}/{relative}"));
                    file(path.as_ptr(), c"rb".as_ptr())
                }
            }
        });
        let file = file.filter(|f| !f.is_null()).ok_or_else(|| Error::NotFound(path.into()))?;
        Ok(Box::new(HostFile::new(file, self.gate.clone())?))
    }

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        let listing = self.open_dir(dir).ok_or_else(|| Error::NotFound(dir.into()))?;
        let names = std::iter::from_fn(|| listing.next()).filter(|n| n != "." && n != "..");
        // Files on a disc all have extensions, and its directories have none.
        Ok(names.map(|name| DirEntry { is_dir: !name.contains('.'), name, size: 0 }).collect())
    }
}

struct HostDir {
    dir: *mut Dir,
    gate: Arc<Gate>,
}

impl HostDir {
    fn next(&self) -> Option<String> {
        let mut entry = types::DirEntry { d_name: [0; 256] };
        // SAFETY: `dir` is open until this is dropped.
        let failed = self.gate.pass(|| unsafe { (*self.dir).read.map(|f| f(self.dir, &mut entry)) });
        entry.d_name[255] = 0;
        // SAFETY: the array ends with a NUL.
        let name = unsafe { CStr::from_ptr(entry.d_name.as_ptr()) };
        (failed?? == 0).then(|| name.to_string_lossy().into_owned())
    }
}

impl Drop for HostDir {
    fn drop(&mut self) {
        // SAFETY: this was the only user.
        self.gate.pass(|| unsafe { (*self.dir).close.map(|f| f(self.dir)) });
    }
}

/// A file the host opened.
pub struct HostFile {
    file: *mut File,
    len: u64,
    gate: Arc<Gate>,
    /// Seeking and reading go together.
    turn: Mutex<()>,
}

// SAFETY: used by one thread at a time, through `turn` and the gate.
unsafe impl Send for HostFile {}
unsafe impl Sync for HostFile {}

impl HostFile {
    /// Takes over an open file and closes it in the end.
    pub fn new(file: *mut File, gate: Arc<Gate>) -> Result<Self> {
        let mut host = Self { file, len: 0, gate, turn: Mutex::new(()) };
        host.seek(0, FROM_END)?;
        // SAFETY: the file is open.
        let len = host.gate.pass(|| unsafe { (*file).tell.map(|f| f(file)) }).flatten();
        host.len = len.and_then(|n| n.try_into().ok()).ok_or_else(|| failure("no file length"))?;
        Ok(host)
    }

    fn seek(&self, offset: i64, origin: i32) -> Result<()> {
        let file = self.file;
        // SAFETY: the file is open.
        let at = self.gate.pass(|| unsafe { (*file).seek.map(|f| f(file, offset, origin)) });
        match at.flatten() {
            Some(at) if at >= 0 => Ok(()),
            _ => Err(failure("the host cannot seek")),
        }
    }
}

impl DiscSource for HostFile {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let _turn = lock(&self.turn);
        self.seek(offset as i64, FROM_START)?;
        let mut done = 0;
        while done < buf.len() {
            let left = &mut buf[done..];
            let (file, len) = (self.file, left.len() as i64);
            // SAFETY: the file is open, and `left` is `len` bytes long.
            let read = self
                .gate
                .pass(|| unsafe { (*file).read.map(|f| f(file, left.as_mut_ptr(), len)) });
            match read.flatten() {
                Some(n) if n > 0 && n <= len => done += n as usize,
                _ => return Err(failure("the host's file ended early")),
            }
        }
        Ok(())
    }

    fn len(&self) -> u64 {
        self.len
    }
}

impl Drop for HostFile {
    fn drop(&mut self) {
        let file = self.file;
        // SAFETY: this was the only user.
        self.gate.pass(|| unsafe { (*file).close.map(|f| f(file)) });
    }
}

/// For C strings that may be null.
///
/// # Safety
/// `text` is null or ends with a NUL.
pub unsafe fn text(text: *const c_char) -> Option<String> {
    (!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().into_owned())
}
