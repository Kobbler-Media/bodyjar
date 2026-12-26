//! Opening and closing discs.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

use bdj_disc::{DiscFiles, DiscSource};
use bodyjar::{HttpRangeSource, Player, PlayerOptions, Result};

use crate::debug;
use crate::files;
use crate::gate::Gate;
use crate::handle::{guard, lock, with, Bluray, OpenDisc, Titles};
use crate::info::InfoTable;
use crate::sources::{BlockSource, HostFiles};
use crate::types::{ReadBlocks, RelativeDirOpener, RelativeFileOpener};

pub enum Source {
    Path(String),
    Image(Arc<dyn DiscSource>),
    Files(Arc<dyn DiscFiles>),
}

fn open(bd: &Bluray, source: Source, gate: Arc<Gate>) -> Result<()> {
    let options = PlayerOptions {
        registers: Some(bd.registers.clone()),
        overlay: Some(bd.overlays.sink()),
        log: Some(debug::sink()),
        ..PlayerOptions::default()
    };
    let player = match source {
        Source::Path(url) if url.starts_with("http://") => {
            Player::open(Arc::new(HttpRangeSource::new(&url)?), options)?
        }
        Source::Path(path) => Player::open_path(Path::new(&path), options)?,
        Source::Image(source) => Player::open(source, options)?,
        Source::Files(files) => Player::open_files(files, options)?,
    };
    lock(&bd.settings).apply(&player);
    let info = InfoTable::read(&player);
    let disc = OpenDisc {
        info,
        player,
        titles: Mutex::new(Titles::default()),
        meta: OnceLock::new(),
        sounds: OnceLock::new(),
        gate,
    };
    // Set by another thread meanwhile? Then that one stays.
    let _ = bd.disc.set(disc);
    if let Some(player) = bd.player() {
        player.set_follows_video_window(bd.extended_events.load(Ordering::Relaxed));
    }
    Ok(())
}

/// Opens a disc in a handle that has none; 1 if there is one to play.
unsafe fn open_in(bd: *mut Bluray, source: Source, gate: Arc<Gate>) -> c_int {
    with(bd, 0, |bd| {
        if bd.disc.get().is_some() {
            debug::error("a disc is open already");
            return None;
        }
        open(bd, source, gate).map_err(debug::error).ok()?;
        Some((*bd.disc.get()?.info.as_ptr()).bluray_detected.into())
    })
}

/// The libbluray release whose interface this is.
#[no_mangle]
pub unsafe extern "C" fn bd_get_version(major: *mut c_int, minor: *mut c_int, micro: *mut c_int) {
    for (to, part) in [(major, 1), (minor, 5), (micro, 1)] {
        if !to.is_null() {
            *to = part;
        }
    }
}

#[no_mangle]
pub extern "C" fn bd_init() -> *mut Bluray {
    guard(null_mut(), || Box::into_raw(Box::new(Bluray::new())))
}

/// `path` is a folder with a `BDMV` directory, an image, a drive or an
/// `http://` address of an image. There is no key file to use: discs have to
/// be decrypted.
#[no_mangle]
pub unsafe extern "C" fn bd_open(path: *const c_char, key_file: *const c_char) -> *mut Bluray {
    let bd = bd_init();
    if bd_open_disc(bd, path, key_file) == 0 {
        bd_close(bd);
        return null_mut();
    }
    bd
}

#[no_mangle]
pub unsafe extern "C" fn bd_open_disc(
    bd: *mut Bluray,
    path: *const c_char,
    _key_file: *const c_char,
) -> c_int {
    if path.is_null() {
        return 0;
    }
    let path = CStr::from_ptr(path).to_string_lossy().into_owned();
    let gate = Arc::new(Gate::default());
    match files::open_with_host_openers(&path, &gate) {
        Some(source) => open_in(bd, source, gate),
        None => open_in(bd, Source::Path(path), gate),
    }
}

/// `read_blocks` reads sectors of 2048 bytes and returns how many it read.
#[no_mangle]
pub unsafe extern "C" fn bd_open_stream(
    bd: *mut Bluray,
    handle: *mut c_void,
    read_blocks: Option<ReadBlocks>,
) -> c_int {
    let Some(read_blocks) = read_blocks else { return 0 };
    let gate = Arc::new(Gate::default());
    let source = BlockSource { handle, read_blocks, gate: gate.clone() };
    open_in(bd, Source::Image(Arc::new(source)), gate)
}

/// Paths passed to the callbacks are relative to the disc's root.
#[no_mangle]
pub unsafe extern "C" fn bd_open_files(
    bd: *mut Bluray,
    handle: *mut c_void,
    open_dir: Option<RelativeDirOpener>,
    open_file: Option<RelativeFileOpener>,
) -> c_int {
    let (Some(open_dir), Some(open_file)) = (open_dir, open_file) else { return 0 };
    let gate = Arc::new(Gate::default());
    let files = HostFiles::relative(handle, open_dir, open_file, gate.clone());
    open_in(bd, Source::Files(Arc::new(files)), gate)
}

/// Returns once every thread is out of the library and no callback runs any
/// more. Reads on other threads fail.
#[no_mangle]
pub unsafe extern "C" fn bd_close(bd: *mut Bluray) {
    if bd.is_null() {
        return;
    }
    guard((), || {
        (*bd).close();
        let bd = Box::from_raw(bd);
        let gate = bd.disc.get().map(|disc| disc.gate.clone());
        // Dropped first: that closes the host's files.
        drop(bd);
        if let Some(gate) = gate {
            gate.shut();
        }
    });
}
