//! Closing: promptly at any moment, and with nothing left behind.

mod common;

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use bdj_disc::{DiscSource, LocalDiscSource};
use bodyjar::{Player, PlayerOptions, Read};
use common::{disc_image, Host};

const PROMPT: Duration = Duration::from_millis(500);
/// Apps that ignore being stopped are left behind after this.
const AT_WORST: Duration = Duration::from_secs(2);

#[test]
#[ignore = "needs the built test discs"]
fn a_hundred_sessions_close_promptly_and_leave_nothing() {
    let discs = ["bdj-titles", "hdmv-popup", "bdj-threads", "bdj-media"].map(disc_image);
    let mut times = Vec::new();
    let mut session = |n: usize| {
        let mut host = Host::open(&discs[n % discs.len()], Duration::ZERO);
        host.player.play().unwrap();
        // From before Java starts until its title is up.
        host.run(Duration::from_millis((n as u64 * 37) % 700));
        times.push(close(&host.player));
    };
    (0..20).for_each(&mut session);
    let before = Usage::now();
    (0..100).for_each(&mut session);
    let after = Usage::now();
    times.sort();
    let (median, longest) = (times[times.len() / 2], times[times.len() - 1]);
    println!("{before:?}, then {after:?}; closed in {median:?}, at most {longest:?}");
    assert!(median < PROMPT && longest < AT_WORST, "closing took {times:?}");
    assert!(after.threads <= before.threads, "threads: {before:?} {after:?}");
    assert!(after.files <= before.files, "files: {before:?} {after:?}");
}

#[test]
#[ignore = "needs the built test discs"]
fn a_film_an_app_still_plays_is_stopped_without_complaint() {
    let mut host = Host::open(&disc_image("bdj-media"), Duration::ZERO);
    host.player.play().unwrap();
    host.run(Duration::from_secs(1));
    close(&host.player);
    let printed = host.printed();
    assert!(!printed.iter().any(|line| line.contains("failed")), "{printed:#?}");
}

#[test]
#[ignore = "needs the built test discs"]
fn closing_ends_a_read_the_disc_does_not_answer() {
    for disc in ["hdmv-popup", "bdj-media"] {
        let source = Arc::new(Stalling::new(LocalDiscSource::open(&disc_image(disc)).unwrap()));
        let player = Arc::new(Player::open(source.clone(), PlayerOptions::default()).unwrap());
        player.play().unwrap();
        let mut buf = vec![0; 6144];
        while !matches!(player.read(&mut buf).unwrap(), Read::Data(_)) {}
        source.stall(true);
        let reader = {
            let player = player.clone();
            std::thread::spawn(move || while player.read(&mut buf).is_ok() {})
        };
        source.wait_until_stuck();
        assert!(close(&player) < PROMPT, "{disc}: closing waited for the read");
        let end = Instant::now() + PROMPT;
        while !reader.is_finished() {
            assert!(Instant::now() < end, "{disc}: the read goes on");
            std::thread::sleep(Duration::from_millis(1));
        }
        source.stall(false);
    }
}

fn close(player: &Player) -> Duration {
    let start = Instant::now();
    player.close();
    start.elapsed()
}

/// A disc on a connection that can hang.
struct Stalling {
    disc: LocalDiscSource,
    /// Whether reads hang, and how many do.
    state: Mutex<(bool, usize)>,
    changed: Condvar,
}

impl Stalling {
    fn new(disc: LocalDiscSource) -> Self {
        Self { disc, state: Mutex::default(), changed: Condvar::new() }
    }

    fn stall(&self, on: bool) {
        self.state.lock().unwrap().0 = on;
        self.changed.notify_all();
    }

    fn wait_until_stuck(&self) {
        drop(self.changed.wait_while(self.state.lock().unwrap(), |s| s.1 == 0).unwrap());
    }
}

impl DiscSource for Stalling {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        let mut state = self.state.lock().unwrap();
        state.1 += 1;
        self.changed.notify_all();
        state = self.changed.wait_while(state, |s| s.0).unwrap();
        state.1 -= 1;
        drop(state);
        self.disc.read_at(offset, buf)
    }

    fn len(&self) -> u64 {
        self.disc.len()
    }
}

/// What this process holds, as Linux tells it.
#[derive(Debug)]
struct Usage {
    threads: usize,
    files: usize,
}

impl Usage {
    fn now() -> Self {
        // Threads that were told to end may need a moment.
        std::thread::sleep(PROMPT);
        let entries = |dir| std::fs::read_dir(dir).unwrap().count();
        Self { threads: entries("/proc/self/task"), files: entries("/proc/self/fd") }
    }
}
