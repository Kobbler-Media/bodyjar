//! The menu that pops up over the film, with its highlight on the scene that is playing.

use std::time::{Duration, Instant};

use bodyjar::{Event, Key, KeyAction, PointerStatus};

use super::tour::{place, Item, FILM};
use super::visit::{tapped_menu, Visit};

/// Items that may be missed of a hundred, as long as nothing else is selected.
const MISSES: usize = 5;
const SCENES: (u32, u32) = (1180, 964);
const SETTINGS: (u32, u32) = (760, 964);

fn tap(visit: &mut Visit, (x, y): (u32, u32), misses: &mut Vec<String>) {
    let began = Instant::now();
    let status = visit.tap(x, y);
    let is_hit = matches!(status, PointerStatus::Selected(r) if r.x0 <= x as i32 && x as i32 <= r.x1 && r.y0 <= y as i32 && y as i32 <= r.y1);
    assert!(is_hit || !matches!(status, PointerStatus::Selected(_)), "{x},{y}: {status:?}");
    if !is_hit {
        misses.push(format!("{x},{y}: {status:?} after {:?}", began.elapsed()));
    }
    visit.settle(Duration::from_millis(500));
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn scenes_are_chosen_over_the_film() {
    let mut visit = tapped_menu();
    let (x, y) = place(Item::Play);
    visit.tap(x, y);
    let until = Instant::now() + Duration::from_secs(30);
    while !visit.host.take_events().iter().any(|e| matches!(e, Event::Playlist(FILM))) {
        assert!(Instant::now() < until, "the film does not start");
        visit.host.run(Duration::from_millis(100));
    }
    // About as fast as it plays: the menu goes away by the time of the film.
    visit.host.rests = Duration::from_millis(18);
    let mut misses = Vec::new();
    let mut taps = 0;
    for n in [4, 2, 5, 1, 3, 3, 1, 5] {
        for on_page in [&[Item::Chapter(n)][..], &[Item::Tab(2), Item::Chapter(12)], &[Item::Tab(1), Item::Chapter(5 + n)]] {
            visit.host.run(Duration::from_secs(1));
            visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
            visit.settle(Duration::from_millis(500));
            for at in std::iter::once(SCENES).chain(on_page.iter().map(|item| place(*item))).chain([SCENES]) {
                tap(&mut visit, at, &mut misses);
                taps += 1;
            }
            visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
        }
    }
    visit.host.run(Duration::from_secs(1));
    visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
    visit.settle(Duration::from_millis(500));
    tap(&mut visit, SETTINGS, &mut misses);
    println!("{} of {} taps missed\n{}", misses.len(), taps + 1, misses.join("\n"));
    assert!(misses.len() * 100 <= taps * MISSES);
}
