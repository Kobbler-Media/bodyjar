//! The menu scene through the real plane compositor: open, dirty and close events, what a
//! repaint costs, and the frame capture.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_graphics::{
    DirtyRect, PlaneObserver, PlaneUpdate, PlaneView, UpdateKind,
};
use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;

#[path = "../common/flatten.rs"]
mod flatten;
use flatten::flatten_over_black;
#[path = "../common/settle.rs"]
mod settle;
use settle::wait_drawn;
#[path = "../common/repaint.rs"]
mod repaint;
use repaint::check_repaint_cost;

const XLET: &str = "basics/MenuXlet";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const VK_DOWN: i32 = 40;

const W: u32 = 1920;
const H: u32 = 1080;

const DEFAULT_FG: i32 = 0xFFFF_FFFFu32 as i32;
const FOCUS_RING: i32 = 0xFFFF_FF00u32 as i32;
const PIC_PATTERN: i32 = (0xFF00_0000u32 as i32) | 7;

/// The component corners `(x0, y0, x1, y1)`, from the fixture's layout.
const PLAY_RECT: (u32, u32, u32, u32) = (100, 150, 400, 210);
const STOP_RECT: (u32, u32, u32, u32) = (100, 250, 400, 310);
/// What moving the focus between them changes.
const MOVE_UNION: DirtyRect = DirtyRect { x: 100, y: 150, width: 301, height: 161 };

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "basics/MenuXlet",
            include_bytes!("../basics/classes/basics/MenuXlet.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Rep",
            include_bytes!("../basics/classes/basics/MenuXlet$Rep.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Act",
            include_bytes!("../basics/classes/basics/MenuXlet$Act.class").to_vec(),
        ),
        (
            "basics/MenuXlet$KeyRep",
            include_bytes!("../basics/classes/basics/MenuXlet$KeyRep.class").to_vec(),
        ),
    ]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    }
}

