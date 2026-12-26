//! Menus and subtitles follow what the host has on screen.

mod common;

use std::time::Duration;

use bodyjar::{Event, Key, KeyAction, Plane};
use common::{disc_image, Host};

const LATE: Duration = Duration::from_secs(2);

fn seconds(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds)
}

fn film_time(host: &Host) -> f64 {
    host.player.shown_time().0 as f64 / 45_000.0
}

/// The first subtitle of `hdmv-popup` is up from 1 to 4 seconds.
#[test]
#[ignore = "needs the built test discs"]
fn a_subtitle_waits_for_late_paused_and_stalled_video() {
    let mut host = Host::open(&disc_image("hdmv-popup"), LATE);
    host.player.play().unwrap();
    assert!(host.run_until(seconds(5.0), |e| *e == Event::Playlist(0)));
    // The disc turns subtitles in the language of the sound off.
    host.player.select_subtitle(1, true).unwrap();
    host.run(LATE + seconds(0.5));
    assert!(!host.screen.shows(Plane::Subtitles), "early at {}", film_time(&host));
    host.run(seconds(1.2));
    assert!(host.screen.shows(Plane::Subtitles), "missing at {}", film_time(&host));
    for paused in [true, false] {
        host.player.set_paused(paused);
        host.video.freeze();
        host.run(seconds(4.0));
        assert!(host.screen.shows(Plane::Subtitles), "gone at {}, paused {paused}", film_time(&host));
        host.video.thaw();
    }
    host.run(seconds(3.0));
    assert!(!host.screen.shows(Plane::Subtitles), "still there at {}", film_time(&host));
}

#[test]
#[ignore = "needs the built test discs"]
fn a_film_left_for_the_menu_resumes_where_it_was_on_screen() {
    let mut host = Host::open(&disc_image("hdmv-popup"), Duration::ZERO);
    host.player.play().unwrap();
    assert!(host.run_until(seconds(5.0), |e| *e == Event::Playlist(0)));
    host.run(seconds(4.0));
    let left_at = film_time(&host);
    host.player.menu_call().unwrap();
    assert!(host.run_until(seconds(5.0), |e| *e == Event::Playlist(1)));
    host.run(seconds(1.5));
    host.player.key(Key::ENTER, KeyAction::Click).unwrap();
    assert!(host.run_until(seconds(5.0), |e| *e == Event::Playlist(0)));
    host.run(seconds(0.5));
    let back_at = film_time(&host);
    assert!((left_at - 1.0..left_at + 2.0).contains(&back_at), "left at {left_at}, back at {back_at}");
}

#[test]
#[ignore = "needs the built test discs"]
fn apps_do_not_hold_up_reading() {
    for disc in ["bdj-media", "bdj-threads", "bdj-titles"] {
        let mut host = Host::open(&disc_image(disc), Duration::ZERO);
        host.player.play().unwrap();
        host.run(seconds(6.0));
        assert!(host.slowest_read < seconds(0.25), "{disc}: a read took {:?}", host.slowest_read);
    }
}
