//! The page before the menu, where all but the highlight is part of the film.

use std::time::{Duration, Instant};

use bodyjar::PointerStatus;

use super::visit::{language_page, Visit, REAL_TIME};

/// Points with no language near them.
pub const NOWHERE: [(u32, u32); 7] = [(1090, 962), (960, 1000), (330, 500), (1500, 200), (1700, 640), (200, 160), (1090, 962)];

/// Taps where no language is, and says so if the highlight is not where it was afterwards.
pub fn tap_nowhere(visit: &mut Visit, (x, y): (u32, u32)) -> Result<Duration, String> {
    let before = visit.host.screen.picture();
    let begun = Instant::now();
    let status = visit.tap(x, y);
    let took = begun.elapsed();
    visit.settle(Duration::from_millis(700));
    let is_kept = !matches!(status, PointerStatus::Selected(_)) && visit.host.screen.picture() == before;
    is_kept.then_some(took).ok_or_else(|| format!("{x},{y} of the languages: {status:?} in {took:?}, and the highlight moved"))
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn a_tap_on_nothing_leaves_the_highlight_where_it_was() {
    for burst in [1, 40] {
        let mut visit = language_page();
        (visit.host.rests, visit.host.burst) = (REAL_TIME, burst);
        for at in NOWHERE {
            let took = tap_nowhere(&mut visit, at).unwrap_or_else(|e| panic!("{e}"));
            assert!(took < Duration::from_millis(2500), "{at:?}: {took:?}");
        }
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn any_language_is_chosen_by_a_tap() {
    let mut misses = Vec::new();
    for (x, y) in [(682, 384), (600, 450), (1238, 318), (1150, 576), (1290, 694), (960, 766)] {
        let status = language_page().tap(x, y);
        if !matches!(status, PointerStatus::Selected(r) if r.x0 <= x as i32 && x as i32 <= r.x1 && r.y0 <= y as i32 && y as i32 <= r.y1) {
            misses.push(format!("{x},{y}: {status:?}"));
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
