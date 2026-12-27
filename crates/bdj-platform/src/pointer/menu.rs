//! The running menu, as steering sees it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bdj_vm::thread::{ThreadId, ThreadState, ThreadTable};
use bdj_vm::Machine;

use crate::dvb::event::receive_key;
use crate::gui::pixels::Content;
use crate::gui::plane::Plane;

use super::steer::{Cancelled, Eye, Key, Stage};
use super::Host;

/// Pressed, typed and released.
const ALL_EDGES: i32 = 0b111 << 29;

/// How often the machine's threads are looked at while waiting.
const SLICE: Duration = Duration::from_millis(4);
/// What it may take to put the highlight back where it was.
const RETURN: Duration = Duration::from_millis(2500);
/// How much slower time passes while the menu is still working on something.
const DRAG: u32 = 4;

/// Whether the menu has nothing to do but wait. On a busy or slow device that takes longer, and it
/// tells more about whether a key had its effect than a clock does.
struct Threads {
    table: Arc<ThreadTable>,
    // Those that have not been seen waiting yet. Some never do: the one that stands for the host,
    // and any that runs in the background all the time.
    tireless: Vec<ThreadId>,
}

impl Threads {
    fn of(machine: &Machine) -> Threads {
        let table = machine.thread_table();
        let mut threads = Threads { table, tireless: Vec::new() };
        threads.tireless = threads.busy();
        threads
    }

    fn busy(&self) -> Vec<ThreadId> {
        let is_busy = |s| matches!(s, ThreadState::Runnable | ThreadState::Blocked);
        self.table.live_records().iter().filter(|t| is_busy(t.state())).map(|t| t.id()).collect()
    }

    fn are_busy(&mut self) -> bool {
        let busy = self.busy();
        self.tireless.retain(|t| busy.contains(t));
        busy.iter().any(|t| !self.tireless.contains(t))
    }
}

fn param(key: Key) -> i32 {
    ALL_EDGES
        | match key {
            Key::Popup => 11,
            Key::Up => 12,
            Key::Down => 13,
            Key::Left => 14,
            Key::Right => 15,
            Key::Enter => 16,
        }
}

/// Press a key; `false` when the session has ended.
pub fn press(host: &dyn Host, key: Key) -> bool {
    host.with(&mut |machine, session| {
        receive_key(machine, session, param(key));
    })
}

/// A menu while one event is being dealt with.
pub struct Menu<'a> {
    host: &'a dyn Host,
    plane: Arc<Plane>,
    // The keys the menu had when nobody but us was pressing any.
    keys: u64,
    threads: Option<Threads>,
    // Keys that make the menu ask for another title are not followed by more.
    asked: Arc<AtomicU64>,
    asked_before: u64,
    // Being held up does not count: however long a slice takes, only a slice has passed.
    time: Duration,
    counted: Instant,
    is_current: &'a dyn Fn() -> bool,
    // No key is pressed after this moment of real time.
    end: Instant,
}

impl<'a> Menu<'a> {
    /// `is_current` tells whether the event still matters, and `end` when nobody waits for it any more.
    pub fn new(
        host: &'a dyn Host,
        plane: &Arc<Plane>,
        epoch: Duration,
        is_current: &'a dyn Fn() -> bool,
        end: Instant,
    ) -> Menu<'a> {
        let (mut threads, mut asked) = (None, Arc::default());
        host.with(&mut |machine, session| {
            threads = Some(Threads::of(machine));
            asked = session.titles_asked();
        });
        Menu {
            host,
            plane: Arc::clone(plane),
            keys: plane.watch().keys(),
            threads,
            asked_before: asked.load(Ordering::Relaxed),
            asked,
            time: epoch,
            counted: Instant::now(),
            is_current,
            end,
        }
    }

    /// How many keys the menu had when only ours came since this began.
    pub fn keys(&self) -> u64 {
        self.keys
    }

    pub fn is_over(&self) -> bool {
        Instant::now() >= self.end
    }

    /// Let the time since the last call pass.
    fn count(&mut self) {
        let is_busy = self.threads.as_mut().is_some_and(Threads::are_busy);
        let passed = self.counted.elapsed().min(SLICE);
        self.time += if is_busy { passed / DRAG } else { passed };
        self.counted = Instant::now();
    }

    fn check(&self) -> Result<(), Cancelled> {
        let is_same_title = self.asked.load(Ordering::Relaxed) == self.asked_before;
        let undisturbed = (self.is_current)() && self.plane.watch().keys() == self.keys;
        (is_same_title && undisturbed && !self.is_over()).then_some(()).ok_or(Cancelled)
    }
}

fn look(plane: &Plane, eye: &mut Eye, now: u64) {
    let painted = plane.watch().take();
    if painted.is_empty() {
        return;
    }
    if let Content::Ready(raster) = &*plane.screen().lock() {
        eye.look(raster.pixels(), &painted, now);
    }
}

impl Stage for Menu<'_> {
    fn now(&self) -> u64 {
        self.time.as_millis() as u64
    }

    fn is_late(&self) -> bool {
        Instant::now() + RETURN >= self.end
    }

    fn wait(&mut self, until: u64) -> Result<(), Cancelled> {
        let until = Duration::from_millis(until);
        self.check()?;
        self.count();
        while self.time < until && !self.plane.watch().has_news() {
            let slice = (until - self.time).clamp(Duration::from_millis(1), SLICE);
            self.plane.watch().wait(Instant::now() + slice);
            self.count();
            self.check()?;
        }
        Ok(())
    }

    fn show(&mut self, eye: &mut Eye) {
        look(&self.plane, eye, self.now());
    }

    fn press(
        &mut self,
        key: Key,
        eye: &mut Eye,
        expected: &mut dyn FnMut(&Eye) -> bool,
    ) -> Result<bool, Cancelled> {
        let mut pressed = Err(Cancelled);
        let is_open = self.host.with(&mut |machine, session| {
            // Host keys go through the same machine, so none can slip in from here on.
            if self.check().is_err() {
                return;
            }
            look(&self.plane, eye, self.time.as_millis() as u64);
            pressed = Ok(expected(eye));
            if pressed == Ok(true) {
                receive_key(machine, session, param(key));
                self.keys = self.plane.watch().keys();
            }
        });
        if is_open { pressed } else { Err(Cancelled) }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::gui::GuiState;
    use crate::harness::Harness;
    use crate::mock::MockNavigator;
    use crate::session::Session;

    struct Idle(Mutex<Harness>);

    impl Host for Idle {
        fn with(&self, run: &mut dyn FnMut(&mut Machine, &Session)) -> bool {
            let mut harness = self.0.lock().unwrap();
            let session = harness.session.clone();
            run(&mut harness.machine, &session);
            true
        }
    }

    #[test]
    fn no_key_is_pressed_once_the_time_is_up() {
        let harness = Harness::new(Vec::new());
        harness.open(Arc::new(Mutex::new(MockNavigator::new())));
        let plane = GuiState::lock(&harness.session).plane();
        let host = Idle(Mutex::new(harness));
        for (left, want) in [(Duration::from_secs(60), Ok(true)), (Duration::ZERO, Err(Cancelled))] {
            let keys = plane.watch().keys();
            let mut menu = Menu::new(&host, &plane, Duration::ZERO, &|| true, Instant::now() + left);
            let mut eye = Eye::new(1920, 1080);
            assert_eq!(menu.press(Key::Enter, &mut eye, &mut |_| true), want);
            assert_eq!(plane.watch().keys() - keys, u64::from(want.is_ok()));
            assert_eq!(menu.wait(1).is_err(), want.is_err());
        }
    }
}
