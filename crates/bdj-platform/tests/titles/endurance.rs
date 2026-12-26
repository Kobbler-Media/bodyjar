//! What a long evening costs: switching titles and idling in a menu must not add up.

#[allow(dead_code)]
mod disc;
mod world;

use std::sync::Arc;

use bdj_graphics::buffers;
use bdj_platform::gui::GuiState;
use bdj_vm::Value;

use disc::{habit, Entry, FakeDisc, TITLE_BOUND};
use world::{World, STARTED};

/// Everything a leak would show in.
#[derive(Clone, Copy, Debug)]
struct Held {
    java_threads: usize,
    roots: usize,
    handles: usize,
    classes: usize,
    images: usize,
    graphics: usize,
    java_objects: u64,
}

impl Held {
    /// Only that finalizers have caught up; a running menu needs two pictures.
    const COLLECTED: Held = Held {
        java_threads: 1_000_000,
        roots: 1_000_000,
        handles: 1_000_000,
        classes: 1_000_000,
        images: 2,
        graphics: 4,
        java_objects: 1 << 32,
    };

    fn now(w: &World) -> Held {
        let machine = &w.harness.machine;
        let (images, graphics) = GuiState::lock(&w.harness.session).live_objects();
        let (java_threads, roots, handles) = w.footprint();
        Held {
            java_threads,
            roots,
            handles,
            classes: machine.class_count(),
            images,
            graphics,
            java_objects: machine.memory().snapshot().live_objects,
        }
    }

    /// Back at the baseline, but for platform classes first used later and what a frame being
    /// drawn holds: a leak of one a frame or title exceeds that many times over.
    fn is_within(&self, base: &Held) -> bool {
        self.java_threads <= base.java_threads
            && self.roots <= base.roots
            && self.handles <= base.handles + 5
            && self.classes <= base.classes + 5
            && self.images <= base.images
            && self.graphics <= base.graphics + 4
            && self.java_objects <= base.java_objects + 8
    }
}

/// The process's own numbers, where the system tells them.
fn process() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let wanted = |l: &&str| ["Threads:", "VmRSS:", "VmHWM:"].iter().any(|name| l.starts_with(name));
    status.lines().filter(wanted).collect::<Vec<_>>().join(" ")
}

fn hoarders() -> World {
    let app = |name, id| Entry::Apps(vec![habit(name, id, TITLE_BOUND, "hoards")]);
    let w = World::new(FakeDisc::new(1, 1, vec![app("a", 1), app("b", 2)]));
    let disc = Arc::clone(w.harness.platform_vfs().disc());
    for (name, colour) in [("a", 0x40), ("b", 0x80)] {
        let picture = bdj_graphics::png::encode_rgba(1920, 1080, &vec![colour; 1920 * 1080 * 4]);
        disc.write_file(&format!("/bd/{name}.png"), &picture).expect("the picture");
    }
    w
}

/// Collect until what is held is back within the baseline.
fn settle(w: &mut World, base: &Held) -> Held {
    let context = w.harness.session.load_order()[0];
    let scope = w.harness.session.context(context).expect("the app's context").scope;
    w.run_until(&format!("back within {base:?}"), |w| {
        let args = [Value::Int(16 << 10)];
        w.harness.machine.invoke_static_in(scope, "fx/HabitXlet", "churn", "(I)I", &args).unwrap();
        Held::now(w).is_within(base)
    });
    Held::now(w)
}

fn jump(rounds: i32) {
    const WARM_UP: i32 = 4;
    let mut w = hoarders();
    let mut base: Option<Held> = None;
    let mut allocated = 0;
    for round in 0..=rounds {
        let title = 1 + round % 2;
        w.harness.session.request_title(title, true);
        w.run_until_settled(title, &[(title as u32, STARTED)]);
        let before = w.harness.plane.stats().presented;
        w.run_until("the menu draws", |w| w.harness.plane.stats().presented > before + 2);
        if round > 0 && round % 50 == 0 {
            println!("after {round} jumps {:?} {}", Held::now(&w), process());
        }
        if round == WARM_UP {
            base = Some(settle(&mut w, &Held::COLLECTED));
            allocated = buffers::allocated();
            println!("after {round} jumps {:?} {}", base.unwrap(), process());
        }
    }
    let base = base.expect("enough rounds");
    let end = settle(&mut w, &base);
    println!("after {rounds} jumps {end:?} {}", process());
    let allocated = buffers::allocated() - allocated;
    println!("{allocated} large buffers allocated");
    assert!(allocated < rounds as u64 / 2, "{allocated} large buffers for {rounds} jumps");
    let lines = w.lines();
    let failure = lines.iter().find(|l| l.contains("Exception"));
    assert_eq!(failure, None, "a thread met the end of its title");
    w.close();
}

fn idle(frames: u64) {
    let mut w = hoarders();
    w.harness.session.request_title(1, true);
    w.run_until_settled(1, &[(1, STARTED)]);
    let start = w.harness.plane.stats().presented;
    w.run_until("it warms up", |w| w.harness.plane.stats().presented > start + 10);
    let base = settle(&mut w, &Held::COLLECTED);
    println!("at first {base:?} {}", process());
    for part in 1..=10 {
        let goal = start + frames / 10 * part;
        w.run_until("it idles", |w| w.harness.plane.stats().presented > goal);
        println!("frame {goal} {}", process());
    }
    let end = settle(&mut w, &base);
    println!("after {frames} frames {end:?} {}", process());
    w.close();
}

#[test]
fn title_jumps_leave_nothing_behind() {
    jump(24);
}

#[test]
fn an_idle_menu_holds_no_more_than_at_first() {
    idle(100);
}

#[test]
#[ignore = "takes minutes; prints the numbers"]
fn a_thousand_title_jumps() {
    jump(1000);
}

#[test]
#[ignore = "takes minutes; prints the numbers"]
fn ten_thousand_idle_frames() {
    idle(10_000);
}
