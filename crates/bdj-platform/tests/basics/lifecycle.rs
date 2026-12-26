//! An xlet's life cycle, its callback queue, what ends with it, and bad context handles.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::app::context::{self, Queue};
use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, Navigator};
use bdj_platform::session::{BdjError, CtxRecord};
use bdj_platform::MockNavigator;
use bdj_vm::mem::JRef;
use bdj_vm::Value;

/// `org.dvb.application.AppProxy` states.
const STARTED: i32 = 0;
const PAUSED: i32 = 3;

const XLET: &str = "basics/LifecycleXlet";
const STR_DESC: &str = "Ljava/lang/String;";

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "basics/LifecycleXlet",
            include_bytes!("classes/basics/LifecycleXlet.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$1",
            include_bytes!("classes/basics/LifecycleXlet$1.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$2",
            include_bytes!("classes/basics/LifecycleXlet$2.class").to_vec(),
        ),
        (
            "basics/ThrowingDestroyXlet",
            include_bytes!("classes/basics/ThrowingDestroyXlet.class").to_vec(),
        ),
        (
            "basics/BlockingDestroyXlet",
            include_bytes!("classes/basics/BlockingDestroyXlet.class").to_vec(),
        ),
    ]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec!["alpha".to_string(), "beta".to_string()],
        scope: None,
    }
}

fn started_world() -> (Harness, JRef) {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let ctx = h.load_app(&spec());
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &["alpha", "beta"]);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    (h, ctx)
}

fn count_lines(h: &Harness, prefix: &str) -> usize {
    h.captured()
        .lines()
        .filter(|l| l.starts_with(prefix))
        .count()
}

fn call_void(h: &mut Harness, target: JRef, name: &str, descriptor: &str) {
    match h.machine.call_method(target, name, descriptor, &[]) {
        Ok(_) => {}
        Err(bdj_vm::VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") => {}
        Err(e) => panic!("{name}{descriptor}: {e}"),
    }
}

#[test]
fn lifecycle_order() {
    let (mut h, ctx) = started_world();

    assert!(
        h.wait_for(|h| count_lines(h, "timer") >= 2, WATCHDOG),
        "the timer never fired; captured:\n{}",
        h.captured()
    );

    h.pause_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "pause did not reach PAUSED"
    );
    h.resume_app(ctx);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "resume did not reach STARTED"
    );
    // Release waits for `destroyXlet` to return, so its line is already captured.
    h.release_app(ctx);

    // The second `start` is the resume. Timer lines can come anywhere.
    let captured = h.captured();
    let lines: Vec<&str> = captured
        .lines()
        .filter(|l| *l != "timer")
        .collect();
    assert_eq!(
        lines,
        vec![
            "init",
            "start",
            "args=2",
            "timer-scheduled",
            "pause",
            "start",
            "destroy force=true",
        ],
        "lifecycle order wrong; captured:\n{}",
        h.captured()
    );

    assert!(count_lines(&h, "timer") >= 2);
    // Without its thread the timer cannot fire again.
    let timer_threads = |h: &Harness| {
        let live = h.machine.thread_table().live_records();
        live.iter().filter(|r| !r.is_terminated() && r.name().starts_with("Timer-")).count()
    };
    assert!(h.wait_for(|h| timer_threads(h) == 0, WATCHDOG), "the timer outlived the xlet");
}

#[test]
fn a_throwing_destroy_is_reported() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let mut throwing_spec = spec();
    throwing_spec.xlet_class = "basics/ThrowingDestroyXlet".to_string();
    let ctx = h.load_app(&throwing_spec);
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "throwing init did not reach PAUSED");
    h.start_app(ctx);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG), "throwing start did not reach STARTED");

    let proxy = h
        .session
        .context(ctx)
        .and_then(|record| record.proxy)
        .expect("the app has a proxy");
    let wait = Value::Long(WATCHDOG.as_millis() as i64);
    let result = h.machine.call_method(proxy, "stop", "(ZJ)I", &[Value::Int(1), wait]);
    assert_eq!(result, Ok(Value::Int(0)), "captured:\n{}", h.captured());
    assert!(h.captured().contains("throwing-destroy"), "destroyXlet did not run");

    // The failed destroy must be reported, but everything else must still be torn down.
    let released = bdj_platform::lifecycle::release(&mut h.machine, &h.session, ctx);
    let release_error = released.expect_err("a failed destroyXlet was reported as a successful release");
    assert!(
        release_error.to_string().contains("destroy boom"),
        "release lost the destroy failure: {release_error}"
    );
    assert!(h.session.context(ctx).is_none(), "the context outlived release");
}

