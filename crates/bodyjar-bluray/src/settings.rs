//! Player settings, before and after a disc is open.

use std::ffi::{c_char, c_int, CStr};
use std::path::PathBuf;

use bodyjar::{Player, Restriction};

use crate::handle::{lock, with, Bluray};

const PARENTAL_LEVEL: u32 = 13;
const AUDIO_CAPABILITY: u32 = 15;
const AUDIO_LANGUAGE: u32 = 16;
const SUBTITLE_LANGUAGE: u32 = 17;
const MENU_LANGUAGE: u32 = 18;
const COUNTRY: u32 = 19;
const OUTPUT_PREFERENCE: u32 = 21;
const DISPLAY_CAPABILITY: u32 = 23;
const PLAYER_PROFILE: u32 = 31;
const DECODE_SUBTITLES: u32 = 0x100;
const PERSISTENT_STORAGE: u32 = 0x101;
const RESTRICTION_LEVEL: u32 = 0x102;
const PERSISTENT_ROOT: u32 = 0x200;
const CACHE_ROOT: u32 = 0x201;
const JAVA_HOME: u32 = 0x202;

const SUBTITLE_REGISTER: u32 = 2;
const SUBTITLES_SHOWN: u32 = 1 << 31;

pub struct Settings {
    pub decode_subtitles: bool,
    restriction: Restriction,
    keep_storage: bool,
    storage_root: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        let keep = std::env::var("LIBBLURAY_PERSISTENT_STORAGE").ok();
        Self {
            decode_subtitles: false,
            restriction: Restriction::default(),
            keep_storage: !keep.is_some_and(|v| v == "no" || v == "0"),
            storage_root: None,
        }
    }
}

impl Settings {
    /// Where BD-J titles keep their files; `None` to forget them.
    pub fn storage(&self) -> Option<PathBuf> {
        let variable = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let default = || {
            let data = variable("XDG_DATA_HOME")
                .or_else(|| Some(variable("HOME")?.join(".local/share")))?;
            Some(data.join("bluray/dvb.persistent.root"))
        };
        let root = || self.storage_root.clone().or_else(|| variable("LIBBLURAY_PERSISTENT_ROOT"));
        self.keep_storage.then(|| root().or_else(default)).flatten()
    }

    pub fn apply(&self, player: &Player) {
        player.set_decode_subtitles(self.decode_subtitles);
        player.set_restriction(self.restriction);
        player.set_storage(self.storage());
    }
}

fn restriction(level: u32) -> Option<Restriction> {
    Some(match level {
        0..=4 => Restriction::Disabled,
        5..=9 => Restriction::Relaxed,
        10..=19 => Restriction::Safe,
        20 => Restriction::Compliant,
        _ => return None,
    })
}

fn write_register(bd: &Bluray, register: u32, value: u32, mask: u32) {
    match bd.player() {
        Some(player) => player.write_register(register, value, mask),
        None => bd.registers.psr_update(register, value, mask),
    }
}

fn change(bd: &Bluray, change: impl FnOnce(&mut Settings)) -> Option<c_int> {
    let mut settings = lock(&bd.settings);
    change(&mut settings);
    if let Some(player) = bd.player() {
        settings.apply(player);
    }
    Some(1)
}

fn set(bd: &Bluray, setting: u32, value: u32) -> Option<c_int> {
    match setting {
        PARENTAL_LEVEL | AUDIO_CAPABILITY..=OUTPUT_PREFERENCE | DISPLAY_CAPABILITY..=PLAYER_PROFILE => {
            write_register(bd, setting, value, u32::MAX);
            Some(1)
        }
        DECODE_SUBTITLES => {
            let shown = if value != 0 { SUBTITLES_SHOWN } else { 0 };
            write_register(bd, SUBTITLE_REGISTER, shown, SUBTITLES_SHOWN);
            change(bd, |s| s.decode_subtitles = value != 0)
        }
        PERSISTENT_STORAGE if bd.player().is_some_and(Player::has_menus_running) => None,
        PERSISTENT_STORAGE => change(bd, |s| s.keep_storage = value != 0),
        RESTRICTION_LEVEL => {
            let level = restriction(value)?;
            change(bd, |s| s.restriction = level)
        }
        _ => None,
    }
}

/// A language or country as registers hold it, first letter highest.
fn letters(text: &str, count: usize) -> u32 {
    text.bytes().take(count).fold(0, |code, letter| code << 8 | u32::from(letter))
}

#[no_mangle]
pub unsafe extern "C" fn bd_set_player_setting(bd: *mut Bluray, setting: u32, value: u32) -> c_int {
    with(bd, 0, |bd| set(bd, setting, value))
}

#[no_mangle]
pub unsafe extern "C" fn bd_set_player_setting_str(
    bd: *mut Bluray,
    setting: u32,
    value: *const c_char,
) -> c_int {
    with(bd, 0, |bd| {
        let text = (!value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy());
        match setting {
            AUDIO_LANGUAGE | SUBTITLE_LANGUAGE | MENU_LANGUAGE => {
                set(bd, setting, letters(&text.unwrap_or_default(), 3))
            }
            COUNTRY => set(bd, setting, letters(&text.unwrap_or_default(), 2)),
            PERSISTENT_ROOT => {
                let root = text.filter(|t| !t.is_empty()).map(|t| PathBuf::from(&*t));
                change(bd, |s| s.storage_root = root)
            }
            // Accepted, but there is no Java home, and nothing is cached on disk.
            CACHE_ROOT | JAVA_HOME => Some(1),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: u32 = 20;

    #[test]
    fn settings_reach_registers_before_a_disc_is_open() {
        let bd = Bluray::new();
        let bd: *const Bluray = &bd;
        let read = |n| unsafe { &*bd }.registers.psr_read(n);
        let bd = bd.cast_mut();
        unsafe {
            assert_eq!(bd_set_player_setting(bd, REGION, 2), 1);
            assert_eq!(bd_set_player_setting_str(bd, MENU_LANGUAGE, c"deu".as_ptr()), 1);
            assert_eq!(bd_set_player_setting_str(bd, COUNTRY, c"de".as_ptr()), 1);
            assert_eq!(bd_set_player_setting(bd, 22, 1), 0);
            assert_eq!(bd_set_player_setting(bd, RESTRICTION_LEVEL, 21), 0);
            assert_eq!(bd_set_player_setting_str(bd, REGION, c"1".as_ptr()), 0);
        }
        assert_eq!([REGION, MENU_LANGUAGE, COUNTRY].map(read), [2, 0x64_6575, 0x6465]);
    }
}
