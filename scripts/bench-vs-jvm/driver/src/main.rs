//! The bodyjar side of `scripts/bench-vs-jvm`.
//!
//! - `startup` times each step from an empty process to a started xlet.
//! - `workload <frames>` runs `bench/BenchWork`, whose checksum must match the JVM's.
//! - `suite <index> <n>` runs one loop of `bench/Suite`.

mod counters;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_platform::harness::wait_until;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::MockNavigator;
use bdj_vm::Value;

/// Xlet states as `proxy_state` reports them.
const STARTED: i32 = 0;
const PAUSED: i32 = 3;

const WATCHDOG: Duration = Duration::from_secs(60);

const MENU_CLASSES: &[(&str, &[u8])] = &[
    ("basics/MenuXlet", include_bytes!("../../../../crates/bdj-platform/tests/basics/classes/basics/MenuXlet.class")),
    ("basics/MenuXlet$Rep", include_bytes!("../../../../crates/bdj-platform/tests/basics/classes/basics/MenuXlet$Rep.class")),
    ("basics/MenuXlet$Act", include_bytes!("../../../../crates/bdj-platform/tests/basics/classes/basics/MenuXlet$Act.class")),
    ("basics/MenuXlet$KeyRep", include_bytes!("../../../../crates/bdj-platform/tests/basics/classes/basics/MenuXlet$KeyRep.class")),
];

/// `run.sh` compiles it before this crate builds.
const BENCH_CLASS: &[u8] = include_bytes!("../../classes/bench/BenchWork.class");

fn phase(t0: Instant, label: &str) {
    println!("PHASE {label} {:.3} ms", t0.elapsed().as_secs_f64() * 1.0e3);
}

