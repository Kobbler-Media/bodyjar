//! Files for the host: those on the disc, and the default file system that it
//! can replace.

use std::ffi::{c_char, c_int, c_void};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};

use bdj_disc::DiscSource;

use crate::gate::Gate;
use crate::handle::{guard, lock, with, Bluray};
use crate::lifecycle::Source;
use crate::memory::{char_array, malloc_copy};
use crate::sources::{text, HostFile, HostFiles};
use crate::types::{Dir, DirEntry, DirOpener, File, FileOpener};

/// Reads a whole file of the disc.
///
/// # Safety
/// The pointers are null or valid, as for every function here.
pub unsafe fn read_file(
    bd: *mut Bluray,
    prefix: &str,
    path: *const c_char,
    data: *mut *mut c_void,
    size: *mut i64,
) -> c_int {
    if data.is_null() || size.is_null() {
        return 0;
    }
    *data = null_mut();
    with(bd, 0, |bd| {
        let path = format!("/{prefix}{}", text(path)?.trim_start_matches('/'));
        let bytes = bd.player()?.disc().files().read(&path).ok()?;
        *data = malloc_copy(&bytes);
        *size = bytes.len() as i64;
        Some((!(*data).is_null()).into())
    })
}

/// The caller frees `*data` with `free()`.
#[no_mangle]
pub unsafe extern "C" fn bd_read_file(
    bd: *mut Bluray,
    path: *const c_char,
    data: *mut *mut c_void,
    size: *mut i64,
) -> c_int {
    read_file(bd, "", path, data, size)
}

