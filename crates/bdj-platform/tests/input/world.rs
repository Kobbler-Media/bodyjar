//! What the InputXlet targets share: the fixture, its launch and bounded waits.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::BdjEvent;
use bdj_platform::session::CtxRecord;
use bdj_platform::MockNavigator;

#[path = "../common/test_surface.rs"]
mod test_surface;
use test_surface::TestSurface;

pub const XLET: &str = "input/InputXlet";
/// Only turns a hang into a failure.
pub const WATCHDOG: Duration = Duration::from_secs(60);
/// Long enough for something that must not happen to have happened.
const SETTLE: Duration = Duration::from_millis(200);

/// `BD_VK` parameters and their flag bits.
pub const PRESSED: u32 = 0x8000_0000;
pub const TYPED: u32 = 0x4000_0000;
pub const RELEASED: u32 = 0x2000_0000;
pub const KEY_1: u32 = 1;
pub const KEY_LEFT: u32 = 14;
pub const KEY_RIGHT: u32 = 15;
pub const KEY_ENTER: u32 = 16;

const W: usize = 1920;
const YELLOW: i32 = 0xFFFF_FF00u32 as i32;
const BUTTONS: [(&str, usize); 3] = [("PLAY", 150), ("STOP", 250), ("EXIT", 350)];

pub struct World {
    pub h: Harness,
    pub handle: i64,
    pub surface: Arc<Mutex<TestSurface>>,
}

pub fn world() -> World {
    let classes = vec![
        (XLET, include_bytes!("classes/input/InputXlet.class").to_vec()),
        ("input/InputXlet$Rep", include_bytes!("classes/input/InputXlet$Rep.class").to_vec()),
        ("input/InputXlet$Act", include_bytes!("classes/input/InputXlet$Act.class").to_vec()),
        ("input/InputXlet$KeyRep", include_bytes!("classes/input/InputXlet$KeyRep.class").to_vec()),
        ("input/InputXlet$TRep", include_bytes!("classes/input/InputXlet$TRep.class").to_vec()),
    ];
    let surface = Arc::new(Mutex::new(TestSurface::default()));
    let h = Harness::new(classes);
    h.session.set_surface(surface.clone());
    let handle = h.open(Arc::new(Mutex::new(MockNavigator::new())));
    World { h, handle, surface }
}

impl World {
    /// Start the xlet as app `id` in a mode, up to its `ready` line.
    pub fn start(&mut self, id: u32, mode: &str) {
        let ctx = self.h.load_app(&AppSpec {
            oid: id,
            aid: id,
            xlet_class: XLET.to_string(),
            home: "/bd/home".to_string(),
            args: vec![mode.to_string()],
            scope: None,
        });
        self.h.init_app(ctx);
        assert!(self.h.wait_state(ctx, 3, WATCHDOG), "init");
        self.h.start_app_with_args(ctx, &[mode]);
        assert!(self.h.wait_state(ctx, 0, WATCHDOG), "start");
        self.expect(&format!("ready:{mode}:{id}"));
        if mode != "awt" && mode != "map" {
            self.expect("focus:gained:PLAY");
            self.expect_focus_on("PLAY");
        }
    }

    pub fn expect_registered(&mut self, mode: &str, id: u32) {
        self.expect(&format!("registered:{mode}:{id}:true"));
    }

    pub fn expect(&mut self, line: &str) {
        self.expect_match(line, |l| l == line);
    }

    pub fn expect_line_with(&mut self, start: &str) {
        self.expect_match(start, |l| l.starts_with(start));
    }

    fn expect_match(&mut self, what: &str, matches: impl Fn(&str) -> bool) {
        assert!(
            self.h.wait_for(|h| h.captured().lines().any(&matches), WATCHDOG),
            "no {what:?} in:\n{}",
            self.h.captured()
        );
    }

    /// Deliver a key event the raw way; everything printed for it must be `want`, in order.
    pub fn press(&mut self, param: u32, want: &[&str]) {
        self.h.clear_captured();
        let done = self.h.process_event(self.handle, BdjEvent::VkKey, param as i32, &[]);
        assert!(done.expect("process_event"), "{param:#x} was dropped");
        self.expect_exactly(want);
    }

    /// Deliver a key through the front door, `bd_user_input`.
    pub fn input(&mut self, param: u32, want: &[&str]) {
        self.h.clear_captured();
        let done = self.h.user_input(self.handle, param, &[]);
        assert!(done.expect("user_input"), "{param:#x} was dropped");
        self.expect_exactly(want);
    }

    pub fn expect_exactly(&mut self, want: &[&str]) {
        self.h.wait_for(|h| h.captured().lines().count() >= want.len(), WATCHDOG);
        self.h.wait_for(|_| false, SETTLE);
        assert_eq!(self.h.captured().lines().collect::<Vec<_>>(), want);
    }

    /// Wait until the focus border is on one button only.
    pub fn expect_focus_on(&mut self, label: &str) {
        let surface = Arc::clone(&self.surface);
        let borders = || {
            let pixels = surface.lock().unwrap().pixels().unwrap_or_default();
            BUTTONS
                .iter()
                .filter(|(_, y)| pixels.get(y * W + 100) == Some(&YELLOW))
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
        };
        assert!(self.h.wait_for(|_| borders() == [label], WATCHDOG), "focus on {:?}", borders());
    }

    /// Shut down; the plane closes and the app's threads end.
    pub fn finish(mut self, id: u32) {
        self.h.shutdown().expect("shutdown");
        let last = self.surface.lock().unwrap().events.pop().expect("close");
        assert_eq!((last.w, last.dirty, last.plane_open), (0, None, false));
        let group = CtxRecord::group_name_for(id, id);
        assert!(self.h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG), "threads in {group}");
    }
}