fn startup() {
    let t0 = Instant::now();
    let mut h = bdj_platform::harness::Harness::new(
        MENU_CLASSES
            .iter()
            .map(|&(name, bytes)| (name, bytes.to_vec()))
            .collect(),
    );
    phase(t0, "world_build");

    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let spec = AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: "basics/MenuXlet".to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    };

    let t1 = Instant::now();
    let ctx = h.load_app(&spec);
    phase(t1, "load_app");

    let t2 = Instant::now();
    h.init_app(ctx);
    assert!(
        wait_until(|| h.proxy_state(ctx) == PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app(ctx);
    assert!(
        wait_until(|| h.proxy_state(ctx) == STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    phase(t2, "init+start");

    let t3 = Instant::now();
    assert!(
        wait_until(|| h.captured().contains("ready"), WATCHDOG),
        "the fixture never printed `ready`; captured:\n{}",
        h.captured()
    );
    phase(t3, "ready_line");

    println!("READY {:.3} ms", t0.elapsed().as_secs_f64() * 1.0e3);
    for line in h.captured().lines() {
        println!("XLET {line}");
    }
}

/// A sampling profiler for machines without `perf`. `BODYJAR_PPROF=<path>` turns it on and names
/// the file for the samples, one line of hex addresses each. Build with
/// `RUSTFLAGS="-Cforce-frame-pointers=yes"` and resolve them with `eu-addr2line`.
mod pprof {
    use std::sync::atomic::{AtomicUsize, Ordering};

    const MAX_SAMPLES: usize = 300_000;
    pub const DEPTH: usize = 24;

    static mut SAMPLES: [[usize; DEPTH]; MAX_SAMPLES] = [[0usize; DEPTH]; MAX_SAMPLES];
    static COUNT: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn handler(
        _sig: libc::c_int,
        _info: *mut libc::siginfo_t,
        _ctx: *mut libc::c_void,
    ) {
        let i = COUNT.fetch_add(1, Ordering::Relaxed);
        if i < MAX_SAMPLES {
            libc::backtrace(
                std::ptr::addr_of_mut!(SAMPLES[i]) as *mut *mut libc::c_void,
                DEPTH as libc::c_int,
            );
        }
    }

    pub fn install() {
        unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = handler as *const () as usize;
            sa.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(libc::SIGPROF, &sa, std::ptr::null_mut());
            let mut it: libc::itimerval = std::mem::zeroed();
            it.it_interval.tv_sec = 0;
            it.it_interval.tv_usec = 1_000; // about 1 kHz of CPU time
            it.it_value = it.it_interval;
            libc::setitimer(libc::ITIMER_PROF, &it, std::ptr::null_mut());
        }
    }

    pub fn dump(path: &str) {
        unsafe {
            // The handler may still fire once after this.
            let zero: libc::itimerval = std::mem::zeroed();
            libc::setitimer(libc::ITIMER_PROF, &zero, std::ptr::null_mut());
            let n = COUNT.load(Ordering::Relaxed).min(MAX_SAMPLES);
            let mut out = String::with_capacity(n * DEPTH * 15);
            #[allow(clippy::needless_range_loop)]
            for i in 0..n {
                let row: Vec<String> = SAMPLES[i]
                    .iter()
                    .take_while(|&&a| a != 0)
                    .map(|a| format!("{a:x}"))
                    .collect();
                out.push_str(&row.join(" "));
                out.push('\n');
            }
            std::fs::write(path, out).expect("pprof dump write");
            // Needed to subtract the load address from the samples.
            if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
                std::fs::write(format!("{path}.maps"), maps).ok();
            }
            eprintln!("PPROF {n} samples -> {path}");
        }
    }
}

fn workload(frames: i32) {
    let t0 = Instant::now();
    let mut h = bdj_platform::harness::Harness::new(vec![("bench/BenchWork", BENCH_CLASS.to_vec())]);
    phase(t0, "world_build");

    if std::env::var("BODYJAR_PPROF").is_ok() {
        pprof::install();
    }
    let t1 = Instant::now();
    let result = h
        .machine
        .invoke_static("bench/BenchWork", "run", "(I)J", &[Value::Int(frames)])
        .map_err(|e| format!("{e:?}"));
    let loop_ms = t1.elapsed().as_secs_f64() * 1.0e3;
    if let Ok(path) = std::env::var("BODYJAR_PPROF") {
        pprof::dump(&path);
    }
    println!("PHASE run {loop_ms:.3} ms");
    match result {
        Ok(Some(Value::Long(sum))) => println!("CHECKSUM {sum}"),
        other => panic!("BenchWork.run returned {other:?}"),
    }
    println!("NS {}", (loop_ms * 1.0e6) as u64);
    println!("READY");
}

/// `suite.py` lists the indexes.
fn suite(which: i32, n: i32) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../classes/bench");
    let classes = ["Suite", "Scorer", "Shape", "Square", "Circle", "Tri"].map(|c| {
        let bytes = std::fs::read(format!("{dir}/{c}.class")).expect("run.sh compiles the fixtures");
        let name: &'static str = Box::leak(format!("bench/{c}").into_boxed_str());
        (name, bytes)
    });
    let mut h = bdj_platform::harness::Harness::new(classes.to_vec());
    if std::env::var("BODYJAR_PPROF").is_ok() {
        pprof::install();
    }
    let insns = counters::Counter::start(counters::INSTRUCTIONS);
    let cycles = counters::Counter::start(counters::CYCLES);
    let t = Instant::now();
    let result = h.machine.invoke_static(
        "bench/Suite",
        "run",
        "(II)J",
        &[Value::Int(which), Value::Int(n)],
    );
    let ns = t.elapsed().as_nanos();
    let (insns, cycles) = (insns.read(), cycles.read());
    if let Ok(path) = std::env::var("BODYJAR_PPROF") {
        pprof::dump(&path);
    }
    match result {
        Ok(Some(Value::Long(sum))) => {
            println!("CHECKSUM {sum}\nNS {ns}\nINSNS {insns}\nCYCLES {cycles}");
        }
        other => panic!("Suite.run returned {other:?}"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("startup") => startup(),
        Some("workload") => {
            let frames: i32 = args
                .next()
                .expect("usage: bench-vs-jvm-driver workload <frames>")
                .parse()
                .expect("frames must parse as i32");
            workload(frames);
        }
        Some("suite") => {
            let mut int = || args.next().and_then(|a| a.parse().ok()).expect("suite <index> <n>");
            suite(int(), int());
        }
        _ => {
            eprintln!("usage: bench-vs-jvm-driver startup | workload <frames> | suite <index> <n>");
            std::process::exit(2);
        }
    }
}

