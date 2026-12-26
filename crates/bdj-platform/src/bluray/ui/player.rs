//! The clock and state of one frame-accurate animation, independent of the Java objects.
//!
//! The state lock is held while a frame is copied to the plane, so nothing is drawn after
//! `halt` returns. No Java call or heap access happens under it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::Machine;

use super::buffers::Buffers;
use super::sequence::Sequence;

pub enum Show {
    /// The application's own `paint` method, once per tick.
    Paint,
    Images(Sequence),
    /// Frames the application draws ahead of time.
    Drawn(Buffers),
}

pub struct State {
    pub show: Show,
    /// The media times (ms) to start and stop at.
    pub window: Option<(i64, i64)>,
    // Changes on every start and stop, so an old runner notices.
    run: u64,
    playing: bool,
    started: Option<Started>,
    ticks: u64,
}

#[derive(Clone, Copy)]
struct Started {
    at: Instant,
    media_ms: i64,
}

pub struct Player {
    /// Frames per second.
    pub rate: f32,
    /// The Xlet context that created it.
    pub context: Option<JRef>,
    state: Mutex<State>,
    changed: Condvar,
}

impl Player {
    /// A stopped animation.
    pub fn new(rate: f32, context: Option<JRef>, show: Show, window: Option<(i64, i64)>) -> Arc<Player> {
        Arc::new(Player {
            rate,
            context,
            state: Mutex::new(State { show, window, run: 0, playing: false, started: None, ticks: 0 }),
            changed: Condvar::new(),
        })
    }

    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Begin a run; `None` when already playing.
    pub fn begin(&self) -> Option<u64> {
        let mut st = self.lock();
        if st.playing {
            return None;
        }
        st.playing = true;
        st.run += 1;
        st.started = None;
        st.ticks = 0;
        if let Show::Images(s) = &mut st.show {
            s.rewind_if_finished();
        }
        Some(st.run)
    }

    /// Stop playing; whether it was.
    pub fn halt(&self) -> bool {
        let mut st = self.lock();
        st.run += 1;
        self.changed.notify_all();
        st.end()
    }

    /// Stop playing if `run` is still the current one.
    pub fn finish(&self, run: u64) -> bool {
        let ended = self.if_running(run, State::end).is_some();
        self.changed.notify_all();
        ended
    }

    pub fn playing(&self) -> bool {
        self.lock().playing
    }

    pub fn run(&self) -> u64 {
        self.lock().run
    }

    /// Frame periods completed since the start.
    pub fn completed(&self) -> u64 {
        self.lock().ticks
    }

    /// Work on the state unless the run has ended.
    pub fn if_running<T>(&self, run: u64, f: impl FnOnce(&mut State) -> T) -> Option<T> {
        let mut st = self.lock();
        (st.playing && st.run == run).then(|| f(&mut st))
    }

    pub fn start_clock(&self, run: u64, media_ms: i64) -> bool {
        let started = Started { at: Instant::now(), media_ms };
        let ok = self.if_running(run, |st| st.started = Some(started)).is_some();
        self.changed.notify_all();
        ok
    }

    /// The media time (ns) of a tick; `None` before the clock runs.
    pub fn media_time_of(&self, tick: u64) -> Option<i64> {
        let started = self.lock().started?;
        let offset = tick as f64 / f64::from(self.rate) * 1e9;
        Some(started.media_ms.saturating_mul(1_000_000).saturating_add(offset as i64))
    }

    /// The tick whose period is running now.
    fn tick_now(&self, st: &State) -> u64 {
        st.started.map_or(0, |s| (s.at.elapsed().as_secs_f64() * f64::from(self.rate)) as u64)
    }

    /// Wait for the next frame period, skipping those already missed. Returns how many
    /// passed, or `None` when the run ended.
    pub fn next_tick(&self, machine: &mut Machine, run: u64) -> Option<u64> {
        let (at, next) = self.if_running(run, |st| {
            let at = st.started.map(|s| s.at)?;
            Some((at, self.tick_now(st).max(st.ticks + 1)))
        })??;
        let due = at + Duration::from_secs_f64(next as f64 / f64::from(self.rate));
        self.sleep(machine, run, due);
        self.if_running(run, |st| {
            let passed = next - st.ticks;
            st.ticks = next;
            self.changed.notify_all();
            passed
        })
    }

    /// Wait until a time unless the run ends first.
    pub fn sleep(&self, machine: &mut Machine, run: u64, due: Instant) {
        self.block(machine, |st| {
            let left = due.saturating_duration_since(Instant::now());
            (st.playing && st.run == run && !left.is_zero()).then_some(left)
        });
    }

    /// Wait while `left` gives a time to go on waiting; it is asked again after every change.
    /// The thread counts as blocked for the collector meanwhile.
    pub fn block(&self, machine: &mut Machine, left: impl Fn(&State) -> Option<Duration>) {
        let gate = machine.stw_gate();
        machine.publish_thread_roots();
        let block = gate.begin_block();
        {
            let mut st = self.lock();
            while let Some(d) = left(&st) {
                st = self.changed.wait_timeout(st, d).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
        drop(block);
    }

    pub fn wake(&self) {
        self.changed.notify_all();
    }
}

impl State {
    fn end(&mut self) -> bool {
        if let Show::Drawn(b) = &mut self.show {
            b.clear();
        }
        std::mem::take(&mut self.playing)
    }

    pub fn run(&self) -> u64 {
        self.run
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Frame periods completed since the start.
    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    /// Uncount frame periods that passed after the last frame.
    pub fn take_back(&mut self, ticks: u64) {
        self.ticks -= ticks;
    }

    pub fn has_started(&self) -> bool {
        self.started.is_some()
    }
}
