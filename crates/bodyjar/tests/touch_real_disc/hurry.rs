//! Taps that come before the one ahead of them is dealt with, as an impatient finger makes them.

use std::time::Duration;

use bodyjar::{PointerKind, PointerStatus};

use super::tour::{place, Item, Page, Tour};
use super::visit::tapped_menu;

/// Items that may be missed of a hundred, as long as nothing else is selected.
const MISSES: usize = 5;

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_second_of_two_taps_is_the_one_that_counts() {
    let bar = [Page::Settings, Page::Scenes, Page::Extras];
    let mut tour = Tour::new(tapped_menu(), Default::default());
    let (mut pairs, mut misses) = (0, Vec::new());
    for after in [0, 20, 60, 120, 200, 300, 450, 700, 1000] {
        for (first, second) in [(0, 1), (1, 2), (2, 0), (0, 2), (2, 1), (1, 0)] {
            tour.close();
            let begin = bar[(first + second) % 3];
            tour.tap_on(Item::Open(begin));
            let (from, to) = (place(Item::Open(bar[first])), place(Item::Open(bar[second])));
            tour.visit.host.player.pointer_event(PointerKind::Tap, from.0, from.1).expect("a BD-J title");
            tour.visit.host.run(Duration::from_millis(after));
            let status = tour.visit.tap(to.0, to.1);
            tour.rest();
            pairs += 1;
            let page = tour.page();
            if page != bar[second] {
                misses.push(format!("{:?} then {:?} after {after} ms from {begin:?}: {status:?}, {page:?} is open", bar[first], bar[second]));
            }
            assert!(!matches!(status, PointerStatus::Pending));
        }
    }
    println!("{} of {pairs} pairs missed\n{}", misses.len(), misses.join("\n"));
    assert!(misses.len() * 100 <= pairs * MISSES);
}
