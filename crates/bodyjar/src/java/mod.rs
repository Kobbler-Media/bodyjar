//! The BD-J runtime on a thread of its own. The player only ever leaves it
//! messages; it calls back into the player's core for short moments.

mod film;
mod navigator;
mod plane;
mod storage;
mod world;

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError, Weak};
use std::time::Duration;

use bdj_disc::bdmv::{BdjoFile, IndexFile, MovieObjectFile};
use bdj_hdmv::registers::RegisterFile;
use bdj_platform::bluray::storage::{BINDING_UNIT_ROOT_PROPERTY, PERSISTENT_ROOT_PROPERTY};
use bdj_platform::bluray::vfs::{PlatformVfs, PERSISTENT_ROOT};
use bdj_platform::harness::Harness;
use bdj_platform::navigator::Navigator;
use bdj_platform::playback::drain_emissions;
use bdj_platform::pointer::Pointer;
use bdj_platform::titles::{ClassFiles, DiscTitles, TitleManager, TitleSource};
use bdj_platform::{lifecycle, DiscVfs};

use crate::core::Core;
use crate::log::{Log, LogLevel};

pub(crate) use film::Film;
pub(crate) use plane::JavaPlanes;

use navigator::CoreNavigator;
use storage::HostFolder;
use world::{SharedWorld, World};

/// How often timers and title switches advance when nothing wakes the thread.
const POLL: Duration = Duration::from_millis(10);
const LOG_ERROR: &str = "error";

#[derive(Default)]
struct Signals {
    woken: bool,
    stop: bool,
    repaint: bool,
}

#[derive(Default)]
struct Mailbox {
    signals: Mutex<Signals>,
    changed: Condvar,
}

impl Mailbox {
    fn lock(&self) -> MutexGuard<'_, Signals> {
        self.signals.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn post(&self, set: impl FnOnce(&mut Signals)) {
        let mut signals = self.lock();
        signals.woken = true;
        set(&mut signals);
        self.changed.notify_all();
    }

    fn wait(&self) -> Signals {
        let mut signals = self.lock();
        if !signals.woken {
            let waited = self.changed.wait_timeout(signals, POLL);
            signals = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        let stop = signals.stop;
        std::mem::replace(&mut signals, Signals { stop, ..Signals::default() })
    }
}

pub(crate) struct JavaThread {
    mailbox: Arc<Mailbox>,
    ended: Receiver<()>,
    pointer: Arc<Pointer>,
}

impl JavaThread {
    pub fn spawn(core: Weak<Mutex<Core>>, log: Log) -> Option<Self> {
        let mailbox = Arc::<Mailbox>::default();
        let (ending, ended) = channel();
        let world = SharedWorld::default();
        let pointer = Pointer::new(Arc::new(world.clone()))
            .map_err(|e| log.error(format!("no thread for the pointer: {e}")))
            .ok()?;
        let runtime = {
            let mailbox = mailbox.clone();
            let log = log.clone();
            move || {
                let _ending: Sender<()> = ending;
                if let Some(core) = core.upgrade() {
                    run(&core, &world, &mailbox, &log);
                }
            }
        };
        let spawned = std::thread::Builder::new().name("bodyjar-java".into()).spawn(runtime);
        if let Err(e) = spawned {
            log.error(format!("no thread for BD-J: {e}"));
            return None;
        }
        Some(Self { mailbox, ended, pointer: Arc::new(pointer) })
    }

    /// Touch and mouse for the running title.
    pub fn pointer(&self) -> &Arc<Pointer> {
        &self.pointer
    }

    /// There are events to pick up.
    pub fn wake(&self) {
        self.mailbox.post(|_| {});
    }

    /// Send the whole plane again.
    pub fn repaint(&self) {
        self.mailbox.post(|s| s.repaint = true);
    }

