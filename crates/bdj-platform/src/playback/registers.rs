//! What applications may do with the player status registers, and what they hear of changes.

use crate::navigator::BdjEvent;

/// The register for messages to the application. A write to it feeds `bdplus.Status`.
pub const PSR_APP_MESSAGE: i32 = 102;

/// The user's preferences and the player's capabilities: age, audio to output mode, display to
/// profile, and text.
const SETTINGS: [std::ops::RangeInclusive<i32>; 4] = [13..=13, 15..=21, 23..=31, 48..=61];

/// Whether a PSR is a player setting that applications cannot change.
pub fn is_read_only(reg: i32) -> bool {
    SETTINGS.iter().any(|settings| settings.contains(&reg))
}

/// The event that a PSR write sends to applications. Stream and chapter registers send one only when
/// the value changed, the others on every write.
pub fn mapped_event(reg: i32, old: i32, new: i32) -> Option<(BdjEvent, i32)> {
    let changed = old != new;
    let event = match reg {
        1 if changed => BdjEvent::AudioStream,
        2 if changed => BdjEvent::Subtitle,
        3 => BdjEvent::Angle,
        5 if changed => BdjEvent::Chapter,
        6 => BdjEvent::Playlist,
        7 => BdjEvent::Playitem,
        8 => BdjEvent::Pts,
        14 if changed => BdjEvent::SecondaryStream,
        PSR_APP_MESSAGE => BdjEvent::Psr102,
        _ => return None,
    };
    Some((event, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_settings_are_read_only() {
        let settings: Vec<i32> = (0..128).filter(|reg| is_read_only(*reg)).collect();
        let expected: Vec<i32> = [13].into_iter().chain(15..=21).chain(23..=31).chain(48..=61).collect();
        assert_eq!(settings, expected);
    }

    #[test]
    fn writes_send_the_events_that_applications_listen_for() {
        assert_eq!(mapped_event(3, 1, 1), Some((BdjEvent::Angle, 1)));
        assert_eq!(mapped_event(6, 0, 800), Some((BdjEvent::Playlist, 800)));
        assert_eq!(mapped_event(7, 0, 2), Some((BdjEvent::Playitem, 2)));
        assert_eq!(mapped_event(8, 0, 1234), Some((BdjEvent::Pts, 1234)));
        assert_eq!(mapped_event(102, 0, 77), Some((BdjEvent::Psr102, 77)));
        assert_eq!(mapped_event(1, 0xff, 0xfe), Some((BdjEvent::AudioStream, 0xfe)));
        assert_eq!(mapped_event(1, 0xff, 0xff), None);
        assert_eq!(mapped_event(2, 0x0fff_0fff, 1), Some((BdjEvent::Subtitle, 1)));
        assert_eq!(mapped_event(5, 0xffff, 3), Some((BdjEvent::Chapter, 3)));
        assert_eq!(mapped_event(5, 3, 3), None);
        assert_eq!(mapped_event(14, 0xffff, 0x4000_0001), Some((BdjEvent::SecondaryStream, 0x4000_0001)));
        assert_eq!(mapped_event(0, 0, 1), None);
        assert_eq!(mapped_event(4, 0xffff, 7), None);
        assert_eq!(mapped_event(9, 0, 5), None);
        assert_eq!(mapped_event(103, 0, 42), None);
        assert_eq!(mapped_event(104, 0, 42), None);
    }
}