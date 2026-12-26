//! A Java thread that sleeps leaves the processor alone, and still hears an interrupt.
mod common;

use std::time::{Duration, Instant};

use bdj_vm::{Machine, MapClassLoader, Value};

fn machine() -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, core) in bdj_corelib::classes() {
        loader.insert(name, core);
    }
    let mut machine = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut machine);
    machine.attach_current_thread("main");
    machine
}

fn sleep(m: &mut Machine, ms: i64) -> Result<Option<Value>, String> {
    m.invoke_static("java/lang/Thread", "sleep", "(J)V", &[Value::Long(ms)]).map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
fn wakeups() -> u64 {
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap();
    let line = status.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")).unwrap();
    line.trim().parse().unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn a_sleep_wakes_the_processor_once() {
    let mut m = machine();
    sleep(&mut m, 1).unwrap();
    let before = wakeups();
    sleep(&mut m, 300).unwrap();
    let woken = wakeups() - before;
    assert!(woken < 20, "woken {woken} times in 300 ms");
}

#[test]
fn an_interrupt_ends_a_sleep_of_any_length() {
    for ms in [60_000, i64::MAX] {
        let mut m = machine();
        let table = m.thread_table();
        let me = table.current().unwrap();
        let sleeper = m.fork_parts();
        let other = std::thread::spawn(move || {
            let m = Machine::from_parts(sleeper);
            std::thread::sleep(Duration::from_millis(50));
            m.interrupt(&me);
        });
        let start = Instant::now();
        let error = sleep(&mut m, ms).unwrap_err();
        assert!(error.contains("InterruptedException"), "{error}");
        assert!(start.elapsed() < Duration::from_secs(30));
        assert!(!table.current().unwrap().is_interrupted());
        other.join().unwrap();
    }
}

#[test]
fn an_interrupt_before_the_sleep_counts() {
    for ms in [0, 60_000] {
        let mut m = machine();
        let me = m.thread_table().current().unwrap();
        m.interrupt(&me);
        assert!(sleep(&mut m, ms).unwrap_err().contains("InterruptedException"));
        sleep(&mut m, 0).unwrap();
    }
}

fn waiting_machine() -> Machine {
    let mut m = machine();
    m.add_host_classes([("exec/Waiting", common::read_fixture("Waiting.class"))]);
    m
}

fn call(m: &mut Machine, method: &str, args: &[i32]) -> i32 {
    let args: Vec<Value> = args.iter().copied().map(Value::Int).collect();
    let descriptor = format!("({})I", "I".repeat(args.len()));
    match m.invoke_static("exec/Waiting", method, &descriptor, &args) {
        Ok(Some(Value::Int(i))) => i,
        other => panic!("{method}: {other:?}"),
    }
}

/// Run `method` in a Java thread; the result comes with how often the thread woke up.
#[cfg(target_os = "linux")]
fn run(m: &Machine, method: &'static str, args: Vec<i32>) -> std::thread::JoinHandle<(i32, u64)> {
    let parts = m.fork_parts();
    std::thread::spawn(move || {
        let mut m = Machine::from_parts(parts);
        m.attach_current_thread(method);
        let before = wakeups();
        let result = call(&mut m, method, &args);
        let woken = wakeups() - before;
        m.detach_current_thread();
        (result, woken)
    })
}

#[cfg(target_os = "linux")]
#[test]
fn a_notify_wakes_only_those_it_is_for() {
    const ROUNDS: i32 = 2000;
    let mut m = waiting_machine();
    let idle = run(&m, "idle", vec![]);
    while call(&mut m, "isIdle", &[]) == 0 {
        std::thread::sleep(Duration::from_millis(1));
    }
    let players = [0, 1].map(|me| run(&m, "play", vec![me, 2, ROUNDS]));
    assert_eq!(common::blocked(&mut m, || players.map(|p| p.join().unwrap().0)), [ROUNDS; 2]);
    assert_eq!(call(&mut m, "release", &[]), 1);
    let (_, woken) = idle.join().unwrap();
    assert!(woken < 50, "the idle thread woke {woken} times");
}

/// Everyone is woken every turn, so any wake-up that got lost would stop the game.
#[test]
fn no_wakeup_is_lost_among_many_waiters() {
    const PLAYERS: i32 = 5;
    let mut m = waiting_machine();
    let (tx, rx) = std::sync::mpsc::channel();
    for me in 0..PLAYERS {
        let (parts, gate, tx) = (m.fork_parts(), m.stw_gate(), tx.clone());
        std::thread::spawn(move || {
            gate.join_session();
            let played = call(&mut Machine::from_parts(parts), "play", &[me, PLAYERS, 500]);
            gate.leave_session();
            tx.send(played).unwrap();
        });
    }
    common::blocked(&mut m, || {
        for _ in 0..PLAYERS {
            assert_eq!(rx.recv_timeout(Duration::from_secs(60)), Ok(500));
        }
    });
}

#[test]
fn an_interrupt_ends_a_wait() {
    let mut m = waiting_machine();
    let me = m.thread_table().current().unwrap();
    let parts = m.fork_parts();
    let other = std::thread::spawn(move || {
        let mut m = Machine::from_parts(parts);
        while call(&mut m, "isIdle", &[]) == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        m.interrupt(&me);
    });
    let error = m.invoke_static("exec/Waiting", "idle", "()I", &[]).unwrap_err().to_string();
    assert!(error.contains("InterruptedException"), "{error}");
    other.join().unwrap();
}