#[test]
fn stop_timeout_is_bounded_and_leaves_the_context_live() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let mut blocking_spec = spec();
    blocking_spec.xlet_class = "basics/BlockingDestroyXlet".to_string();
    let ctx = h.load_app(&blocking_spec);
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG));
    h.start_app(ctx);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG));
    let proxy = h
        .session
        .context(ctx)
        .and_then(|record| record.proxy)
        .expect("the app has a proxy");

    let status = h
        .machine
        .call_method(proxy, "stop", "(ZJ)I", &[Value::Int(1), Value::Long(25)])
        .expect("synchronous stop");
    assert_eq!(status, Value::Int(-1), "timeout was not reported: {status:?}");
    assert!(
        h.session.context(ctx).is_some(),
        "a timed-out destroy must not tear down its context"
    );

    // Releasing the context through the lifecycle would destroy the xlet again.
    let release = h.machine.invoke_static("basics/BlockingDestroyXlet", "release", "()V", &[]);
    assert_eq!(release, Ok(None));
    assert!(
        h.wait_for(|h| h.captured().contains("blocking-destroy-done"), WATCHDOG),
        "blocking destroy did not finish: {}",
        h.captured()
    );
    call_void(&mut h, proxy, "close", "()V");
    context::release(&mut h.machine, &h.session, ctx).expect("release");
    assert!(h.session.context(ctx).is_none());
    let group = CtxRecord::group_name_for(blocking_spec.oid, blocking_spec.aid);
    assert!(h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG));
}

#[test]
fn queue_fifo_and_failure_survival() {
    let (mut h, ctx) = started_world();

    for tag in ["a", "b", "c"] {
        let s = h.machine.new_string_obj(tag).unwrap();
        let action = h.make_callback(XLET, "makeAction", STR_DESC, &[Value::Ref(s)]);
        assert!(
            h.enqueue(ctx, Queue::General, action),
            "callback {tag} was refused"
        );
    }
    assert!(
        h.wait_for(
            |h| {
                let c = h.captured();
                c.contains("action:a\n")
                    && c.contains("action:b\n")
                    && c.contains("action:c\n")
            },
            WATCHDOG
        ),
        "the queue did not drain in FIFO order; captured:\n{}",
        h.captured()
    );
    let c = h.captured();
    let pa = c.find("action:a\n").unwrap();
    let pb = c.find("action:b\n").unwrap();
    let pc = c.find("action:c\n").unwrap();
    assert!(pa < pb && pb < pc, "FIFO order broken: {c}");

    let s = h.machine.new_string_obj("boom").unwrap();
    let bad = h.make_callback(XLET, "makeThrowingAction", STR_DESC, &[Value::Ref(s)]);
    assert!(h.enqueue(ctx, Queue::General, bad));
    assert!(
        h.wait_for(|h| h.captured().contains("callback failed: "), WATCHDOG),
        "the throwing action's failure never surfaced; captured:\n{}",
        h.captured()
    );

    let s = h.machine.new_string_obj("d").unwrap();
    let after = h.make_callback(XLET, "makeAction", STR_DESC, &[Value::Ref(s)]);
    assert!(h.enqueue(ctx, Queue::General, after));
    assert!(
        h.wait_for(|h| h.captured().contains("action:d\n"), WATCHDOG),
        "the consumer died on the throwing action; captured:\n{}",
        h.captured()
    );

    h.release_app(ctx);
}

#[test]
fn released_gate() {
    let (mut h, ctx) = started_world();

    h.drain_log();

    h.release_app(ctx);

    let s = h.machine.new_string_obj("late").unwrap();
    let late = h.make_callback(XLET, "makeAction", STR_DESC, &[Value::Ref(s)]);
    assert!(!h.enqueue(ctx, Queue::General, late), "a released application took a callback");
    let s2 = h.machine.new_string_obj("late2").unwrap();
    let late2 = h.make_callback(XLET, "makeAction", STR_DESC, &[Value::Ref(s2)]);
    assert!(
        !h.enqueue(ctx, Queue::UserEvents, late2),
        "a released application took a user event"
    );

    let log = h.drain_log();
    let ignored = log
        .iter()
        .filter(|l| l.msg == "callback dropped: the application has ended")
        .count();
    assert_eq!(
        ignored, 2,
        "the released gate did not log both refusals; log: {log:?}"
    );
}

