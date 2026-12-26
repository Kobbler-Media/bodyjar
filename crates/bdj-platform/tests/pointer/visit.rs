//! A machine that runs one fixture xlet, with a pointer.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_platform::harness::Harness;
use bdj_platform::lease::{self, lease};
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::mock::MockNavigator;
use bdj_platform::pointer::{Host, Kind, Pointer, Status};
use bdj_platform::session::Session;
use bdj_vm::thread::ThreadId;
use bdj_vm::{Machine, Value};

/// Only something that hangs takes this long, whatever else the machine is doing.
const WAIT: Duration = Duration::from_secs(120);

struct World {
    harness: Harness,
    thread: ThreadId,
}

impl lease::World for World {
    fn machine(&mut self) -> (&mut Machine, ThreadId) {
        (&mut self.harness.machine, self.thread)
    }
}

struct Shared(Mutex<World>);

impl Host for Shared {
    fn with(&self, run: &mut dyn FnMut(&mut Machine, &Session)) -> bool {
        let mut world = lease(&self.0);
        let session = world.harness.session.clone();
        run(&mut world.harness.machine, &session);
        true
    }
}

pub struct Visit {
    world: Arc<Shared>,
    pointer: Pointer,
}

impl Visit {
    pub fn xlet(class: &str, mode: &str) -> Visit {
        let mut harness = Harness::new(classes());
        harness.open(Arc::new(Mutex::new(MockNavigator::new())));
        let mode = harness.machine.new_string_obj(mode).expect("mode");
        harness
            .machine
            .invoke_static("pointer/Mode", "set", "(Ljava/lang/String;)V", &[Value::Ref(mode)])
            .expect("mode");
        let ctx = harness.load_app(&AppSpec {
            oid: 1,
            aid: 2,
            xlet_class: class.to_string(),
            home: "/bd/home".to_string(),
            args: Vec::new(),
            scope: None,
        });
        harness.init_app(ctx);
        harness.start_app(ctx);
        let thread = harness.machine.attach_current_thread("main");
        harness.machine.detach_current_thread();
        let world = Arc::new(Shared(Mutex::new(World { harness, thread })));
        let pointer = Pointer::new(world.clone()).expect("a thread");
        let visit = Visit { world, pointer };
        visit.expect("ready");
        visit
    }

    /// Sends an event and waits for what becomes of it.
    pub fn finish(&self, kind: Kind, x: i32, y: i32) -> Status {
        let ticket = self.pointer.event(kind, x, y);
        let begun = Instant::now();
        loop {
            match self.pointer.status(ticket) {
                Status::Pending => assert!(begun.elapsed() < WAIT, "still pending"),
                status => return status,
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn targets(&self) -> usize {
        self.pointer.targets().len()
    }

    pub fn printed(&self) -> String {
        lease(&self.world.0).harness.captured()
    }

    pub fn clear(&self) {
        lease(&self.world.0).harness.clear_captured();
    }

    pub fn expect(&self, line: &str) {
        let begun = Instant::now();
        while !self.printed().lines().any(|l| l == line) {
            assert!(begun.elapsed() < WAIT, "no {line:?} in:\n{}", self.printed());
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        self.pointer.stop();
        let closed = lease(&self.world.0).harness.shutdown();
        if !std::thread::panicking() {
            closed.expect("the platform closes");
        }
    }
}

fn classes() -> Vec<(&'static str, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pointer/classes/pointer");
    let files = std::fs::read_dir(dir).expect("compiled fixtures");
    files
        .map(|entry| {
            let path = entry.expect("fixture").path();
            let stem = path.file_stem().and_then(|s| s.to_str()).expect("class name");
            let name: &'static str = Box::leak(format!("pointer/{stem}").into_boxed_str());
            (name, std::fs::read(&path).expect("class bytes"))
        })
        .collect()
}

/// Repeatable random numbers.
pub struct Rng(pub u32);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as usize % n
    }
}
