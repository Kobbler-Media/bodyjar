//! Lists of playlists, and playing them without menus.

use std::ffi::{c_int, c_uint};
use std::ptr::null_mut;

use bodyjar::playback::{Ticks, TitleFilter};

use crate::debug;
use crate::handle::{lock, with, Bluray, OpenDisc};
use crate::title_info::build;
use crate::types::TitleInfo;

const NO_DUPLICATES: u8 = 1;
const NO_LOOPS: u8 = 2;

impl OpenDisc {
    fn listed(&self, index: u32) -> Option<u32> {
        let titles = lock(&self.titles);
        titles.list.as_ref()?.titles.get(index as usize).map(|t| t.playlist)
    }

    fn info(&self, index: u32, playlist: u32, angle: c_uint) -> Option<*mut TitleInfo> {
        let timeline = self.player.disc().timeline(playlist, angle.try_into().ok()?);
        let timeline = timeline.map_err(|e| debug::error(format!("playlist {playlist}: {e}"))).ok()?;
        Some(build(index, &timeline))
    }
}

/// `min_length` is in seconds.
#[no_mangle]
pub unsafe extern "C" fn bd_get_titles(bd: *mut Bluray, flags: u8, min_length: u32) -> u32 {
    with(bd, 0, |bd| {
        let disc = bd.disc.get()?;
        let filter = TitleFilter {
            min_duration: Ticks::from_millis(u64::from(min_length) * 1000),
            duplicates: flags & NO_DUPLICATES != 0,
            loops: flags & NO_LOOPS != 0,
        };
        let list = disc.player.disc().titles(filter).map_err(debug::error).ok()?;
        let count = list.titles.len() as u32;
        lock(&disc.titles).list = Some(list);
        Some(count)
    })
}

/// The likely film, as an index into the last list.
#[no_mangle]
pub unsafe extern "C" fn bd_get_main_title(bd: *mut Bluray) -> c_int {
    with(bd, -1, |bd| {
        let titles = lock(&bd.disc.get()?.titles);
        let list = titles.list.as_ref()?;
        let main = list.titles.iter().position(|t| Some(t.playlist) == list.main);
        Some(main.unwrap_or(0) as c_int)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_title_info(
    bd: *mut Bluray,
    index: u32,
    angle: c_uint,
) -> *mut TitleInfo {
    with(bd, null_mut(), |bd| {
        let disc = bd.disc.get()?;
        disc.info(index, disc.listed(index)?, angle)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_playlist_info(
    bd: *mut Bluray,
    playlist: u32,
    angle: c_uint,
) -> *mut TitleInfo {
    with(bd, null_mut(), |bd| bd.disc.get()?.info(0, playlist, angle))
}

/// Leaves menus behind and plays an entry of the last list.
#[no_mangle]
pub unsafe extern "C" fn bd_select_title(bd: *mut Bluray, index: u32) -> c_int {
    with(bd, 0, |bd| {
        let disc = bd.disc.get()?;
        let playlist = disc.listed(index)?;
        disc.player.stop();
        lock(&disc.titles).current = index;
        disc.player.play_playlist(playlist).map_err(debug::error).ok()?;
        Some(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_select_playlist(bd: *mut Bluray, playlist: u32) -> c_int {
    with(bd, 0, |bd| {
        let disc = bd.disc.get()?;
        {
            let mut titles = lock(&disc.titles);
            let index = titles.list.as_ref().and_then(|list| {
                list.titles.iter().position(|t| t.playlist == playlist)
            });
            titles.current = index.map_or(titles.current, |i| i as u32);
        }
        disc.player.play_playlist(playlist).map_err(debug::error).ok()?;
        Some(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_current_title(bd: *mut Bluray) -> u32 {
    with(bd, 0, |bd| Some(lock(&bd.disc.get()?.titles).current))
}