#[test]
fn destroy_drains() {
    let (mut h, ctx) = started_world();
    let group = CtxRecord::group_name_for(0x1234, 0x5678);

    // Queued callbacks must run before the destroy finishes.
    for tag in ["0", "1", "2", "3", "4"] {
        let s = h.machine.new_string_obj(tag).unwrap();
        let action = h.make_callback(XLET, "makeAction", STR_DESC, &[Value::Ref(s)]);
        let _ = h.enqueue(ctx, Queue::General, action);
    }
    h.notify_destroyed(ctx);
    h.release_app(ctx);

    let c = h.captured();
    for tag in ["0", "1", "2", "3", "4"] {
        assert!(
            c.contains(&format!("action:{tag}\n")),
            "action {tag} never ran before the drain; captured:\n{c}"
        );
    }

    assert!(
        h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG),
        "threads outlived the release in {group}"
    );
    assert!(h.session.context(ctx).is_none(), "the record outlived release");
}

#[test]
fn repeated_cycles_no_leak() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let group = CtxRecord::group_name_for(0x1234, 0x5678);

    for cycle in 0..3 {
        let ctx = h.load_app(&spec());
        h.init_app(ctx);
        assert!(h.wait_state(ctx, PAUSED, WATCHDOG));
        h.start_app_with_args(ctx, &["alpha", "beta"]);
        assert!(h.wait_state(ctx, STARTED, WATCHDOG));
        h.pause_app(ctx);
        assert!(h.wait_state(ctx, PAUSED, WATCHDOG));
        h.resume_app(ctx);
        assert!(h.wait_state(ctx, STARTED, WATCHDOG));
        h.notify_destroyed(ctx);
        h.release_app(ctx);
        assert!(
            h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG),
            "cycle {cycle}: threads outlived the release"
        );
        assert!(
            h.session.context(ctx).is_none(),
            "cycle {cycle}: the record outlived release"
        );
        h.clear_captured();
    }

    // Far above what one cycle needs, so that it does not depend on when the GC runs.
    let bytes = h.machine.memory().heap_lock().lock().bytes_in_use();
    assert!(
        bytes < 4 * 1024 * 1024,
        "the heap grew across cycles: {bytes} bytes in use"
    );
}

#[test]
fn fuzzed_handles() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);

    for bad in [
        i64::MIN,
        -1,
        0,
        i64::MAX,
        handle.wrapping_add(100),
        handle.wrapping_add(1000),
        0xdead_beef_cafe,
    ] {
        let r = h.process_event(bad, BdjEvent::Start, 0, &[]);
        assert!(
            matches!(r, Err(BdjError::InvalidHandle(_))),
            "handle {bad}: expected InvalidHandle, got {r:?}"
        );
    }

    let r = h.process_event(handle, BdjEvent::Mouse, 0, &[]);
    assert!(r.is_ok(), "a valid event refused: {r:?}");
    let r = h.process_event(handle, BdjEvent::None, 0, &[]);
    assert!(matches!(r, Ok(false)), "NONE should be a no-op: {r:?}");
    let r = h.process_event(handle, BdjEvent::Start, 0, &[]);
    assert!(matches!(r, Ok(false)), "START with no pending: {r:?}");

    h.shutdown().unwrap();
    let r = h.process_event(handle, BdjEvent::Start, 0, &[]);
    assert!(
        matches!(r, Err(BdjError::PlatformClosed)),
        "a closed platform accepted an event: {r:?}"
    );
}

#[test]
fn mock_contract_records_calls() {
    let mut nav = MockNavigator::new();
    let _ = nav.tell_time();
    let _ = nav.get_uo_mask();
    let _ = nav.read_reg(bdj_platform::navigator::Reg::Psr, 102);
    let _ = nav.title_infos();
    let names = nav.call_names();
    assert_eq!(
        names,
        vec!["TellTime", "GetUoMask", "ReadReg", "TitleInfos"],
        "the mock's recorded trace is wrong: {names:?}"
    );
    nav.time_ms = 4242;
    assert_eq!(nav.tell_time(), 4242);
}