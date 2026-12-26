//! A HAVi menu driven with keys: focus events, repainted areas, actions and teardown.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::session::CtxRecord;
use bdj_platform::MockNavigator;
use bdj_vm::{JavaFault, Value, VmError};

#[path = "../common/settle.rs"]
mod settle;
use settle::wait_drawn;
#[path = "../common/test_surface.rs"]
mod test_surface;
use test_surface::{SurfaceEvent, TestSurface};

const STARTED: i32 = 0;
const PAUSED: i32 = 3;
const XLET: &str = "basics/MenuXlet";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const VK_ENTER: i32 = 10;
const VK_UP: i32 = 38;
const VK_DOWN: i32 = 40;
const VK_A: i32 = 65;

const W: u32 = 1920;
const H: u32 = 1080;
const WHITE: i32 = 0xFFFF_FFFFu32 as i32;
/// The focus border, in the buttons' foreground colour.
const YELLOW: i32 = 0xFFFF_FF00u32 as i32;
const PICTURE: i32 = 0xFF00_0007u32 as i32;

/// An inclusive `(x0, y0, x1, y1)`.
type Area = (u32, u32, u32, u32);
const PLAY: Area = (100, 150, 399, 209);
const STOP: Area = (100, 250, 399, 309);
const EXIT: Area = (100, 350, 399, 409);
const ICON: Area = (500, 150, 619, 269);

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (XLET, include_bytes!("classes/basics/MenuXlet.class").to_vec()),
        ("basics/MenuXlet$Rep", include_bytes!("classes/basics/MenuXlet$Rep.class").to_vec()),
        ("basics/MenuXlet$Act", include_bytes!("classes/basics/MenuXlet$Act.class").to_vec()),
        ("basics/MenuXlet$KeyRep", include_bytes!("classes/basics/MenuXlet$KeyRep.class").to_vec()),
    ]
}

fn void_ok<T>(r: Result<T, VmError>) -> bool {
    match r {
        Ok(_) => true,
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what })) => {
            what.ends_with("returned void")
        }
        Err(_) => false,
    }
}

fn wait_line(h: &mut Harness, line: &str) {
    assert!(
        h.wait_for(|h| h.captured().lines().any(|l| l == line), WATCHDOG),
        "no {line:?} in:\n{}",
        h.captured()
    );
}

fn events(surf: &Mutex<TestSurface>) -> Vec<SurfaceEvent> {
    surf.lock().unwrap().events.clone()
}

fn union(a: Area, b: Area) -> Area {
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}

/// Finish drawing; the pushes since `from` must cover exactly `want`. Returns where the next
/// step starts.
fn expect_dirty(h: &mut Harness, surf: &Mutex<TestSurface>, from: usize, want: Area) -> usize {
    wait_drawn(h);
    let all = events(surf);
    assert_eq!(all[from..].iter().filter_map(|e| e.dirty).reduce(union), Some(want));
    all.len()
}

/// Finish the opening paints, the first of which opens the plane. Returns their number.
fn expect_open(h: &mut Harness, surf: &Mutex<TestSurface>) -> usize {
    wait_drawn(h);
    let all = events(surf);
    let opened: Vec<_> = all.iter().map(|e| (e.w, e.h, e.plane_open)).collect();
    assert_eq!(opened[0], (W, H, true));
    assert!(opened[1..].iter().all(|e| *e == (W, H, false)), "{opened:?}");
    all.len()
}

fn start(h: &mut Harness) {
    h.open(Arc::new(Mutex::new(MockNavigator::new())));
    let ctx = h.load_app(&AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    });
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init");
    h.start_app(ctx);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG), "start");
    wait_line(h, "ready");
}

fn world() -> (Harness, Arc<Mutex<TestSurface>>) {
    let surf = Arc::new(Mutex::new(TestSurface::default()));
    let mut h = Harness::new(fixture_classes());
    h.session.set_surface(surf.clone());
    start(&mut h);
    (h, surf)
}

