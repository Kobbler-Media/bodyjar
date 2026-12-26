//! Titles, menus and input.

use std::ffi::{c_char, c_int, c_uint, CStr};

use bodyjar::{Key, KeyAction, Player, Result};

use crate::debug;
use crate::handle::{with, with_player, Bluray};
use crate::types::SoundEffect;

const TOP_MENU: u32 = 0;
const FIRST_PLAY: u32 = 0xffff;
const PRESSED: u32 = 0x8000_0000;
const TYPED: u32 = 0x4000_0000;
const RELEASED: u32 = 0x2000_0000;
const FLAGS: u32 = PRESSED | TYPED | RELEASED;

fn succeeded(result: Result<()>) -> Option<c_int> {
    result.map_err(debug::error).ok().map(|()| 1)
}

#[no_mangle]
pub unsafe extern "C" fn bd_play(bd: *mut Bluray) -> c_int {
    with_player(bd, 0, |player| succeeded(player.play()))
}

#[no_mangle]
pub unsafe extern "C" fn bd_play_title(bd: *mut Bluray, title: c_uint) -> c_int {
    with_player(bd, 0, |player| match title {
        TOP_MENU => succeeded(player.menu_call()),
        _ => succeeded(player.play_title(title)),
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_menu_call(bd: *mut Bluray, pts: i64) -> c_int {
    with_player(bd, 0, |player| {
        shown(player, pts);
        succeeded(player.menu_call())
    })
}

/// Takes the position that comes with most calls; -1 stands for none.
fn shown(player: &Player, pts: i64) {
    if pts >= 0 {
        player.set_position(pts);
    }
}

#[no_mangle]
pub unsafe extern "C" fn bd_set_scr(bd: *mut Bluray, pts: i64) {
    with_player(bd, (), |player| {
        player.expect_positions();
        shown(player, pts);
        None
    });
}

/// Only stopping and going on matter here; 90000 is normal speed.
#[no_mangle]
pub unsafe extern "C" fn bd_set_rate(bd: *mut Bluray, rate: u32) -> c_int {
    with_player(bd, -1, |player| {
        player.set_paused(rate == 0);
        Some(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_user_input(bd: *mut Bluray, pts: i64, key: u32) -> c_int {
    with_player(bd, -1, |player| {
        shown(player, pts);
        if !player.has_menus_running() {
            return None;
        }
        let code = Key(key & !FLAGS);
        let actions = [
            (PRESSED, KeyAction::Press),
            (TYPED, KeyAction::Type),
            (RELEASED, KeyAction::Release),
        ];
        let used = match key & FLAGS {
            0 | FLAGS => player.key(code, KeyAction::Click).is_ok_and(|used| used),
            flags => {
                let mut used = false;
                for (_, action) in actions.into_iter().filter(|(flag, _)| flags & flag != 0) {
                    used |= player.key(code, action).is_ok_and(|used| used);
                }
                used
            }
        };
        Some(used.into())
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_mouse_select(bd: *mut Bluray, pts: i64, x: u16, y: u16) -> c_int {
    with_player(bd, -1, |player| {
        shown(player, pts);
        player.has_menus_running().then(|| player.pointer_move(x.into(), y.into()).into())
    })
}

/// The samples stay valid until `bd_close`.
#[no_mangle]
pub unsafe extern "C" fn bd_get_sound_effect(
    bd: *mut Bluray,
    id: c_uint,
    effect: *mut SoundEffect,
) -> c_int {
    with(bd, -1, |bd| {
        let disc = bd.disc.get()?;
        let effect = effect.as_mut()?;
        let sounds = disc.sounds.get_or_init(|| disc.player.sounds());
        if sounds.is_empty() {
            return None;
        }
        let Some(sound) = sounds.get(id as usize) else { return Some(0) };
        *effect = SoundEffect {
            num_channels: sound.channels,
            num_frames: (sound.samples.len() / usize::from(sound.channels.max(1))) as u32,
            samples: sound.samples.as_ptr(),
        };
        Some(1)
    })
}

/// Starts the title that runs a BDJO file, given as its number.
#[no_mangle]
pub unsafe extern "C" fn bd_start_bdj(bd: *mut Bluray, object: *const c_char) -> c_int {
    with_player(bd, 0, |player| {
        if object.is_null() {
            return None;
        }
        let name = CStr::from_ptr(object).to_string_lossy();
        let object: u32 = name.trim_end_matches(".bdjo").parse().ok()?;
        let info = player.info();
        let runs = |title: &bodyjar::TitleEntry| title.bdj && title.object == object;
        let title = if info.first_play.as_ref().is_some_and(runs) {
            FIRST_PLAY
        } else if info.top_menu.as_ref().is_some_and(runs) {
            TOP_MENU
        } else {
            info.titles.iter().position(runs)? as u32 + 1
        };
        succeeded(player.start_title(title))
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_stop_bdj(bd: *mut Bluray) {
    with_player(bd, (), |player| {
        player.stop();
        None
    });
}
