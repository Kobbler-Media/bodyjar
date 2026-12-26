//! `TVTimer` as an application sees it: firing, cancelling, repeating, bad arguments and the end
//! of the application. What must not happen is checked against a later task of the same timer:
//! its thread runs tasks in deadline order, so whatever was due before has run by then.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::session::CtxRecord;
use bdj_platform::{natutil, MockNavigator};
use bdj_vm::interp::{set_wall_clock_offset_millis, wall_clock_offset_millis};
use bdj_vm::mem::JRef;

const STARTED: i32 = 0;
const PAUSED: i32 = 3;
const XLET: &str = "input/TimerXlet";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);
const HOUR: i64 = 3600 * 1000;

/// The clock offset is process-wide, so the tests take turns.
static CLOCK: Mutex<()> = Mutex::new(());

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "input/TimerXlet",
            include_bytes!("classes/input/TimerXlet.class").to_vec(),
        ),
        (
            "input/TimerXlet$1",
            include_bytes!("classes/input/TimerXlet$1.class").to_vec(),
        ),
        (
            "input/TimerXlet$2",
            include_bytes!("classes/input/TimerXlet$2.class").to_vec(),
        ),
        (
            "input/TimerXlet$3",
            include_bytes!("classes/input/TimerXlet$3.class").to_vec(),
        ),
    ]
}

/// The live timer threads, by whether they are daemons.
fn timer_threads(h: &Harness) -> Vec<bool> {
    let live = h.machine.thread_table().live_records();
    live.iter()
        .filter(|r| !r.is_terminated() && r.name().starts_with("Timer-"))
        .map(|r| r.is_daemon())
        .collect()
}

struct World {
    h: Harness,
    ctx: JRef,
    _clock: MutexGuard<'static, ()>,
}

impl World {
    fn new(mode: &str) -> World {
        let clock = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut h = Harness::new(fixture_classes());
        h.open(Arc::new(Mutex::new(MockNavigator::new())));
        let ctx = h.load_app(&AppSpec {
            oid: 0x1234,
            aid: 0x5678,
            xlet_class: XLET.to_string(),
            home: "/bd/home".to_string(),
            args: vec![mode.to_string()],
            scope: None,
        });
        h.init_app(ctx);
        assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init");
        h.start_app_with_args(ctx, &[mode]);
        assert!(h.wait_state(ctx, STARTED, WATCHDOG), "start");
        World { h, ctx, _clock: clock }
    }

    fn count(&self, line: &str) -> usize {
        self.h.captured().lines().filter(|l| *l == line).count()
    }

    fn expect(&mut self, line: &str) {
        let printed = self.h.wait_for(|h| h.captured().lines().any(|l| l == line), WATCHDOG);
        assert!(printed, "no {line:?} in:\n{}", self.h.captured());
    }

    /// Let everything the xlet's timer has due within `delay` milliseconds run.
    fn run_timer_for(&mut self, delay: i64) {
        let app = self.h.session.context(self.ctx).expect("a context");
        let timer = natutil::fget_ref(&mut self.h.machine, app.tv_timer.expect("a TVTimer"), "timer").expect("its timer");
        // Any object with a `run()` will do.
        let last = natutil::alloc(&mut self.h.machine, "java/lang/Thread").expect("task");
        self.h.machine.timer_schedule(timer, last, delay, None, false).expect("schedule");
        if delay >= HOUR {
            set_wall_clock_offset_millis(wall_clock_offset_millis() + delay);
        }
        // The wheel holds a scheduled task by a global handle.
        let ran = self.h.wait_for(|h| !h.machine.memory().handles().is_global(last), WATCHDOG);
        assert!(ran, "timer stuck");
    }

    fn finish(mut self) {
        self.h.release_app(self.ctx);
        self.h.shutdown().expect("shutdown");
    }
}

#[test]
fn a_timer_fires_once_on_its_own_daemon_thread() {
    let mut w = World::new("fire");
    w.expect("fire");
    let out = w.h.captured();
    let at = |line: &str| out.lines().position(|l| l == line).unwrap_or_else(|| panic!("no {line}"));
    assert!(at("xlet-name:Xlet") < at("scheduled") && at("scheduled") < at("fire"), "{out}");
    assert_eq!(timer_threads(&w.h), [true]);
    w.run_timer_for(100);
    assert_eq!(w.count("fire"), 1);
    w.finish();
}

#[test]
fn a_descheduled_timer_never_fires() {
    let mut w = World::new("cancel");
    w.expect("cancelled");
    w.run_timer_for(2 * HOUR);
    assert_eq!(w.count("fire:late"), 0);
    w.finish();
}

#[test]
fn rescheduling_replaces_the_earlier_schedule() {
    let mut w = World::new("resched");
    w.expect("rescheduled");
    w.run_timer_for(2 * HOUR);
    assert_eq!(w.count("fire:resched"), 0, "the replaced one-hour schedule fired");
    w.run_timer_for(2 * HOUR);
    assert_eq!(w.count("fire:resched"), 1);
    w.finish();
}

#[test]
fn a_repeating_timer_fires_until_descheduled() {
    let mut w = World::new("repeat");
    w.expect("fire:3");
    // Its period is 30 ms.
    w.run_timer_for(100);
    assert_eq!(w.count("fire:4"), 0);
    w.finish();
}

#[test]
fn bad_schedules_are_refused() {
    let iae = "caught:java.lang.IllegalArgumentException";
    let failed = "caught:javax.tv.util.TVTimerScheduleFailedException";
    for (mode, want) in [("nullspec", vec![failed]), ("negtime", vec![iae, iae])] {
        let mut w = World::new(mode);
        w.expect(want[0]);
        if mode == "negtime" {
            w.expect("negtime-done");
        }
        let out = w.h.captured();
        assert_eq!(out.lines().filter(|l| l.starts_with("caught:")).collect::<Vec<_>>(), want);
        assert!(!out.contains("no-fault"), "{out}");
        w.finish();
    }
}

#[test]
fn a_timer_ends_with_its_application() {
    let mut w = World::new("die");
    w.expect("tick");
    assert_eq!(timer_threads(&w.h).len(), 1);
    w.h.notify_destroyed(w.ctx);
    w.h.release_app(w.ctx);
    let group = CtxRecord::group_name_for(0x1234, 0x5678);
    // Without its thread the timer cannot fire again.
    let ended =
        w.h.wait_for(|h| h.live_threads_in(&group) == 0 && timer_threads(h).is_empty(), WATCHDOG);
    assert!(ended, "threads left, {} of them timers", timer_threads(&w.h).len());
    w.h.shutdown().expect("shutdown");
}

#[test]
fn the_default_animation_rate_is_the_same_on_every_thread() {
    let mut w = World::new("faa");
    w.expect("faa:true:true");
    w.expect("faa-timer:true");
    w.finish();
}
