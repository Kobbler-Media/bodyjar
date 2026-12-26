//! A player running an in-memory disc.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_platform::harness::Harness;
use bdj_platform::titles::TitleManager;
use bdj_platform::{BdjEvent, MockNavigator};
use bdj_vm::thread::ThreadRecord;

use crate::disc::{app, Entry, FakeDisc, TITLE_BOUND};

/// Only turns a hang into a failure.
pub const WATCHDOG: Duration = Duration::from_secs(60);
pub const STARTED: i32 = 0;
pub const PAUSED: i32 = 3;
pub const INVALID: i32 = 8;

pub struct World {
    pub harness: Harness,
    pub nav: Arc<Mutex<MockNavigator>>,
    pub np: i64,
    pub manager: TitleManager,
}

impl World {
    pub fn new(disc: FakeDisc) -> World {
        let harness = Harness::new(Vec::new());
        let nav = Arc::new(Mutex::new(MockNavigator::with_synthetic_app(0, 0, "none")));
        let np = harness.open(nav.clone());
        let manager = TitleManager::attach(&harness.session, Arc::new(disc));
        World { harness, nav, np, manager }
    }

    /// A world whose START event has been sent.
    pub fn started(disc: FakeDisc, title: i32) -> World {
        let mut world = World::new(disc);
        let np = world.np;
        let queued = world.harness.process_event(np, BdjEvent::Start, title, &[]);
        assert_eq!(queued, Ok(true));
        world
    }

    pub fn poll(&mut self) {
        self.manager.poll(&mut self.harness.machine, &self.harness.session);
    }

    pub fn run_until(&mut self, what: &str, mut done: impl FnMut(&mut World) -> bool) {
        let deadline = Instant::now() + WATCHDOG;
        loop {
            self.poll();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "never: {what}\noutput: {:?}\nstatus: {:?}\nlog: {:#?}",
                self.lines(),
                self.manager.status(&mut self.harness.machine, &self.harness.session),
                self.harness.drain_log().iter().map(|l| l.to_string()).collect::<Vec<_>>(),
            );
            self.harness.machine.publish_thread_roots();
            let gate = self.harness.machine.stw_gate();
            let _blocked = gate.begin_block();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn run_until_printed(&mut self, line: &str) {
        self.run_until(line, |w| w.lines().iter().any(|l| l == line));
    }

    /// Run until `title` is settled with exactly its apps in `state`.
    pub fn run_until_settled(&mut self, title: i32, apps: &[(u32, i32)]) {
        self.run_until(&format!("title {title} settled as {apps:?}"), |w| {
            let status = w.manager.status(&mut w.harness.machine, &w.harness.session);
            let states: Vec<_> = status.apps.iter().map(|a| (a.aid, a.state)).collect();
            !status.switching && status.title == Some(title) && states == apps
        });
    }

    pub fn lines(&self) -> Vec<String> {
        self.harness.captured().lines().map(str::to_string).collect()
    }

    pub fn count(&self, line: &str) -> usize {
        self.lines().iter().filter(|l| *l == line).count()
    }

    pub fn position(&self, line: &str) -> usize {
        let lines = self.lines();
        lines
            .iter()
            .position(|l| l == line)
            .unwrap_or_else(|| panic!("no {line} in {lines:?}"))
    }

    /// Running threads, of one group or of all; the VM's finalizer stays once it is needed.
    pub fn threads(&self, group: Option<&str>) -> usize {
        let records = self.harness.machine.thread_table().live_records();
        let counts = |t: &&Arc<ThreadRecord>| {
            !t.is_terminated() && t.name() != "Finalizer" && group.is_none_or(|g| t.group() == g)
        };
        records.iter().filter(counts).count()
    }

    /// Threads and roots, as a leak shows in them.
    pub fn footprint(&self) -> (usize, usize, usize) {
        let globals = self.harness.machine.memory().handles().live_global_addrs().len();
        (self.threads(None), self.harness.session.root_count(), globals)
    }

    pub fn close(&mut self) {
        self.manager.shutdown(&mut self.harness.machine, &self.harness.session);
        self.harness.shutdown().expect("the platform closes");
    }
}

/// Two titles with one title-bound app each.
pub fn two_titles(a: &[&str], b: &[&str]) -> FakeDisc {
    FakeDisc::new(
        1,
        2,
        vec![
            Entry::Apps(vec![app("a", 1, TITLE_BOUND, a)]),
            Entry::Apps(vec![app("b", 2, TITLE_BOUND, b)]),
        ],
    )
}