#[no_mangle]
pub unsafe extern "C" fn bd_open_dir(bd: *mut Bluray, path: *const c_char) -> *mut Dir {
    with(bd, null_mut(), |bd| {
        let entries = bd.player()?.disc().files().list(&format!("/{}", text(path)?)).ok()?;
        Some(export_dir(entries.into_iter().map(|e| e.name).collect()))
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_open_file_dec(bd: *mut Bluray, path: *const c_char) -> *mut File {
    with(bd, null_mut(), |bd| {
        let source = bd.player()?.disc().files().open(&format!("/{}", text(path)?)).ok()?;
        Some(export_file(Box::new(DiscFile { source, at: 0 })))
    })
}

struct FileSystem {
    file: FileOpener,
    dir: DirOpener,
    /// The host replaced one of them.
    replaced: bool,
}

static FILE_SYSTEM: Mutex<FileSystem> =
    Mutex::new(FileSystem { file: open_file, dir: open_dir, replaced: false });

/// Replaces how files are opened, and returns the function in use before.
#[no_mangle]
pub extern "C" fn bd_register_file(opener: Option<FileOpener>) -> FileOpener {
    let mut fs = lock(&FILE_SYSTEM);
    fs.replaced |= opener.is_some();
    std::mem::replace(&mut fs.file, opener.unwrap_or(open_file))
}

#[no_mangle]
pub extern "C" fn bd_register_dir(opener: Option<DirOpener>) -> DirOpener {
    let mut fs = lock(&FILE_SYSTEM);
    fs.replaced |= opener.is_some();
    std::mem::replace(&mut fs.dir, opener.unwrap_or(open_dir))
}

/// A folder or an image as the host's own functions see it, if it has any.
pub fn open_with_host_openers(path: &str, gate: &Arc<Gate>) -> Option<Source> {
    let (file, dir) = {
        let fs = lock(&FILE_SYSTEM);
        fs.replaced.then_some((fs.file, fs.dir))?
    };
    let root = path.trim_end_matches('/').to_string();
    let c_path = crate::memory::c_string(&format!("{root}/BDMV"));
    // SAFETY: the host registered these for such paths.
    unsafe {
        let folder = dir(c_path.as_ptr());
        if !folder.is_null() {
            if let Some(close) = (*folder).close {
                close(folder);
            }
            return Some(Source::Files(Arc::new(HostFiles::absolute(root, dir, file, gate.clone()))));
        }
        let image = file(crate::memory::c_string(path).as_ptr(), c"rb".as_ptr());
        let image = (!image.is_null()).then(|| HostFile::new(image, gate.clone()))?;
        Some(Source::Image(Arc::new(image.ok()?)))
    }
}

unsafe extern "C" fn open_file(path: *const c_char, mode: *const c_char) -> *mut File {
    guard(null_mut(), || {
        let (Some(path), Some(mode)) = (text(path), text(mode)) else { return null_mut() };
        let file = match mode.starts_with('w') {
            true => std::fs::File::create(path),
            false => std::fs::File::open(path),
        };
        file.map_or(null_mut(), |f| export_file(Box::new(SystemFile { file: f, ended: false })))
    })
}

unsafe extern "C" fn open_dir(path: *const c_char) -> *mut Dir {
    guard(null_mut(), || {
        let Some(Ok(entries)) = text(path).map(std::fs::read_dir) else { return null_mut() };
        let name = |e: std::io::Result<std::fs::DirEntry>| e.ok()?.file_name().into_string().ok();
        export_dir(entries.filter_map(name).collect())
    })
}

/// What is behind a `BD_FILE_H` of ours.
trait OpenFile {
    fn seek(&mut self, to: SeekFrom) -> Option<u64>;
    fn has_ended(&self) -> bool;
    fn read(&mut self, buf: &mut [u8]) -> Option<usize>;
    fn write(&mut self, buf: &[u8]) -> Option<usize>;
}

struct SystemFile {
    file: std::fs::File,
    ended: bool,
}

impl OpenFile for SystemFile {
    fn seek(&mut self, to: SeekFrom) -> Option<u64> {
        self.ended = false;
        self.file.seek(to).ok()
    }

    fn has_ended(&self) -> bool {
        self.ended
    }

    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        let mut done = 0;
        while done < buf.len() && !self.ended {
            let n = self.file.read(&mut buf[done..]).ok()?;
            self.ended = n == 0;
            done += n;
        }
        Some(done)
    }

    fn write(&mut self, buf: &[u8]) -> Option<usize> {
        self.file.write_all(buf).ok().map(|()| buf.len())
    }
}

struct DiscFile {
    source: Box<dyn DiscSource>,
    at: u64,
}

impl OpenFile for DiscFile {
    fn seek(&mut self, to: SeekFrom) -> Option<u64> {
        self.at = match to {
            SeekFrom::Start(at) => at,
            SeekFrom::Current(by) => self.at.checked_add_signed(by)?,
            SeekFrom::End(by) => self.source.len().checked_add_signed(by)?,
        };
        Some(self.at)
    }

    fn has_ended(&self) -> bool {
        self.at >= self.source.len()
    }

    fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
        let left = self.source.len().saturating_sub(self.at);
        let n = left.min(buf.len() as u64) as usize;
        self.source.read_at(self.at, &mut buf[..n]).ok()?;
        self.at += n as u64;
        Some(n)
    }

    fn write(&mut self, _: &[u8]) -> Option<usize> {
        None
    }
}

fn export_file(file: Box<dyn OpenFile>) -> *mut File {
    Box::into_raw(Box::new(File {
        internal: Box::into_raw(Box::new(file)).cast(),
        close: Some(file_close),
        seek: Some(file_seek),
        tell: Some(file_tell),
        eof: Some(file_eof),
        read: Some(file_read),
        write: Some(file_write),
    }))
}

unsafe fn on_file<R>(file: *mut File, fallback: R, act: impl FnOnce(&mut dyn OpenFile) -> Option<R>) -> R {
    let act = || {
        let inside = file.as_mut()?.internal.cast::<Box<dyn OpenFile>>().as_mut()?;
        act(inside.as_mut())
    };
    guard(None, act).unwrap_or(fallback)
}

unsafe extern "C" fn file_close(file: *mut File) {
    if !file.is_null() {
        let file = Box::from_raw(file);
        drop(Box::from_raw(file.internal.cast::<Box<dyn OpenFile>>()));
    }
}

unsafe extern "C" fn file_seek(file: *mut File, offset: i64, origin: i32) -> i64 {
    on_file(file, -1, |f| {
        let to = match origin {
            0 => SeekFrom::Start(offset.try_into().ok()?),
            1 => SeekFrom::Current(offset),
            2 => SeekFrom::End(offset),
            _ => return None,
        };
        Some(f.seek(to)? as i64)
    })
}

unsafe extern "C" fn file_tell(file: *mut File) -> i64 {
    on_file(file, -1, |f| Some(f.seek(SeekFrom::Current(0))? as i64))
}

unsafe extern "C" fn file_eof(file: *mut File) -> c_int {
    on_file(file, 1, |f| Some(f.has_ended().into()))
}

unsafe extern "C" fn file_read(file: *mut File, buf: *mut u8, size: i64) -> i64 {
    on_file(file, -1, |f| {
        let size = usize::try_from(size).ok().filter(|_| !buf.is_null())?;
        Some(f.read(std::slice::from_raw_parts_mut(buf, size))? as i64)
    })
}

unsafe extern "C" fn file_write(file: *mut File, buf: *const u8, size: i64) -> i64 {
    on_file(file, -1, |f| {
        let size = usize::try_from(size).ok().filter(|_| !buf.is_null())?;
        Some(f.write(std::slice::from_raw_parts(buf, size))? as i64)
    })
}

fn export_dir(mut names: Vec<String>) -> *mut Dir {
    names.reverse();
    Box::into_raw(Box::new(Dir {
        internal: Box::into_raw(Box::new(names)).cast(),
        close: Some(dir_close),
        read: Some(dir_read),
    }))
}

unsafe extern "C" fn dir_close(dir: *mut Dir) {
    if !dir.is_null() {
        let dir = Box::from_raw(dir);
        drop(Box::from_raw(dir.internal.cast::<Vec<String>>()));
    }
}

/// 0 for an entry, 1 after the last one.
unsafe extern "C" fn dir_read(dir: *mut Dir, entry: *mut DirEntry) -> c_int {
    let (Some(dir), Some(entry)) = (dir.as_mut(), entry.as_mut()) else { return -1 };
    let Some(name) = (*dir.internal.cast::<Vec<String>>()).pop() else { return 1 };
    entry.d_name = char_array(&name);
    0
}
