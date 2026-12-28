//! Taps on the heads of arrows at the ends of a row, which no key lights.

use super::sim::{HEIGHT, WIDTH};
use super::slides::At::{self, Bar, Scene, Tab};
use super::slides::{Slides, EACH, SCENES, TABS};
use super::tests::{in_parallel, middle};
use super::{Key, Outcome, Steering};

#[derive(Clone, Copy, Debug)]
enum Aim {
    Item(At),
    Head(Key),
    /// So far from the middle of a head, towards the scenes and down.
    Near(Key, i32, i32),
}
use Aim::{Head, Item, Near};

const BACK: Aim = Head(Key::Left);
const ON: Aim = Head(Key::Right);

const WALKS: [&[Aim]; 7] = [
    &[BACK, BACK, BACK, BACK],
    &[ON, ON, ON, ON],
    &[BACK, ON, ON, BACK, Item(Bar(1)), Item(Bar(2)), ON],
    &[Item(Tab(1)), ON, BACK, BACK, BACK, ON, Item(Tab(2)), Item(Bar(1))],
    &[Item(Tab(1)), BACK, Item(Bar(1)), Item(Bar(2)), BACK, Item(Bar(3))],
    &[Item(Tab(2)), ON, Item(Scene(3)), ON, Item(Scene(1)), BACK, Item(Tab(1)), BACK],
    &[Item(Tab(2)), BACK, Item(Tab(0)), BACK, Item(Scene(4)), Item(Bar(0))],
];

/// Taps one after another: how many heads, how many of them turned nothing, and how long the longest took.
fn walk(takes: u64, walk: &[Aim]) -> (usize, usize, u64) {
    let mut sim = Slides::new(Bar(0), takes).with_heads();
    let mut steering = Steering::new(WIDTH, HEIGHT);
    let (mut heads, mut misses, mut longest) = (0, 0, 0);
    for (n, aim) in [Item(Bar(2))].iter().chain(walk).copied().enumerate() {
        // Scenes are counted from the first that is shown.
        let aim = if let Item(Scene(i)) = aim { Item(Scene((sim.shown * EACH + i).min(SCENES - 1))) } else { aim };
        let (at, shown, began) = (sim.at, sim.shown, sim.now);
        let place = match aim {
            Item(item) => sim.place(item),
            Head(key) | Near(key, ..) => Slides::head(key),
        };
        let (x, y) = middle(place);
        let at_point = match aim {
            Near(Key::Left, dx, dy) => (x + dx, y + dy),
            Near(_, dx, dy) => (x - dx, y + dy),
            _ => (x, y),
        };
        let outcome = steering.tap(&mut sim, at_point);
        let took = sim.now - began;
        sim.rest();
        let chosen = std::mem::take(&mut sim.chosen);
        let about = format!("{takes} ms, {walk:?}: tap {n} from {at:?}, {took} ms: {outcome:?}, {chosen:?} chosen");
        match aim {
            Item(item) => assert_eq!(chosen, [item], "{about}"),
            Head(key) | Near(key, ..) => {
                let next = (shown + if key == Key::Left { TABS - 1 } else { 1 }) % TABS;
                let is_turned = outcome == Ok(Outcome::Turned);
                assert!(chosen.is_empty(), "{about}");
                assert_eq!(sim.shown, if is_turned { next } else { shown }, "{about}");
                heads += 1;
                misses += usize::from(!is_turned);
                longest = longest.max(took);
            }
        }
    }
    (heads, misses, longest)
}

fn assert_turned(walks: &[&[Aim]]) {
    let cases: Vec<_> = [0, 300, 700].into_iter().flat_map(|takes| walks.iter().map(move |w| (takes, *w))).collect();
    let done = in_parallel(cases.len(), |i| walk(cases[i].0, cases[i].1));
    let (heads, misses) = done.iter().fold((0, 0), |(h, m), d| (h + d.0, m + d.1));
    let longest = done.iter().map(|d| d.2).max().unwrap_or(0);
    println!("{misses} of {heads} turned nothing, {longest} ms at most");
    assert!(misses * 20 <= heads, "{misses} of {heads}");
    assert!(longest < 4500, "{longest} ms");
}

#[test]
fn the_head_of_an_arrow_turns_the_row() {
    assert_turned(&WALKS);
}

#[test]
fn a_finger_that_lands_beside_a_head_turns_the_row() {
    const L: Key = Key::Left;
    const R: Key = Key::Right;
    assert_turned(&[
        &[Near(R, 12, 24), Near(R, 13, 0), Near(R, 12, -22), Near(L, 12, 24)],
        &[Near(L, 13, 0), Near(L, 12, -22), Near(R, 13, 0), Item(Bar(1))],
        &[Item(Tab(2)), Near(R, 13, 0), Near(R, -8, 20), Item(Bar(2)), Near(L, 12, 24)],
        &[Item(Tab(1)), Near(R, 13, 0), Item(Scene(1)), Near(R, 13, 0), Near(R, 12, 24)],
    ]);
}

#[test]
fn a_scene_beside_a_head_is_selected_up_to_its_edge() {
    let mut sim = Slides::new(Bar(0), 300).with_heads();
    let mut steering = Steering::new(WIDTH, HEIGHT);
    let bar = middle(sim.place(Bar(2)));
    for (n, x) in [(4, 866), (0, 94), (4, 869)] {
        assert!(matches!(steering.tap(&mut sim, bar), Ok(Outcome::Selected(_))));
        sim.rest();
        let outcome = steering.tap(&mut sim, (x, 330));
        assert!(matches!(outcome, Ok(Outcome::Selected(_))), "{x}: {outcome:?}");
        sim.rest();
        assert_eq!(std::mem::take(&mut sim.chosen), [Bar(2), Scene(n)], "{x}");
    }
}

#[test]
fn what_a_page_was_opened_from_is_known_after_learning_anew() {
    let mut sim = Slides::new(Bar(0), 300).with_heads();
    let mut steering = Steering::new(WIDTH, HEIGHT);
    for item in [Bar(2), Tab(1)] {
        let at = middle(sim.place(item));
        assert!(matches!(steering.tap(&mut sim, at), Ok(Outcome::Selected(_))));
        sim.rest();
    }
    steering.learn_anew();
    let (at, began) = (middle(sim.place(Bar(1))), sim.now);
    assert!(matches!(steering.tap(&mut sim, at), Ok(Outcome::Selected(_))));
    assert_eq!(sim.chosen, [Bar(2), Tab(1), Bar(1)]);
    assert_eq!(sim.closed, 0, "looked for with arrows, {} ms", sim.now - began);
}
