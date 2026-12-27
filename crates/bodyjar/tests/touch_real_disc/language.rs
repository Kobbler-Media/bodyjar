//! The page before the menu, where all but the highlight is part of the film.

use bodyjar::PointerStatus;

use super::visit::language_page;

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
