//! Reading, seeking and choosing streams.

use std::ffi::{c_int, c_uint};
use std::sync::atomic::Ordering;

use bodyjar::playback::{Position, Ticks};
use bodyjar::{Error, Player, Read, Result};

use crate::debug;
use crate::events::{self, to_c};
use crate::handle::{with, with_player, Bluray};
use crate::types::Event;

const PACKET: u64 = 192;
const AUDIO: u32 = 0;
const SUBTITLES: u32 = 1;

/// The caller's buffer.
///
/// # Safety
/// `buf` has room for `len` bytes, unless it is null.
unsafe fn buffer<'a>(buf: *mut u8, len: c_int) -> Option<&'a mut [u8]> {
    let len = usize::try_from(len).ok()?;
    (!buf.is_null()).then(|| std::slice::from_raw_parts_mut(buf, len))
}

#[no_mangle]
pub unsafe extern "C" fn bd_read(bd: *mut Bluray, buf: *mut u8, len: c_int) -> c_int {
    with_player(bd, -1, |player| {
        let read = player.read_data(buffer(buf, len)?);
        Some(read.map_err(debug::error).ok()? as c_int)
    })
}

/// Returns data or an event, never both. The event applies to what is read
/// after it.
#[no_mangle]
pub unsafe extern "C" fn bd_read_ext(
    bd: *mut Bluray,
    buf: *mut u8,
    len: c_int,
    event: *mut Event,
) -> c_int {
    if event.is_null() {
        return bd_read(bd, buf, len);
    }
    *event = events::NONE;
    with(bd, -1, |bd| {
        let player = bd.player()?;
        let extended = bd.extended_events.load(Ordering::Relaxed);
        let buf = buffer(buf, len).unwrap_or_default();
        loop {
            match player.read(buf).map_err(debug::error).ok()? {
                Read::Data(n) => return Some(n as c_int),
                Read::Idle => return Some(0),
                Read::Event(e) => {
                    if let Some(e) = to_c(e, extended) {
                        *event = e;
                        return Some(0);
                    }
                }
            }
        }
    })
}

/// Without a place for an event this only starts the queue.
#[no_mangle]
pub unsafe extern "C" fn bd_get_event(bd: *mut Bluray, event: *mut Event) -> c_int {
    if !event.is_null() {
        *event = events::NONE;
    }
    with(bd, 0, |bd| {
        let player = bd.player()?;
        if event.is_null() {
            player.follow_events();
            return None;
        }
        let extended = bd.extended_events.load(Ordering::Relaxed);
        *event = std::iter::from_fn(|| player.next_event()).find_map(|e| to_c(e, extended))?;
        Some(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_read_skip_still(bd: *mut Bluray) -> c_int {
    with_player(bd, 0, |player| Some(player.skip_still().ok()?.into()))
}

fn byte(player: &Player) -> i64 {
    player.read_position().map_or(0, |p| p.byte as i64)
}

/// Where the seek landed; where reading was if it failed, and -1 if the disc
/// does not allow it.
unsafe fn seek(bd: *mut Bluray, to: impl FnOnce(&Player) -> Result<()>) -> i64 {
    with_player(bd, -1, |player| match to(player) {
        Err(Error::Forbidden(_)) => None,
        result => {
            result.unwrap_or_else(debug::error);
            Some(byte(player))
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_seek(bd: *mut Bluray, position: u64) -> i64 {
    seek(bd, |player| player.seek_byte(position))
}

#[no_mangle]
pub unsafe extern "C" fn bd_seek_time(bd: *mut Bluray, tick: u64) -> i64 {
    seek(bd, |player| player.seek_time(Ticks::from_90k(tick)))
}

#[no_mangle]
pub unsafe extern "C" fn bd_seek_chapter(bd: *mut Bluray, chapter: c_uint) -> i64 {
    seek(bd, |player| player.seek_chapter(chapter as usize))
}

#[no_mangle]
pub unsafe extern "C" fn bd_seek_mark(bd: *mut Bluray, mark: c_uint) -> i64 {
    seek(bd, |player| player.seek_mark(mark as usize))
}

#[no_mangle]
pub unsafe extern "C" fn bd_seek_playitem(bd: *mut Bluray, item: c_uint) -> i64 {
    seek(bd, |player| player.seek_item(item as usize))
}

unsafe fn position<R>(bd: *mut Bluray, fallback: R, what: impl FnOnce(Position) -> R) -> R {
    with_player(bd, fallback, |player| player.read_position().map(what))
}

#[no_mangle]
pub unsafe extern "C" fn bd_tell(bd: *mut Bluray) -> u64 {
    position(bd, 0, |p| p.read)
}

#[no_mangle]
pub unsafe extern "C" fn bd_tell_time(bd: *mut Bluray) -> u64 {
    position(bd, 0, |p| p.time.as_90k())
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_title_size(bd: *mut Bluray) -> u64 {
    with_player(bd, 0, |player| Some(player.timeline()?.packets * PACKET))
}

#[no_mangle]
pub unsafe extern "C" fn bd_chapter_pos(bd: *mut Bluray, chapter: c_uint) -> i64 {
    with_player(bd, -1, |player| {
        let timeline = player.timeline()?;
        Some((timeline.chapters.get(chapter as usize)?.title_packet * PACKET) as i64)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_current_chapter(bd: *mut Bluray) -> u32 {
    with_player(bd, 0, |player| {
        let packet = player.read_position()?.byte / PACKET;
        Some(player.timeline()?.chapter_at(packet)? as u32)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_current_angle(bd: *mut Bluray) -> c_uint {
    with_player(bd, 0, |player| Some(player.timeline()?.angle.into()))
}

#[no_mangle]
pub unsafe extern "C" fn bd_select_angle(bd: *mut Bluray, angle: c_uint) -> c_int {
    with_player(bd, 0, |player| {
        player.select_angle(angle.try_into().ok()?).map_err(debug::error).ok()?;
        Some(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_seamless_angle_change(bd: *mut Bluray, angle: c_uint) {
    with_player(bd, (), |player| {
        player.select_angle_seamlessly(angle.try_into().ok()?).map_err(debug::error).ok()
    });
}

/// `stream` counts from one.
#[no_mangle]
pub unsafe extern "C" fn bd_select_stream(
    bd: *mut Bluray,
    kind: u32,
    stream: u32,
    enable: u32,
) -> c_int {
    with_player(bd, -1, |player| {
        let selected = match kind {
            AUDIO => player.select_audio(stream),
            SUBTITLES => player.select_subtitle(stream, enable != 0),
            _ => return None,
        };
        Some(selected.is_ok().into())
    })
}