fn start_menu_xlet(h: &mut Harness) {
    let nav = Arc::new(Mutex::new(bdj_platform::MockNavigator::new()));
    let _handle = h.open(nav);
    let ctx = h.load_app(&spec());
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, 3, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app(ctx);
    assert!(
        h.wait_state(ctx, 0, WATCHDOG),
        "start did not reach STARTED"
    );
    assert!(
        h.wait_for(
            |h| h.captured().lines().any(|l| l == "ready"),
            WATCHDOG
        ),
        "the xlet never reported ready"
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecEvent {
    kind: UpdateKind,
    w: u32,
    h: u32,
    dirty: Vec<DirtyRect>,
    version: u64,
}

impl From<&PlaneUpdate<'_>> for RecEvent {
    fn from(u: &PlaneUpdate<'_>) -> RecEvent {
        RecEvent {
            kind: u.kind,
            w: u.width,
            h: u.height,
            dirty: u.dirty.to_vec(),
            version: u.version,
        }
    }
}

#[derive(Default)]
struct SharedRecorder {
    events: Mutex<Vec<RecEvent>>,
}

impl PlaneObserver for SharedRecorder {
    fn plane_update(&self, update: &PlaneUpdate) {
        self.events.lock().unwrap().push(RecEvent::from(update));
    }
}

fn recorded(rec: &Arc<SharedRecorder>) -> Vec<RecEvent> {
    rec.events.lock().unwrap().clone()
}

/// Wait for `n` recorded events and the first that matches.
fn wait_recorded(
    h: &mut Harness,
    rec: &Arc<SharedRecorder>,
    n: usize,
    pred: impl Fn(&RecEvent) -> bool,
) -> RecEvent {
    let found = || recorded(rec).into_iter().find(&pred);
    assert!(
        h.wait_for(|_| recorded(rec).len() >= n && found().is_some(), WATCHDOG),
        "the read-out never reached {n} event(s) matching; events:\n{:?}",
        recorded(rec)
    );
    found().expect("just seen")
}

/// One open, then only dirty pushes with consecutive versions, then a close; each push copies
/// no more than its rectangles.
#[test]
fn protocol_sequence_pin() {
    let rec: Arc<SharedRecorder> = Arc::new(SharedRecorder::default());
    let mut h = Harness::new(fixture_classes());
    h.plane.set_observer(Some(rec.clone()));
    start_menu_xlet(&mut h);
    wait_drawn(&mut h);
    let before_key = recorded(&rec).len();
    let open = wait_recorded(&mut h, &rec, 1, |_| true);
    assert_eq!((open.kind, open.w, open.h, open.version), (UpdateKind::Open, W, H, 1));

    assert!(h.inject_key(VK_DOWN));
    let border = |h: &Harness, r: (u32, u32, u32, u32)| {
        let frame = h.plane.snapshot().expect("open");
        frame.as_slice()[(r.1 * W + r.0) as usize]
    };
    assert!(
        h.wait_for(|h| border(h, STOP_RECT) == FOCUS_RING && border(h, PLAY_RECT) == 0, WATCHDOG),
        "the focus border did not move"
    );
    wait_drawn(&mut h);
    let moves = &recorded(&rec)[1..];
    let mut copied = u64::from(W * H) * 4;
    for (i, e) in moves.iter().enumerate() {
        assert_eq!((e.kind, e.version), (UpdateKind::Dirty, i as u64 + 2));
        for r in &e.dirty {
            assert!(
                i + 1 < before_key
                    || (r.x >= 100 && r.x + r.width <= 400 && r.y >= 150 && r.y + r.height <= 310),
                "{r:?} is outside the two buttons"
            );
            copied += u64::from(r.width * r.height) * 4;
        }
    }
    let stats = h.plane.stats();
    assert_eq!((stats.opened, stats.presented, stats.closed), (1, moves.len() as u64, 0));
    assert_eq!(stats.bytes_copied, copied);

    let frame = h.plane.snapshot().expect("open");
    let at = |x: usize, y: usize| frame.as_slice()[y * W as usize + x];
    assert!((52..76).any(|y| (100..170).any(|x| at(x, y) == DEFAULT_FG)), "no ink in the title");
    assert_eq!(at(500, 150), PIC_PATTERN);

    h.shutdown().expect("shutdown");
    let close = wait_recorded(&mut h, &rec, moves.len() + 2, |e| e.kind == UpdateKind::Closed);
    assert_eq!(close.dirty, []);
    assert!(h.plane.presented_version().is_none());
}

/// A plane closed by one world opens afresh, with its version restarted, in the next.
#[test]
fn close_reopen_cycle_pin() {
    for world in 0..2 {
        let rec: Arc<SharedRecorder> = Arc::new(SharedRecorder::default());
        let mut h = Harness::new(fixture_classes());
        h.plane.set_observer(Some(rec.clone()));
        start_menu_xlet(&mut h);
        let open = wait_recorded(&mut h, &rec, 1, |e| e.kind == UpdateKind::Open);
        assert_eq!(
            open.version, 1,
            "world {world}: the reopen leaked the previous stamp"
        );
        wait_drawn(&mut h);
        h.shutdown().expect("shutdown");
        wait_recorded(&mut h, &rec, 2, |e| e.kind == UpdateKind::Closed);
        assert_eq!((h.plane.stats().opened, h.plane.stats().closed), (1, 1));
        assert!(h.plane.presented_version().is_none(), "world {world}: not empty");
    }
}

/// Presenting a focus-move rect must cost far less than copying the plane.
///
/// `cargo test --release -p bdj-platform --test drawing_compositor push_cost -- --ignored --nocapture`
#[test]
#[ignore]
fn push_cost_pin() {
    const ROUNDS: u32 = 200;
    let pixels = vec![0i32; (W * H) as usize];
    let handles = bdj_graphics::PlaneCompositor::build();
    let mut slot = handles.slot.lock().expect("slot");
    let mut present = |version| {
        slot.present(&PlaneView { pixels: &pixels, width: W, height: H, version }, &[MOVE_UNION])
    };
    present(0);

    let t = Instant::now();
    (1..=u64::from(ROUNDS)).for_each(&mut present);
    let dirty = t.elapsed() / ROUNDS;
    let t = Instant::now();
    for _ in 0..ROUNDS {
        std::hint::black_box(pixels.clone());
    }
    let clone = t.elapsed() / ROUNDS;
    println!("push cost: {dirty:?} per dirty present, {clone:?} per full-plane clone");
    assert!(dirty * 4 < clone, "dirty present {dirty:?} vs full clone {clone:?}");
}

#[test]
fn repainting_the_icon_costs_only_its_pixels() {
    let mut h = Harness::new(fixture_classes());
    start_menu_xlet(&mut h);
    wait_drawn(&mut h);
    check_repaint_cost(&mut h, XLET, (120, 120));
    h.shutdown().expect("shutdown");
}

/// Rewrites `tests/frames/text-menu.png`:
///
/// ```text
/// cargo test --release -p bdj-platform --test drawing_compositor rewrite_the_text_menu_frame -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn rewrite_the_text_menu_frame() {
    let mut h = Harness::new(fixture_classes());
    start_menu_xlet(&mut h);
    wait_drawn(&mut h);
    let frame = flatten_over_black(&h.plane.snapshot().expect("the plane is open"));
    let png = bdj_graphics::png::frame_to_png(&frame);
    // Tests run in the package directory.
    let dir = std::path::Path::new("../../tests/frames");
    let path = dir.join("text-menu.png");
    std::fs::write(&path, &png).expect("the frame write");
    println!(
        "captured {} ({} bytes) — fill the manifest row (tests/frames/manifest.md)",
        path.display(),
        png.len()
    );
    h.shutdown().expect("shutdown");
}