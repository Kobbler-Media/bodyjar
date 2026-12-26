//! A visit to the menus of a real disc: languages, main menu, film.
//!
//! `cargo test --release -p bodyjar --test real_disc -- --ignored --nocapture`

mod common;
#[path = "../../../tests/disc_image.rs"]
mod disc_image;

use std::time::{Duration, Instant};

use bodyjar::{Event, Key, KeyAction, Plane};
use common::screen::Picture;
use common::Host;
use disc_image::disc_image;

/// There may be logos before a menu, played in real time.
const PATIENCE: Duration = Duration::from_secs(90);
const QUIET: Duration = Duration::from_millis(1500);
const STEP: Duration = Duration::from_millis(50);
const FILM: u32 = 800;

/// Plays on until a menu shows and has stopped changing.
fn page(host: &mut Host) -> Picture {
    let deadline = Instant::now() + PATIENCE;
    let mut changed = Instant::now();
    while changed.elapsed() < QUIET || !host.screen.shows(Plane::Java) {
        assert!(Instant::now() < deadline, "no menu; printed {:#?}", host.printed());
        host.run(STEP);
        if host.screen.take_changes() > 0 {
            changed = Instant::now();
        }
    }
    host.screen.picture()
}

fn page_after(host: &mut Host, key: Key) -> Picture {
    let pressed = Instant::now();
    host.screen.take_changes();
    host.player.key(key, KeyAction::Click).unwrap();
    while host.screen.take_changes() == 0 {
        assert!(pressed.elapsed() < Duration::from_secs(10), "no reaction to {key:?}");
        host.run(Duration::from_millis(1));
    }
    println!("{key:?}: something new after {:?}", pressed.elapsed());
    page(host)
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_menus_navigate_and_start_the_film() {
    let disc = disc_image();
    let begun = Instant::now();
    let mut host = Host::open(&disc, Duration::ZERO);
    println!("open after {:?}", begun.elapsed());
    host.player.play().unwrap();
    while host.video.is_drained() {
        host.run(Duration::from_millis(1));
    }
    println!("video after {:?}", begun.elapsed());
    page(&mut host);
    println!("languages after {:?}", begun.elapsed());

    host.player.key(Key::ENTER, KeyAction::Click).unwrap();
    assert!(host.run_until(PATIENCE, |e| *e == Event::Menu(false)), "the languages stay");
    let menu = page(&mut host);

    let settings = page_after(&mut host, Key::RIGHT);
    let settings_page = page_after(&mut host, Key::ENTER);
    assert!(settings != settings_page && settings != menu);
    assert!(page_after(&mut host, Key::POPUP) == settings, "closing the settings");
    let scenes = page_after(&mut host, Key::RIGHT);
    assert!(page_after(&mut host, Key::ENTER) != scenes);
    assert!(page_after(&mut host, Key::POPUP) == scenes, "closing the scenes");
    page_after(&mut host, Key::RIGHT);
    assert!(page_after(&mut host, Key::LEFT) == scenes, "back from the extras");
    assert!(page_after(&mut host, Key::LEFT) == settings, "back from the scenes");
    assert!(page_after(&mut host, Key::LEFT) == menu, "back from the settings");

    host.take_events();
    host.player.key(Key::ENTER, KeyAction::Click).unwrap();
    let film = host.run_until(PATIENCE, |e| *e == Event::Playlist(FILM));
    let events = host.take_events();
    let played: Vec<_> = events.iter().filter(|e| matches!(e, Event::Playlist(_))).collect();
    assert!(film, "played only {played:?}");

    let closing = Instant::now();
    host.player.close();
    println!("closed in {:?}", closing.elapsed());
    assert!(closing.elapsed() < Duration::from_secs(2));
}
