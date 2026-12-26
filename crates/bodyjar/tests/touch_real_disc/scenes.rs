//! The scenes page: twelve pictures, five at a time, that slide on when an arrow leaves the row,
//! under tabs that change colour with them.

use std::collections::HashMap;

use bodyjar::{Key, KeyAction};

use super::tour::{Item, Page, Tour};
use super::visit::{menu, tapped_menu};

/// Items that may be missed of a hundred, as long as nothing else is selected.
const MISSES: u32 = 5;

const STARTS: [&[Key]; 6] = [
    &[],
    &[Key::RIGHT],
    &[Key::RIGHT, Key::RIGHT, Key::RIGHT, Key::RIGHT, Key::RIGHT, Key::RIGHT],
    &[Key::LEFT],
    &[Key::UP],
    &[Key::UP, Key::RIGHT, Key::RIGHT],
];

/// Opens the page anew and highlights something on it.
fn begin(tour: &mut Tour, keys: &[Key]) {
    if tour.page() != Page::Bar {
        tour.visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
        tour.rest();
    }
    tour.tap_on(Item::Open(Page::Scenes));
    for key in keys {
        tour.visit.host.player.key(*key, KeyAction::Click).expect("key");
        tour.rest();
    }
    let shown = tour.first_scene();
    tour.tab = tour.scenes.iter().find(|(_, s)| **s == shown).map_or(0, |(tab, _)| *tab);
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn every_tab_and_scene_opens_from_any_highlight() {
    let mut scenes = HashMap::new();
    let (mut taps, mut misses) = (0, 0);
    // What was opened before decides which arrows are tried first.
    for (n, keys) in STARTS.into_iter().enumerate() {
        let mut tour = Tour::new(if n % 2 == 0 { tapped_menu() } else { menu() }, scenes);
        if n < 3 {
            tour.tap_on(Item::Open(Page::Settings));
        }
        for tab in [1, 2, 0] {
            begin(&mut tour, keys);
            tour.tap_on(Item::Tab(tab));
        }
        for place in 0..5 {
            begin(&mut tour, keys);
            let last = if tour.tab == 2 { 1 } else { 4 };
            tour.tap_on(Item::Chapter(tour.tab * 5 + 1 + place.min(last)));
        }
        taps += tour.taps;
        misses += tour.misses;
        scenes = tour.scenes;
    }
    println!("{misses} of {taps} taps missed");
    assert!(misses * 100 <= taps * MISSES, "{misses} of {taps} taps missed");
}
