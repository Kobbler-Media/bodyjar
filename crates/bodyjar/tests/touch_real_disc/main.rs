//! Taps on the menus of a real disc.
//!
//! `cargo test --release -p bodyjar --test touch_real_disc -- --ignored --nocapture --test-threads=1`

#[path = "../../../../tests/disc_image.rs"]
mod disc_image;
mod film;
mod again;
mod hurry;
mod language;
mod mixed;
mod orders;
#[path = "../common/screen.rs"]
mod screen;
mod scenes;
mod tour;
mod visit;

use std::time::Duration;

use bodyjar::{Key, KeyAction, PointerStatus};
use visit::{menu, tapped_menu};

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_main_menu_reacts_to_taps() {
    let mut visit = menu();
    // As the C interface does it.
    visit.host.player.pointer_move(745, 964);
    visit.host.player.key(Key::POINTER_ACTIVATE, KeyAction::Click).expect("click");
    visit.host.run(Duration::from_secs(3));
    visit.settle(Duration::from_secs(1));
    visit.save("settings");
    visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
    visit.settle(Duration::from_secs(1));
    visit.save("closed");
    for (name, x) in [("scenes", 1139), ("extras", 1510)] {
        let status = visit.tap(x, 964);
        visit.settle(Duration::from_secs(1));
        visit.save(name);
        assert!(matches!(status, PointerStatus::Selected(r) if r.x0 <= x as i32 && x as i32 <= r.x1), "{name}");
        visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
        visit.settle(Duration::from_secs(1));
        println!("{:?}", visit.host.player.pointer_targets());
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_bar_works_while_settings_are_open() {
    for (name, x) in [("scenes", 1139), ("extras", 1510), ("play", 381)] {
        let mut visit = menu();
        for x in [745, x] {
            let status = visit.tap(x, 964);
            visit.host.run(Duration::from_secs(1));
            visit.save(&format!("settings-then-{name}"));
            assert!(matches!(status, PointerStatus::Selected(r) if r.x0 <= x as i32 && x as i32 <= r.x1), "{name}");
        }
        let is_film = |e: &bodyjar::Event| matches!(e, bodyjar::Event::Playlist(101));
        assert_eq!(visit.host.take_events().iter().any(is_film), name == "play", "{name}");
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_bar_works_at_any_height_after_a_tap_on_the_language() {
    for y in [950, 961, 963, 974] {
        let mut visit = tapped_menu();
        for x in [745, 1510, 745, 1139] {
            let status = visit.tap(x, y);
            visit.host.run(Duration::from_secs(1));
            let is_hit = matches!(status, PointerStatus::Selected(r) if r.x0 <= x as i32 && x as i32 <= r.x1);
            assert!(is_hit, "{x},{y}: {status:?}");
        }
    }
}
