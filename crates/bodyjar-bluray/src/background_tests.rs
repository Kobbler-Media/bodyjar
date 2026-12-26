//! BD-J backgrounds for players that move the film and for those that do not.

use std::ffi::{c_void, CString};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::extensions::bodyjar_enable_events;
use crate::handle::{lock, Bluray};
use crate::lifecycle::{bd_close, bd_open};
use crate::menus::{bd_play, bd_user_input};
use crate::overlay::bd_register_argb_overlay_proc;
use crate::playback::bd_read_ext;
use crate::teardown_tests::disc_image;
use crate::types::{ArgbOverlay, Event};

const RIGHT: u32 = 15;
const DRAW: u8 = 3;
const FLUSH: u8 = 6;
const WIDTH: usize = 1920;
const PATIENCE: Duration = Duration::from_secs(20);

type Screen = Mutex<Vec<u32>>;

unsafe extern "C" fn draw(screen: *mut c_void, overlay: *const ArgbOverlay) {
    let (mut screen, o) = (lock(&*screen.cast::<Screen>()), &*overlay);
    match o.cmd {
        DRAW => {
            for y in 0..usize::from(o.h) {
                let row = std::slice::from_raw_parts(o.argb.add(y * usize::from(o.stride)), o.w.into());
                let at = (usize::from(o.y) + y) * WIDTH + usize::from(o.x);
                screen[at..at + row.len()].copy_from_slice(row);
            }
        }
        FLUSH => {}
        _ => screen.fill(0),
    }
}

/// Plays on until the overlay is opaque, or not, beside the film's window and in it.
unsafe fn wait_for(bd: *mut Bluray, screen: &Screen, beside: bool, inside: bool, when: &str) {
    let end = Instant::now() + PATIENCE;
    let opaque = |x: usize, y: usize| lock(screen)[y * WIDTH + x] >> 24 == 255;
    while (opaque(1000, 500), opaque(1500, 300)) != (beside, inside) {
        assert!(Instant::now() < end, "{when}: beside {}, inside {}", opaque(1000, 500), opaque(1500, 300));
        let mut event = Event { event: 0, param: 0 };
        // Reading nothing keeps the film from ending.
        assert!(bd_read_ext(bd, null_mut(), 0, &mut event) >= 0);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn a_background_surrounds_a_shrunk_film_only_for_players_that_move_it() {
    let disc = CString::new(disc_image("bdj-background")).unwrap();
    let screen = Screen::new(vec![0; WIDTH * 1080]);
    // SAFETY: the screen outlives the handle.
    unsafe {
        let bd = bd_open(disc.as_ptr(), null());
        assert!(!bd.is_null());
        bd_register_argb_overlay_proc(bd, (&raw const screen).cast_mut().cast(), Some(draw), null_mut());
        assert_eq!(bd_play(bd), 1);
        wait_for(bd, &screen, true, true, "no film");
        bd_user_input(bd, -1, RIGHT);
        wait_for(bd, &screen, false, false, "a shrunk film at full size");
        bodyjar_enable_events(bd, 1);
        wait_for(bd, &screen, true, false, "a shrunk film in its window");
        bodyjar_enable_events(bd, 0);
        wait_for(bd, &screen, false, false, "back at full size");
        bd_user_input(bd, -1, RIGHT);
        bd_user_input(bd, -1, RIGHT);
        wait_for(bd, &screen, true, true, "the film closed");
        bd_close(bd);
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn events_enabled_before_playing_count_from_the_start() {
    let disc = CString::new(disc_image("bdj-background")).unwrap();
    let screen = Screen::new(vec![0; WIDTH * 1080]);
    // SAFETY: the screen outlives the handle.
    unsafe {
        let bd = bd_open(disc.as_ptr(), null());
        bodyjar_enable_events(bd, 1);
        bd_register_argb_overlay_proc(bd, (&raw const screen).cast_mut().cast(), Some(draw), null_mut());
        assert_eq!(bd_play(bd), 1);
        wait_for(bd, &screen, true, true, "no film");
        bd_user_input(bd, -1, RIGHT);
        wait_for(bd, &screen, true, false, "a shrunk film");
        bd_close(bd);
    }
}
