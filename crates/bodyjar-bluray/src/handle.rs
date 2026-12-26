//! What a `BLURAY *` points to, and how calls get at it.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

use bodyjar::playback::TitleList;
use bodyjar::{Player, RegisterFile, SoundEffect};

use crate::gate::Gate;
use crate::info::InfoTable;
use crate::meta::MetaTable;
use crate::overlay::Overlays;
use crate::settings::Settings;

pub struct Bluray {
    pub registers: RegisterFile,
    pub settings: Mutex<Settings>,
    pub overlays: Arc<Overlays>,
    pub no_disc: InfoTable,
    pub disc: OnceLock<OpenDisc>,
    /// The host wants the events of `bodyjar.h` too.
    pub extended_events: AtomicBool,
    calls: Calls,
}

pub struct OpenDisc {
    pub player: Player,
    pub info: InfoTable,
    pub titles: Mutex<Titles>,
    pub meta: OnceLock<MetaTable>,
    pub sounds: OnceLock<Arc<Vec<SoundEffect>>>,
    /// Guards the host's own read functions.
    pub gate: Arc<Gate>,
}

#[derive(Default)]
pub struct Titles {
    pub list: Option<TitleList>,
    /// An index into the list.
    pub current: u32,
}

impl Bluray {
    pub fn new() -> Self {
        Self {
            registers: RegisterFile::new(),
            settings: Mutex::default(),
            overlays: Arc::default(),
            no_disc: InfoTable::without_disc(),
            disc: OnceLock::new(),
            extended_events: AtomicBool::new(false),
            calls: Calls::default(),
        }
    }

    pub fn player(&self) -> Option<&Player> {
        self.disc.get().map(|d| &d.player)
    }

    /// Ends playback and waits until no other thread is in here.
    pub fn close(&self) {
        if let Some(disc) = self.disc.get() {
            disc.player.close();
        }
        self.calls.wait_for_none();
        self.overlays.clear();
    }
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs a call from C. A bug in here must not unwind into C code.
pub fn guard<R>(fallback: R, call: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or(fallback)
}

/// Runs a call on a handle, or returns `fallback` for a null one.
///
/// # Safety
/// `bd` is null or came from `bd_init` and is not closed yet.
pub unsafe fn with<R>(bd: *const Bluray, fallback: R, call: impl FnOnce(&Bluray) -> Option<R>) -> R {
    let Some(bd) = bd.as_ref() else { return fallback };
    let _running = bd.calls.enter();
    match catch_unwind(AssertUnwindSafe(|| call(bd))) {
        Ok(Some(result)) => result,
        _ => fallback,
    }
}

/// Like [`with`], for calls that need an open disc.
///
/// # Safety
/// As for [`with`].
pub unsafe fn with_player<R>(
    bd: *const Bluray,
    fallback: R,
    call: impl FnOnce(&Player) -> Option<R>,
) -> R {
    with(bd, fallback, |bd| call(bd.player()?))
}

/// Counts the threads inside the library.
#[derive(Default)]
struct Calls {
    running: Mutex<usize>,
    finished: Condvar,
}

impl Calls {
    fn enter(&self) -> Running<'_> {
        *lock(&self.running) += 1;
        Running(self)
    }

    fn wait_for_none(&self) {
        let running = lock(&self.running);
        drop(self.finished.wait_while(running, |n| *n > 0));
    }
}

struct Running<'a>(&'a Calls);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut running = lock(&self.0.running);
        *running -= 1;
        // Notified with the lock held: afterwards the handle may be gone.
        self.0.finished.notify_all();
    }
}
