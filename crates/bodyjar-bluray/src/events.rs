//! Events by their numbers in the C interface.

use std::ffi::{c_char, CStr};

use bodyjar::{Event, Fault};

use crate::types;

const NAMES: [&CStr; 34] = [
    c"NONE",
    c"ERROR",
    c"READ_ERROR",
    c"ENCRYPTED",
    c"ANGLE",
    c"TITLE",
    c"PLAYLIST",
    c"PLAYITEM",
    c"CHAPTER",
    c"PLAYMARK",
    c"END_OF_TITLE",
    c"AUDIO_STREAM",
    c"IG_STREAM",
    c"PG_TEXTST_STREAM",
    c"PIP_PG_TEXTST_STREAM",
    c"SECONDARY_AUDIO_STREAM",
    c"SECONDARY_VIDEO_STREAM",
    c"PG_TEXTST",
    c"PIP_PG_TEXTST",
    c"SECONDARY_AUDIO",
    c"SECONDARY_VIDEO",
    c"SECONDARY_VIDEO_SIZE",
    c"PLAYLIST_STOP",
    c"DISCONTINUITY",
    c"SEEK",
    c"STILL",
    c"STILL_TIME",
    c"SOUND_EFFECT",
    c"IDLE",
    c"POPUP",
    c"MENU",
    c"STEREOSCOPIC_STATUS",
    c"KEY_INTEREST_TABLE",
    c"UO_MASK_CHANGED",
];

pub const NONE: types::Event = types::Event { event: 0, param: 0 };

/// In `bodyjar.h`: libbluray has nothing like it.
const VIDEO_WINDOW: u32 = 0x1000;

/// `None` for what the C interface has no event for. Players may index tables
/// by event number, so they get ours only if they asked, with `extended`.
pub fn to_c(event: Event, extended: bool) -> Option<types::Event> {
    let (event, param) = match event {
        Event::Error(Fault::Hdmv) => (1, 1),
        Event::Error(Fault::Bdj) => (1, 2),
        Event::ReadError => (2, 0),
        Event::Encrypted => (3, 0),
        Event::Angle(n) => (4, n),
        Event::Title(n) => (5, n),
        Event::Playlist(n) => (6, n),
        Event::PlayItem(n) => (7, n),
        Event::Chapter(n) => (8, n),
        Event::PlayMark(n) => (9, n),
        Event::EndOfTitle => (10, 0),
        Event::AudioStream(n) => (11, n),
        Event::InteractiveStream(n) => (12, n),
        Event::SubtitleStream(n) => (13, n),
        Event::SecondaryAudioStream(n) => (15, n),
        Event::SecondaryVideoStream(n) => (16, n),
        Event::ShowSubtitles(on) => (17, on.into()),
        Event::ShowSecondaryAudio(on) => (19, on.into()),
        Event::ShowSecondaryVideo(on) => (20, on.into()),
        Event::SecondaryVideoSize(n) => (21, n),
        Event::PlaylistStop => (22, 0),
        Event::Discontinuity { clip_time } => (23, clip_time),
        Event::Seek(time) => (24, time),
        Event::Pause(on) => (25, on.into()),
        Event::StillTime(seconds) => (26, seconds),
        Event::SoundEffect(n) => (27, n.into()),
        Event::Idle { prepared } => (28, prepared.into()),
        Event::Popup(available) => (29, available.into()),
        Event::Menu(open) => (30, open.into()),
        Event::Stereoscopic(on) => (31, on.into()),
        Event::KeyInterest(keys) => (32, keys),
        Event::UserOperations(mask) => (33, mask),
        Event::VideoWindow(_) if extended => (VIDEO_WINDOW, 0),
        Event::VideoWindow(_) | Event::Timestamps { .. } => return None,
    };
    Some(types::Event { event, param })
}

#[no_mangle]
pub extern "C" fn bd_event_name(event: u32) -> *const c_char {
    NAMES.get(event as usize).map_or(std::ptr::null(), |name| name.as_ptr())
}

#[cfg(test)]
mod tests {
    use bodyjar::VideoWindow;

    use super::*;

    #[test]
    fn event_numbers_match_their_names() {
        let cases = [
            (Event::PlayMark(3), "PLAYMARK", 3),
            (Event::ShowSubtitles(true), "PG_TEXTST", 1),
            (Event::SecondaryVideoSize(15), "SECONDARY_VIDEO_SIZE", 15),
            (Event::Pause(true), "STILL", 1),
            (Event::StillTime(5), "STILL_TIME", 5),
            (Event::UserOperations(9), "UO_MASK_CHANGED", 9),
        ];
        for (event, name, param) in cases {
            let c = to_c(event, false).unwrap();
            assert_eq!((NAMES[c.event as usize].to_str().unwrap(), c.param), (name, param));
        }
        assert_eq!(to_c(Event::Timestamps { pts_offset: 0, reset: true }, true), None);
        let window = Event::VideoWindow(VideoWindow::default());
        assert_eq!(to_c(window, false), None);
        assert_eq!(to_c(window, true), Some(types::Event { event: VIDEO_WINDOW, param: 0 }));
        assert!(bd_event_name(34).is_null());
    }
}
