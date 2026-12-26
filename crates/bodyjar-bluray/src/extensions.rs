//! What `include/bodyjar.h` adds to libbluray's interface.

use std::ffi::{c_char, c_int};
use std::sync::atomic::Ordering;

use bodyjar::{Player, PointerKind, PointerStatus, VideoWindow};

use crate::handle::{with, with_player, Bluray};

/// Counts changes to `bodyjar.h`.
const INTERFACE: c_int = 2;

#[repr(C)]
pub struct Button {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub selected: u8,
}

#[repr(C)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[no_mangle]
pub extern "C" fn bodyjar_interface_version() -> c_int {
    INTERFACE
}

#[no_mangle]
pub extern "C" fn bodyjar_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

#[repr(C)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<bodyjar::Area> for Area {
    fn from(bodyjar::Area { x, y, w, h }: bodyjar::Area) -> Self {
        Self { x, y, w, h }
    }
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_enable_events(bd: *mut Bluray, enable: c_int) {
    with(bd, (), |bd| {
        bd.extended_events.store(enable != 0, Ordering::Relaxed);
        bd.player()?.set_follows_video_window(enable != 0);
        None
    });
}

/// Returns 1 if the film does not simply fill the screen.
#[no_mangle]
pub unsafe extern "C" fn bodyjar_video_window(
    bd: *mut Bluray,
    source: *mut Area,
    destination: *mut Area,
) -> c_int {
    let window = with_player(bd, VideoWindow::default(), |player| Some(player.video_window()));
    if !source.is_null() {
        source.write(window.source.into());
    }
    if !destination.is_null() {
        destination.write(window.destination.into());
    }
    (window != VideoWindow::default()).into()
}

unsafe fn pointer(
    bd: *mut Bluray,
    act: impl FnOnce(&Player) -> bodyjar::Result<bool>,
) -> c_int {
    with_player(bd, -1, |player| {
        player.has_menus_running().then(|| act(player).is_ok_and(|used| used).into())
    })
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_tap(bd: *mut Bluray, x: u16, y: u16) -> c_int {
    pointer(bd, |player| player.tap(x.into(), y.into()))
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_pointer_move(bd: *mut Bluray, x: u16, y: u16) -> c_int {
    pointer(bd, |player| Ok(player.pointer_move(x.into(), y.into())))
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_pointer_press(bd: *mut Bluray, x: u16, y: u16) -> c_int {
    pointer(bd, |player| player.pointer_press(x.into(), y.into()))
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_pointer_release(bd: *mut Bluray, x: u16, y: u16) -> c_int {
    pointer(bd, |player| player.pointer_release(x.into(), y.into()))
}

/// Returns a number for [`bodyjar_pointer_status`], or 0 if no BD-J title runs.
#[no_mangle]
pub unsafe extern "C" fn bodyjar_pointer_event(
    bd: *mut Bluray,
    kind: u32,
    x: u16,
    y: u16,
) -> u32 {
    let kind = match kind {
        0 => PointerKind::Move,
        1 => PointerKind::Down,
        2 => PointerKind::Up,
        3 => PointerKind::Cancel,
        4 => PointerKind::SecondDown,
        5 => PointerKind::Tap,
        6 => PointerKind::Popup,
        7 => PointerKind::Back,
        _ => return 0,
    };
    with_player(bd, 0, |player| player.pointer_event(kind, x.into(), y.into()))
}

#[no_mangle]
pub unsafe extern "C" fn bodyjar_pointer_status(
    bd: *mut Bluray,
    event: u32,
    item: *mut Place,
) -> c_int {
    let status =
        with_player(bd, PointerStatus::Unknown, |player| Some(player.pointer_status(event)));
    match status {
        PointerStatus::Pending => 0,
        PointerStatus::Selected(r) => {
            if !item.is_null() {
                item.write(Place { x: r.x0, y: r.y0, w: r.width(), h: r.height() });
            }
            1
        }
        PointerStatus::Handled => 2,
        PointerStatus::Nothing => 3,
        PointerStatus::Unsure => 4,
        PointerStatus::TooSlow => 5,
        PointerStatus::Cancelled => 6,
        PointerStatus::Unknown => 7,
    }
}

/// Fills in up to `room` places and returns how many there are.
#[no_mangle]
pub unsafe extern "C" fn bodyjar_targets(
    bd: *mut Bluray,
    targets: *mut Place,
    room: c_int,
) -> c_int {
    with_player(bd, 0, |player| {
        let mut known = player.pointer_targets();
        known.extend(player.buttons().iter().map(|b| b.rect));
        if !targets.is_null() {
            for (i, r) in known.iter().take(room.max(0) as usize).enumerate() {
                let [x, y, w, h] = [r.x, r.y, r.w, r.h].map(|n| n as i32);
                targets.add(i).write(Place { x, y, w, h });
            }
        }
        Some(known.len() as c_int)
    })
}

/// Fills in up to `room` buttons and returns how many there are.
#[no_mangle]
pub unsafe extern "C" fn bodyjar_buttons(
    bd: *mut Bluray,
    buttons: *mut Button,
    room: c_int,
) -> c_int {
    with_player(bd, 0, |player| {
        let shown = player.buttons();
        if !buttons.is_null() {
            for (i, b) in shown.iter().take(room.max(0) as usize).enumerate() {
                let r = b.rect;
                buttons.add(i).write(Button {
                    id: b.id,
                    x: r.x as u16,
                    y: r.y as u16,
                    w: r.w as u16,
                    h: r.h as u16,
                    selected: b.selected.into(),
                });
            }
        }
        Some(shown.len() as c_int)
    })
}