#[test]
fn a_menu_is_drawn_navigated_and_torn_down() {
    let (mut h, surf) = world();
    wait_line(&mut h, "focus:gained:PLAY");
    let mut seen = expect_open(&mut h, &surf);

    for (key, from, to, area) in [
        (VK_DOWN, "PLAY", "STOP", union(PLAY, STOP)),
        (VK_UP, "STOP", "PLAY", union(PLAY, STOP)),
        (VK_UP, "PLAY", "EXIT", union(PLAY, EXIT)),
        (VK_DOWN, "EXIT", "PLAY", union(PLAY, EXIT)),
    ] {
        h.clear_captured();
        assert!(h.inject_key(key));
        wait_line(&mut h, &format!("focus:gained:{to}"));
        seen = expect_dirty(&mut h, &surf, seen, area);
        assert_eq!(h.captured(), format!("focus:lost:{from}\nfocus:gained:{to}\n"));
        let pixels = surf.lock().unwrap().pixels().expect("pixels");
        for (name, r) in [("PLAY", PLAY), ("STOP", STOP), ("EXIT", EXIT)] {
            let corner = pixels[(r.1 * W + r.0) as usize];
            assert_eq!(corner, if name == to { YELLOW } else { 0 }, "border of {name}, focus on {to}");
        }
    }

    h.clear_captured();
    assert!(h.inject_key(VK_A));
    wait_line(&mut h, "released:A");
    assert_eq!(h.captured(), "key:A\ntyped:A\nreleased:A\n");

    assert!(h.inject_key(VK_ENTER));
    wait_line(&mut h, "action:PLAY");
    expect_dirty(&mut h, &surf, seen, PLAY);

    let pixels = surf.lock().unwrap().pixels().expect("pixels");
    let at = |x: usize, y: usize| pixels[y * W as usize + x];
    assert!((52..76).any(|y| (100..170).any(|x| at(x, y) == WHITE)), "no ink in the title");
    assert_eq!((at(500, 150), at(619, 269), at(620, 269)), (PICTURE, PICTURE, 0));

    h.shutdown().expect("shutdown");
    let last = events(&surf).pop().expect("close");
    assert_eq!((last.w, last.h, last.dirty, last.plane_open), (0, 0, None, false));
    wait_line(&mut h, "destroy");
    let group = CtxRecord::group_name_for(0x1234, 0x5678);
    assert!(h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG), "threads left in {group}");
}

/// The `(source, family, keyChar, when)` constructor of `UserEvent`.
#[test]
fn user_event_typed_ctor() {
    let mut h = Harness::new(Vec::new());
    let entry = h.machine.load_class("org/dvb/event/UserEvent").expect("load");
    let layout = h.machine.instance_layout(&entry).expect("layout");
    let ue = h.machine.alloc_instance_obj(&entry, &layout).expect("alloc");
    let source = h.machine.new_string_obj("src").expect("string");
    let when = 0x0123_4567_89AB_CDEF_i64;
    let args = [Value::Ref(source), Value::Int(1), Value::Int('K' as i32), Value::Long(when)];
    assert!(void_ok(h.machine.call_method(ue, "<init>", "(Ljava/lang/Object;ICJ)V", &args)));
    for (method, desc, want) in [
        ("getFamily", "()I", Value::Int(1)),
        ("getType", "()I", Value::Int(400)),
        ("getCode", "()I", Value::Int('K' as i32)),
        ("getKeyChar", "()C", Value::Int('K' as i32)),
        ("getWhen", "()J", Value::Long(when)),
    ] {
        assert_eq!(h.machine.call_method(ue, method, desc, &[]).expect(method), want, "{method}");
    }
}

#[test]
fn a_frame_of_a_self_drawing_menu_repaints_only_what_it_draws() {
    let (mut h, surf) = world();
    let opening = expect_open(&mut h, &surf);
    for _ in 0..60 {
        assert!(void_ok(h.machine.invoke_static(XLET, "repaintFrame", "()V", &[])));
    }
    let frames = events(&surf).split_off(opening);
    assert!(frames.len() >= 60, "{} pushes", frames.len());
    let outside = frames.iter().find(|e| e.dirty.is_none_or(|d| union(d, ICON) != ICON));
    assert_eq!(outside, None);
}