    /// Ends the runtime. An app that does not react within `patience` is left
    /// to finish on its own; it can no longer reach the player.
    pub fn stop(self, patience: Duration) {
        self.pointer.stop();
        self.mailbox.post(|s| s.stop = true);
        let _ = self.ended.recv_timeout(patience);
    }
}

/// The disc's titles, with movie objects starting from the live registers.
struct Titles {
    disc: DiscTitles,
    registers: RegisterFile,
}

impl TitleSource for Titles {
    fn index(&self) -> &IndexFile {
        self.disc.index()
    }

    fn movie_objects(&self) -> Result<MovieObjectFile, String> {
        self.disc.movie_objects()
    }

    fn bdjo(&self, name: &str) -> Result<BdjoFile, String> {
        self.disc.bdjo(name)
    }

    fn class_files(&self, entry: &str) -> Result<ClassFiles, String> {
        self.disc.class_files(entry)
    }

    fn registers(&self) -> RegisterFile {
        self.registers.snapshot()
    }
}

fn run(core: &Arc<Mutex<Core>>, shared: &SharedWorld, mailbox: &Mailbox, log: &Log) {
    let (disc, info, registers, planes, storage) = {
        let core = core.lock().unwrap_or_else(PoisonError::into_inner);
        (core.disc.clone(), core.info.clone(), core.registers.clone(), core.java_planes.clone(), core.storage.clone())
    };
    let Some(index) = info.index.clone() else { return };

    let mut harness = Harness::new(Vec::new());
    let mut files = PlatformVfs::new(Arc::new(DiscVfs::over(disc.files().clone())));
    if let Some(folder) = storage {
        files = files.with_persistent_store(Arc::new(HostFolder::new(folder)));
    }
    harness.set_platform_vfs(Arc::new(files));
    for (key, value) in [
        ("bluray.vfs.root", "/"),
        (BINDING_UNIT_ROOT_PROPERTY, "/BDMV/JAR"),
        (PERSISTENT_ROOT_PROPERTY, PERSISTENT_ROOT),
    ] {
        harness.machine.set_property(key.to_string(), value.to_string());
    }
    if let Err(e) = planes.attach(&harness.plane, &harness.background) {
        log.error(format!("no thread for the overlay: {e}"));
        return;
    }
    let navigator: Arc<Mutex<dyn Navigator + Send>> =
        Arc::new(Mutex::new(CoreNavigator::new(core.clone(), disc.clone())));
    harness.session.open(navigator.clone());
    let source = Titles { disc: DiscTitles::with_index(disc.files().clone(), index), registers };
    let mut titles = TitleManager::attach(&harness.session, Arc::new(source));

    shared.open(World::new(harness));

    loop {
        let signals = mailbox.wait();
        if signals.stop {
            break;
        }
        // A read may be holding the core for as long as the disc takes.
        match core.try_lock() {
            Ok(mut core) => core.tick(),
            Err(TryLockError::Poisoned(core)) => core.into_inner().tick(),
            Err(TryLockError::WouldBlock) => {}
        }
        shared.with(|harness| {
            if signals.repaint {
                planes.repaint();
            }
            drain_emissions(&mut harness.machine, &harness.session, &navigator);
            titles.poll(&mut harness.machine, &harness.session);
            if titles.take_failure() {
                core.lock().unwrap_or_else(PoisonError::into_inner).java_failed();
            }
            report(harness, log);
        });
    }

    shared.with(|harness| {
        titles.shutdown(&mut harness.machine, &harness.session);
        if let Err(e) = lifecycle::shutdown(&mut harness.machine, &harness.session) {
            log.error(format!("BD-J shutdown: {e}"));
        }
        report(harness, log);
        planes.detach();
    });
    shared.close();
}

fn report(harness: &Harness, log: &Log) {
    for line in harness.drain_log() {
        let level = if line.level == LOG_ERROR { LogLevel::Error } else { LogLevel::Info };
        log.write(level, format!("{}: {}", line.name, line.msg));
    }
    for line in harness.take_captured().lines() {
        log.write(LogLevel::Disc, line);
    }
}
