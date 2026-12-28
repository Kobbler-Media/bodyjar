//! Taps after one another, and after keys of a remote, that went wrong once.

use std::time::{Duration, Instant};

use bodyjar::{Event, Key, KeyAction, PointerStatus};

use super::tour::{place, Item, Page, Tour, FILM};
use super::visit::{tapped_menu, REAL_TIME};

const SETTINGS_OVER_FILM: (u32, u32) = (856, 975);
const SCENES_OVER_FILM: (u32, u32) = (1155, 952);
const HOME: (u32, u32) = (1584, 975);

/// A menu that goes by real time, read as much at once.
fn begin(burst: u32) -> Tour {
    let mut visit = tapped_menu();
    (visit.host.rests, visit.host.burst) = (REAL_TIME, burst);
    Tour::new(visit, Default::default())
}

fn key(tour: &mut Tour, key: Key) {
    tour.visit.host.player.key(key, KeyAction::Click).expect("key");
    tour.rest();
}

fn tap(tour: &mut Tour, (x, y): (u32, u32), page: Page) -> Duration {
    let begun = Instant::now();
    let status = tour.visit.tap(x, y);
    let took = begun.elapsed();
    tour.rest();
    assert!(matches!(status, PointerStatus::Selected(_)), "{x},{y}: {status:?}, then {:?}", tour.page());
    assert_eq!(tour.page(), page, "{x},{y}: {status:?}");
    took
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn a_page_closed_with_a_remote_opens_again_by_a_tap() {
    for burst in [1, 40] {
        let mut tour = begin(burst);
        [Key::RIGHT, Key::RIGHT, Key::ENTER].into_iter().for_each(|k| key(&mut tour, k));
        for _ in 0..2 {
            tap(&mut tour, (1630, 639), Page::Bookmarks);
            key(&mut tour, Key::DOWN);
            let took = tap(&mut tour, (1103, 941), Page::Scenes);
            assert!(took < Duration::from_secs(2), "{took:?}");
        }
        tap(&mut tour, (1683, 626), Page::Bookmarks);
        let took = tap(&mut tour, (1558, 642), Page::Scenes);
        assert!(took < Duration::from_secs(2), "{took:?}");
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn home_is_found_from_the_scenes_over_the_film() {
    for burst in [1, 40] {
        let mut tour = begin(burst);
        for _ in 0..2 {
            tap(&mut tour, place(Item::Open(Page::Scenes)), Page::Scenes);
            let (x, y) = place(Item::Chapter(4));
            assert!(matches!(tour.visit.tap(x, y), PointerStatus::Selected(_)));
            let until = Instant::now() + Duration::from_secs(60);
            while !tour.visit.host.take_events().contains(&Event::Playlist(FILM)) {
                assert!(Instant::now() < until, "the film does not start");
                tour.visit.host.run(Duration::from_millis(100));
            }
            tour.visit.host.run(Duration::from_secs(4));
            key(&mut tour, Key::POPUP);
            tap(&mut tour, SETTINGS_OVER_FILM, Page::Settings);
            tap(&mut tour, SCENES_OVER_FILM, Page::Scenes);
            tour.visit.host.take_events();
            tap(&mut tour, HOME, Page::Bar);
            let events = tour.visit.host.take_events();
            assert!(events.contains(&Event::Playlist(super::tour::MENU)), "{events:?}");
        }
    }
}

/// Where fingers landed that meant the head of an arrow: so far towards the scenes, and down.
const FINGERS: [(i32, i32); 4] = [(0, 0), (21, 27), (25, 3), (23, -23)];

/// Tap the head of an arrow, or beside it, and tell what the first scene looks like then.
fn turn(tour: &mut Tour, is_next: bool, (dx, dy): (i32, i32)) -> Vec<u8> {
    let (x, y) = place(Item::Head(is_next));
    let (x, y) = (x.saturating_add_signed(if is_next { -dx } else { dx }), y.saturating_add_signed(dy));
    let begun = Instant::now();
    let status = tour.visit.tap(x, y);
    let took = begun.elapsed();
    tour.rest();
    assert_eq!((status, tour.page()), (PointerStatus::Handled, Page::Scenes), "{x},{y}");
    assert!(took < Duration::from_secs(5), "{took:?}");
    tour.first_scene()
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_arrow_heads_beside_the_scenes_turn_them() {
    let orders = [(1, &[][..]), (40, &[]), (1, &[1]), (40, &[2, 0])];
    for (finger, (burst, tabs)) in FINGERS.into_iter().flat_map(|f| orders.map(|o| (f, o))) {
        let mut tour = begin(burst);
        tap(&mut tour, (1185, 968), Page::Scenes);
        for tab in tabs {
            tap(&mut tour, place(Item::Tab(*tab)), Page::Scenes);
        }
        let mut pages = vec![tour.first_scene()];
        (0..2).for_each(|_| pages.push(turn(&mut tour, true, finger)));
        assert!(pages[0] != pages[1] && pages[1] != pages[2] && pages[0] != pages[2]);
        for (n, is_next) in [(0, true), (2, false), (1, false), (0, false)] {
            assert!(turn(&mut tour, is_next, finger) == pages[n], "{n}, {finger:?}");
        }
        tap(&mut tour, (698, 983), Page::Settings);
        tap(&mut tour, (1185, 968), Page::Scenes);
        // It opens with the first five again.
        assert!(turn(&mut tour, false, finger) == pages[2 - *tabs.last().unwrap_or(&0) as usize]);
        tap(&mut tour, (1643, 630), Page::Bookmarks);
    }
}
