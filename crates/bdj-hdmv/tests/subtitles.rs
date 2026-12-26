//! Presentation Graphics streams against the plane they should produce.

use bdj_hdmv::pg::Subtitles;
use bdj_hdmv::Rect;

const WHITE: u32 = 0xffff_ffff;

fn segment(kind: u8, body: &[u8]) -> Vec<u8> {
    [&[kind], &(body.len() as u16).to_be_bytes()[..], body].concat()
}

/// A 1920x1080 composition of object 1 at `(x, y)` for each `(flags, x, y)`.
fn composition(state: u8, parts: &[(u8, u16, u16)]) -> Vec<u8> {
    let mut body = vec![0x07, 0x80, 0x04, 0x38, 0x10, 0, 1, state, 0, 0, parts.len() as u8];
    for (flags, x, y) in parts {
        body.extend([0, 1, 0, *flags]);
        body.extend(x.to_be_bytes());
        body.extend(y.to_be_bytes());
        if flags & 0x80 != 0 {
            body.extend([0, 1, 0, 0, 0, 1, 0, 1]);
        }
    }
    segment(0x16, &body)
}

/// Two pixels, white and transparent, over one line.
fn picture() -> Vec<u8> {
    let palette = segment(0x14, &[0, 0, 1, 235, 128, 128, 255]);
    let object = segment(0x15, &[0, 1, 0, 0xc0, 0, 0, 8, 0, 2, 0, 1, 1, 0xff, 0, 0]);
    [palette, object].concat()
}

fn feed(subtitles: &mut Subtitles, pts: i64, segments: &[Vec<u8>]) {
    let mut payload = segments.concat();
    payload.extend(segment(0x80, &[]));
    assert_eq!(subtitles.feed(&payload, pts), []);
}

fn pixel(subtitles: &Subtitles, x: usize, y: usize) -> u32 {
    subtitles.canvas().pixels().get(y * 1920 + x).copied().unwrap_or(0)
}

#[test]
fn a_subtitle_shows_from_its_pts_until_the_empty_composition() {
    let mut s = Subtitles::default();
    feed(&mut s, 1000, &[composition(0x80, &[(0, 100, 900)]), picture()]);
    feed(&mut s, 2000, &[composition(0, &[])]);
    s.tick(999, false);
    assert!(!s.is_visible());
    s.tick(1000, false);
    assert_eq!((pixel(&s, 100, 900), pixel(&s, 101, 900)), (WHITE, 0));
    assert_eq!(s.shown_pts(), 1000);
    s.take_dirty();
    s.tick(2000, false);
    assert!(!s.is_visible());
    assert_eq!(pixel(&s, 100, 900), 0);
    assert_eq!(s.take_dirty(), [Rect::new(100, 900, 2, 1)]);
}

#[test]
fn hidden_subtitles_still_show_their_forced_parts() {
    for (flags, hidden, shown) in [(0, false, true), (0, true, false), (0x40, true, true)] {
        let mut s = Subtitles::default();
        feed(&mut s, 0, &[composition(0x80, &[(flags, 10, 10)]), picture()]);
        s.tick(0, hidden);
        assert_eq!(s.is_visible(), shown, "flags {flags:02x}, hidden {hidden}");
    }
}

#[test]
fn a_crop_moves_its_corner_to_the_position() {
    let mut s = Subtitles::default();
    feed(&mut s, 0, &[composition(0x80, &[(0x80, 10, 10)]), picture()]);
    s.tick(0, false);
    assert_eq!(pixel(&s, 10, 10), 0, "the crop starts at the transparent pixel");
    assert_eq!(s.take_dirty().last(), Some(&Rect::new(0, 0, 1920, 1080)));
}

#[test]
fn later_compositions_reuse_the_epoch_and_a_reset_forgets_it() {
    let mut s = Subtitles::default();
    feed(&mut s, 0, &[composition(0x80, &[(0, 10, 10)]), picture()]);
    feed(&mut s, 10, &[composition(0, &[(0, 20, 20)])]);
    s.tick(10, false);
    assert_eq!((pixel(&s, 10, 10), pixel(&s, 20, 20)), (0, WHITE));
    s.reset();
    feed(&mut s, 20, &[composition(0, &[(0, 20, 20)])]);
    s.tick(20, false);
    assert!(!s.is_visible(), "the object is gone with its epoch");
}

#[test]
fn a_broken_segment_is_reported_and_the_next_one_works() {
    let mut s = Subtitles::default();
    assert_eq!(s.feed(&segment(0x16, &[1, 2]), 0).len(), 1);
    feed(&mut s, 0, &[composition(0x80, &[(0, 1, 1)]), picture()]);
    s.tick(0, false);
    assert!(s.is_visible());
}
