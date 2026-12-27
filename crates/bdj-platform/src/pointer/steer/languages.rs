//! A page that asks for a language: the languages are part of the film, and only the highlight is drawn.

use super::sim::{Item, Layout, Sim, Style, HEIGHT, WIDTH};
use super::tests::middle;
use super::{Outcome, Steering};
use crate::awt2d::geom::Rect;

const ROWS: i32 = 7;
/// The keys it takes at most to look around once and go back.
const KEYS: usize = 30;

/// Two columns, and one more language in the middle below them.
fn languages(latency: u64, stalls: u64) -> Layout {
    let place = |row, x| Item { rect: Rect::xywh(x, 146 + 32 * row, 254, 24), row, enabled: true };
    let columns = (0..ROWS).flat_map(|row| [place(row, 210), place(row, 488)]);
    let items = columns.chain([place(ROWS, 352)]).collect();
    Layout { wraps: true, latency, stalls, ..Layout::new(items, Style::Film) }
}

fn paces() -> impl Iterator<Item = (u64, u64)> {
    [5, 60, 150, 400].into_iter().flat_map(|latency| [0, 60, 300].map(|stalls| (latency, stalls)))
}

#[test]
fn a_tap_on_nothing_soon_ends_where_it_began() {
    for (latency, stalls) in paces() {
        for start in [0, 4, 13, 14] {
            let mut sim = Sim::new(languages(latency, stalls), start);
            let mut steering = Steering::new(WIDTH, HEIGHT);
            for at in [(545, 481), (480, 500), (100, 250), (750, 100), (900, 300), (545, 481)] {
                let (began, keys) = (sim.now, sim.keys);
                let outcome = steering.tap(&mut sim, at);
                let about = format!("{latency} {stalls} from {start}, {at:?}: {outcome:?} in {} ms", sim.now - began);
                sim.rest();
                assert!(!matches!(outcome, Ok(Outcome::Selected(_))) && sim.activated.is_empty(), "{about}");
                assert_eq!(sim.selected, start, "{about}");
                assert!(sim.keys - keys <= KEYS, "{about}, {} keys", sim.keys - keys);
            }
        }
    }
}

#[test]
fn every_language_is_found() {
    for (latency, stalls) in paces() {
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for n in 0..15 {
            let item = n * 7 % 15;
            let mut sim = Sim::new(languages(latency, stalls), 3);
            let at = middle(sim.layout.items[item].rect);
            let outcome = steering.tap(&mut sim, at);
            assert_eq!(sim.activated, [item], "{latency} {stalls}, {item}: {outcome:?}");
        }
    }
}

#[test]
fn a_tap_without_time_ends_where_it_began() {
    for after in (0..2000).step_by(90) {
        for (item, start) in [(14, 0), (13, 2), (1, 12)] {
            let mut sim = Sim::new(languages(150, 0), start);
            sim.late_at = Some(sim.now + after);
            sim.cancel_at = Some(sim.now + after + 2500);
            let at = middle(sim.layout.items[item].rect);
            let outcome = Steering::new(WIDTH, HEIGHT).tap(&mut sim, at);
            if !matches!(outcome, Ok(Outcome::Selected(_))) {
                assert_eq!((outcome, sim.selected), (Ok(Outcome::TooSlow), start), "{after} {item}");
            }
        }
    }
}
