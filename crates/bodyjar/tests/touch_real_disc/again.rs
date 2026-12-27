//! Taps on the item of the bar whose page is open already.

use std::time::{Duration, Instant};

use bodyjar::PointerStatus;

use super::tour::{place, Item, Page, Tour};
use super::visit::tapped_menu;

/// Items that may be missed of a hundred, as long as nothing else is selected.
const MISSES: usize = 5;
/// How long such a tap may take.
const LIMIT: Duration = Duration::from_millis(1500);

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn the_item_of_the_open_page_opens_it_again() {
    let bar = [Page::Settings, Page::Scenes, Page::Extras];
    let mut tour = Tour::new(tapped_menu(), Default::default());
    let (mut taps, mut misses) = (0, Vec::new());
    for (dx, dy) in [(0, 0), (-32, 12), (25, -14)] {
        for before in bar {
            for page in bar {
                for between in [None, Some(Item::Nothing), Some(Item::Tab(1)), Some(Item::Audio(3))] {
                    let is_there = match between {
                        Some(Item::Tab(_)) => page == Page::Scenes,
                        Some(Item::Audio(_)) => page == Page::Settings,
                        _ => true,
                    };
                    if !is_there {
                        continue;
                    }
                    for item in [Some(Item::Open(before)), Some(Item::Open(page)), between].into_iter().flatten() {
                        let (x, y) = place(item);
                        tour.visit.tap(x, y);
                        tour.rest();
                    }
                    let (x, y) = place(Item::Open(page));
                    let began = Instant::now();
                    let status = tour.visit.tap(x.saturating_add_signed(dx), y.saturating_add_signed(dy));
                    let took = began.elapsed();
                    tour.rest();
                    taps += 1;
                    if !matches!(status, PointerStatus::Selected(_)) || tour.page() != page || took > LIMIT {
                        misses.push(format!("{page:?} after {before:?} and {between:?}: {status:?} in {took:?}, {:?} is open", tour.page()));
                    }
                }
            }
        }
    }
    println!("{} of {taps} taps missed\n{}", misses.len(), misses.join("\n"));
    assert!(misses.len() * 100 <= taps * MISSES);
}
