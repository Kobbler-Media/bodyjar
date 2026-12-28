use std::sync::atomic::{AtomicUsize, Ordering};

use crate::awt2d::geom::Rect;

use super::nested::{Chosen, Nested};
use super::slides::{self, Slides, EACH, SCENES, TABS};
use super::sim::{EXPLANATION, Item, Layout, Motion, Sim, Style, HEIGHT, WIDTH};
use super::{Cancelled, Key, Outcome, Stage, Steering};

const STYLES: [Style; 8] = [
    Style::Colour,
    Style::Bar,
    Style::Pale,
    Style::Shaded,
    Style::Frame,
    Style::Marker,
    Style::Grow,
    Style::Pulse,
];

pub struct Rng(pub u32);

impl Rng {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as usize % n
    }
}

pub fn in_parallel<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mine = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed)).take_while(|i| *i < n);
        mine.map(&job).collect::<Vec<_>>()
    };
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        threads.into_iter().flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

pub fn middle(r: Rect) -> (i32, i32) {
    ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2)
}

/// Tap random items; every one must be selected, and nothing else.
fn tap_items(name: &str, layout: Layout, start: usize, taps: usize) -> Sim {
    let mut sim = Sim::new(layout, start);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    let mut rng = Rng(name.len() as u32 + start as u32);
    for n in 0..taps {
        let visible: Vec<usize> = (0..sim.layout.items.len())
            .filter(|i| sim.layout.items[*i].enabled && sim.place(*i).is_some())
            .collect();
        let item = visible[rng.below(visible.len())];
        let at = middle(sim.layout.label(sim.place(item).expect("visible")));
        let (from, began, keys) = (sim.selected, sim.now, sim.keys);
        let outcome = steering.tap(&mut sim, at).expect("not cancelled");
        let took = sim.now - began;
        assert_eq!(
            (sim.activated.as_slice(), matches!(outcome, Outcome::Selected(_))),
            (&[item][..], true),
            "{name}: tap {n} on {item} from {from}: {outcome:?} after {took} ms, {} keys",
            sim.keys - keys,
        );
        sim.activated.clear();
        sim.rest();
    }
    sim
}

fn bar(style: Style) -> Layout {
    Layout::grid(4, 1, (150, 34), (60, 0), style)
}

fn list(rows: i32, style: Style) -> Layout {
    Layout::grid(1, rows, (260, 30), (0, 12), style)
}

#[test]
fn every_way_to_highlight() {
    for style in STYLES {
        tap_items(&format!("bar {style:?}"), bar(style), 0, 8);
        tap_items(&format!("list {style:?}"), list(7, style), 3, 8);
        tap_items(&format!("grid {style:?}"), Layout::grid(4, 3, (150, 60), (30, 24), style), 5, 10);
    }
}

#[test]
fn labels_of_any_width_at_any_distance() {
    for style in [Style::Colour, Style::Bar, Style::Pale, Style::Shaded, Style::Frame] {
        for label in [20, 30, 55, 80, 100] {
            for space in [(8, 8), (22, 12), (47, 30), (70, 50)] {
                let layout = Layout { label, ..Layout::grid(4, 3, (150, 60), space, style) };
                tap_items(&format!("{style:?} {label}% {space:?}"), layout, 0, 6);
            }
        }
    }
}

#[test]
fn harder_menus() {
    for style in STYLES {
        let grid = Layout::grid(4, 3, (150, 60), (30, 24), style);
        let cases = [
            ("wraps", Layout { wraps: true, ..grid.clone() }),
            ("wrapping list", Layout { wraps: true, ..list(6, style) }),
            ("slow", Layout { latency: 180, ..grid.clone() }),
            ("two-stage", Layout { gap: 35, ..grid.clone() }),
            ("describes", Layout { describes: true, ..grid.clone() }),
            ("textured", Layout { textured: true, ..grid.clone() }),
            ("clock", Layout { motion: Motion::Clock, ..grid.clone() }),
            ("loop", Layout { motion: Motion::Loop, ..grid }),
        ];
        for (name, layout) in cases {
            tap_items(&format!("{name} {style:?}"), layout, 0, 8);
        }
    }
}

#[test]
fn lists_that_scroll() {
    for style in [Style::Colour, Style::Bar, Style::Frame, Style::Marker] {
        for fixed in [false, true] {
            let mut layout = Layout { window: Some(6), fixed, ..list(14, style) };
            for item in &mut layout.items {
                item.rect = item.rect.translate(0, 200);
            }
            tap_items(&format!("scroll {style:?} {fixed}"), layout, 0, 10);
        }
    }
}

#[test]
fn a_known_bar_is_quick() {
    let mut sim = Sim::new(bar(Style::Colour), 0);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    for (n, item) in [3, 0, 2, 3, 0].into_iter().enumerate() {
        let began = sim.now;
        let at = middle(sim.layout.items[item].rect);
        let outcome = steering.tap(&mut sim, at);
        assert_eq!(sim.activated.pop(), Some(item), "{outcome:?}");
        let took = sim.now - began;
        assert!(took < if n == 0 { 1000 } else { 300 }, "{took} ms to {item}");
        sim.rest();
    }
}

#[test]
fn disabled_items_and_empty_places_do_nothing() {
    for style in STYLES {
        let mut layout = list(6, style);
        layout.items[2].enabled = false;
        layout.items[4].enabled = false;
        let mut sim = Sim::new(layout, 0);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for (what, at) in [
            ("disabled 2", middle(sim.layout.items[2].rect)),
            ("disabled 4", middle(sim.layout.items[4].rect)),
            ("far right", (800, 400)),
            ("above", (150, 60)),
            ("disabled 2 again", middle(sim.layout.items[2].rect)),
        ] {
            let before = sim.selected;
            let outcome = steering.tap(&mut sim, at).expect("not cancelled");
            assert_eq!(outcome, Outcome::Nothing, "{style:?} {what}");
            assert!(sim.activated.is_empty(), "{style:?} {what}");
            assert_eq!(sim.selected, before, "{style:?} {what}: the highlight was not put back");
        }
    }
}

#[test]
fn a_busy_machine_changes_nothing() {
    // Pulsing and stalling at once cannot be told from an animation, so that is left out.
    for style in STYLES.into_iter().filter(|s| *s != Style::Pulse) {
        for stalls in [60, 300, 900] {
            let grid = Layout { stalls, latency: 150, ..Layout::grid(4, 3, (150, 60), (30, 24), style) };
            tap_items(&format!("grid {style:?} {stalls}"), grid, 0, 10);
            tap_items(&format!("list {style:?} {stalls}"), Layout { stalls, ..list(9, style) }, 4, 10);
        }
    }
}

#[test]
fn what_explains_an_item_is_not_the_item() {
    for style in STYLES {
        let layout = Layout { explains: true, wraps: true, ..Layout::grid(3, 8, (200, 24), (80, 6), style) };
        let mut sim = Sim::new(layout, 0);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for item in [0, 7, 0, 14, 2, 0] {
            let at = middle(sim.layout.items[item].rect);
            let outcome = steering.tap(&mut sim, at);
            assert_eq!(std::mem::take(&mut sim.activated), [item], "{style:?}: {outcome:?}");
            sim.rest();
            let outcome = steering.tap(&mut sim, middle(EXPLANATION));
            assert!(!matches!(outcome, Ok(Outcome::Selected(_))) && sim.activated.is_empty(), "{style:?} after {item}");
            sim.rest();
        }
    }
}

#[test]
fn the_bar_below_an_open_page_still_works() {
    for (menu, mut sim) in [Nested::new(true), Nested::new(false), Nested::slight()].into_iter().enumerate() {
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for (n, bar) in [1, 2, 3, 0, 1, 1, 3].into_iter().enumerate() {
            let began = sim.now;
            let at = middle(sim.bar_item(bar));
            let outcome = steering.tap(&mut sim, at);
            let took = sim.now - began;
            assert_eq!(std::mem::take(&mut sim.chosen), [Chosen::Opened(bar)], "{n} {menu}: {outcome:?}");
            // When a page is closed for the first time it is watched whether the bar stays.
            assert!(n < 5 || !sim.closes || took < 200, "{n}: {took} ms to {bar}");
            sim.rest();
            let item = (n * 5) % sim.page_items();
            let at = middle(sim.page_item(item));
            let outcome = steering.tap(&mut sim, at);
            assert_eq!(std::mem::take(&mut sim.chosen), [Chosen::Item(bar, item)], "{n} {menu}: {outcome:?}");
            sim.rest();
        }
    }
}

#[test]
fn items_that_are_part_of_the_film_are_found() {
    for language in 0..6 {
        let mut sim = Nested::after_languages();
        let mut steering = Steering::new(WIDTH, HEIGHT);
        let nowhere = steering.tap(&mut sim, (900, 60));
        assert!(!matches!(nowhere, Ok(Outcome::Selected(_))) && sim.chosen.is_empty(), "{nowhere:?}");
        let at = middle(sim.language(language));
        let outcome = steering.tap(&mut sim, at);
        assert_eq!(std::mem::take(&mut sim.chosen), [Chosen::Language(language)], "{outcome:?}");
    }
}

#[test]
fn an_open_page_is_left_for_the_bar_and_not_for_what_was_before_it() {
    // Finding another language than the first teaches the colour of the highlight.
    for language in [0, 3] {
        let mut sim = Nested::after_languages();
        let mut steering = Steering::new(WIDTH, HEIGHT);
        let at = middle(sim.language(language));
        assert!(matches!(steering.tap(&mut sim, at), Ok(Outcome::Selected(_))));
        sim.rest();
        sim.chosen.clear();
        for bar in [1, 1, 2, 2, 3, 0, 0] {
            let (began, keys) = (sim.now, sim.keys);
            let at = middle(sim.bar_item(bar));
            let outcome = steering.tap(&mut sim, at);
            let took = sim.now - began;
            assert_eq!(std::mem::take(&mut sim.chosen), [Chosen::Opened(bar)], "{outcome:?}");
            assert!(took < 900 && sim.keys - keys < 6, "after {language}: {took} ms, {} keys to {bar}", sim.keys - keys);
            sim.rest();
        }
    }
}

#[test]
fn the_bar_works_where_the_popup_key_closes_it_too() {
    let mut sim = Nested::over_film();
    let mut steering = Steering::new(WIDTH, HEIGHT);
    // On a busy machine the bar may stay for longer now and then.
    for (bar, stays) in [(1, 450), (2, 450), (2, 800), (0, 450), (3, 800), (3, 450), (1, 450)] {
        sim.closes_all = Some(stays);
        let at = middle(sim.bar_item(bar));
        let outcome = steering.tap(&mut sim, at);
        sim.rest();
        assert_eq!(std::mem::take(&mut sim.chosen), [Chosen::Opened(bar)], "{outcome:?}");
        assert_eq!((sim.at.bar, sim.at.page), (bar, Some(0)), "{outcome:?}");
    }
}

/// Taps an item of the bar, lets `after` milliseconds pass and taps something else before its page
/// has come up.
fn tap_ahead(second: impl Fn(&Nested) -> (i32, i32), after: u64) -> Vec<Chosen> {
    let mut sim = Nested::new(true);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    for bar in [1, 2] {
        let at = middle(sim.bar_item(bar));
        assert!(matches!(steering.tap(&mut sim, at), Ok(Outcome::Selected(_))));
        if bar == 1 {
            sim.rest();
            sim.chosen.clear();
        }
    }
    let until = sim.now + after;
    while sim.now < until {
        let _ = sim.wait(until);
    }
    let at = second(&sim);
    let _ = steering.tap(&mut sim, at);
    sim.rest();
    sim.chosen
}

#[test]
fn a_tap_ahead_of_a_page_is_not_for_that_page() {
    let first = Chosen::Opened(2);
    for after in [0, 2, 50, 200, 290] {
        let again = tap_ahead(|sim| middle(sim.bar_item(2)), after);
        assert_eq!(again, [first], "the same item after {after}");
        let elsewhere = tap_ahead(|sim| middle(sim.bar_item(3)), after);
        assert_eq!(elsewhere, [first, Chosen::Opened(3)], "another after {after}");
        let on_page = tap_ahead(|sim| middle(sim.page_item(5)), after);
        assert_eq!(on_page, [first], "where the page will be after {after}");
    }
}

#[test]
fn a_bar_item_is_hit_at_any_height() {
    for item in 1..4 {
        for (dy, favourite) in (-8..=8).flat_map(|dy| [None, Some(Key::Left), Some(Key::Up)].map(|k| (dy, k))) {
            let mut sim = Nested::silent();
            let mut steering = Steering::new(WIDTH, HEIGHT);
            // Another page came before, where this arrow was of use.
            for key in favourite.iter().flat_map(|k| [*k; 4]) {
                steering.pace.reacted(key, 5);
            }
            let (x, y) = middle(sim.bar_item(item));
            let outcome = steering.tap(&mut sim, (x, y + dy));
            assert_eq!(sim.chosen, [Chosen::Opened(item)], "{item} {dy} {favourite:?}: {outcome:?}");
        }
    }
}

#[test]
fn an_arrow_that_opens_a_page_late_is_not_taken_for_a_dead_end() {
    let mut sim = Nested::silent();
    let mut steering = Steering::new(WIDTH, HEIGHT);
    (0..4).for_each(|_| steering.pace.reacted(Key::Right, 5));
    // Nothing is there, so every arrow is tried.
    let (x, y) = middle(sim.bar_item(0));
    let _ = steering.tap(&mut sim, (x, y - 40));
    sim.rest();
    for item in [2, 0, 3, 1] {
        sim.chosen.clear();
        let at = middle(sim.bar_item(item));
        let outcome = steering.tap(&mut sim, at);
        assert_eq!(sim.chosen, [Chosen::Opened(item)], "{outcome:?}");
        sim.rest();
    }
}

#[test]
fn a_tap_beside_everything_leaves_the_page_open() {
    let mut sim = Nested::new(true);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    let second = middle(sim.bar_item(1));
    steering.tap(&mut sim, second).expect("not cancelled");
    sim.rest();
    let at = sim.at;
    sim.keys = 0;
    for (point, most) in [((700, 200), 9), ((640, 120), 19), ((900, 300), 8)] {
        assert_eq!(steering.tap(&mut sim, point), Ok(Outcome::Nothing), "{point:?}");
        sim.rest();
        assert_eq!(sim.at, at, "{point:?}");
        let keys = std::mem::take(&mut sim.keys);
        assert!(keys <= most, "{point:?}: {keys} keys");
    }
}

#[test]
fn a_description_of_two_items_is_neither_of_them() {
    for style in STYLES {
        let layout = Layout { describes: true, gap: 20, ..Layout::grid(1, 2, (129, 34), (29, 19), style) };
        let mut sim = Sim::new(layout, 0);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for item in [0, 1, 1, 0] {
            let at = middle(sim.layout.items[item].rect);
            let outcome = steering.tap(&mut sim, at);
            assert!(sim.activated.drain(..).all(|a| a == item), "{style:?}: {item}: {outcome:?}");
            sim.rest();
        }
    }
}

#[test]
fn two_items_are_told_apart_by_their_dead_ends_only() {
    let two = Layout::grid(2, 1, (150, 34), (60, 0), Style::Bar);
    for start in [0, 1] {
        tap_items("two", two.clone(), start, 4);
        let mut sim = Sim::new(Layout { wraps: true, ..two.clone() }, start);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        let at = middle(sim.layout.items[1].rect);
        assert_eq!(steering.tap(&mut sim, at), Ok(Outcome::Unsure));
        assert!(sim.activated.is_empty());
        assert_eq!(sim.selected, start);
    }
}

/// Tap about on pages of scenes that take so long to slide. Before each tap somebody may open the page
/// anew and press `keys`. Returns how many taps did nothing.
fn tap_scenes(takes: u64, start: slides::At, favourite: Option<Key>, keys: &[Key], first: usize) -> usize {
    use slides::At::{Bar, Scene, Tab};
    let mut sim = Slides::new(start, takes);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    // Another page came before, where this arrow was of use.
    for key in favourite.iter().flat_map(|k| [*k; 4]) {
        steering.pace.reacted(key, 5);
    }
    let mut misses = 0;
    for tap in 0..SCENE_TAPS {
        if !keys.is_empty() {
            sim.open(keys);
        }
        let n = (first + tap * 5) % (TABS + EACH);
        let item = match sim.at {
            Bar(_) => Bar(2),
            _ if n < TABS => Tab(n),
            _ => Scene((sim.shown * EACH + n - TABS).min(SCENES - 1)),
        };
        let (from, at) = (sim.at, middle(sim.place(item)));
        let outcome = steering.tap(&mut sim, at);
        let chosen = std::mem::take(&mut sim.chosen);
        let is_right = if matches!(outcome, Ok(Outcome::Selected(_))) { chosen == [item] } else { chosen.is_empty() };
        assert!(is_right, "{takes} ms, {start:?} {favourite:?} {keys:?}: tap {tap} on {item:?} from {from:?} chose {chosen:?}: {outcome:?}");
        misses += usize::from(chosen.is_empty());
        sim.rest();
    }
    misses
}

#[test]
fn the_bar_works_after_pages_that_came_from_tabs_or_arrows() {
    use slides::At::{Bar, Tab};
    for takes in [0, 300, 1100] {
        for keys in [&[][..], &[Key::Left], &[Key::Up, Key::Right]] {
            let mut sim = Slides::new(Bar(0), takes);
            let mut steering = Steering::new(WIDTH, HEIGHT);
            for item in [Bar(1), Bar(2), Tab(1), Bar(2), Tab(2), Tab(1), Bar(2), Tab(2), Bar(3)] {
                if let (Bar(_), slides::At::Scene(_) | Tab(_)) = (item, sim.at) {
                    keys.iter().for_each(|key| sim.arrow(*key));
                }
                let (from, at, began) = (sim.at, middle(sim.place(item)), sim.now);
                let outcome = steering.tap(&mut sim, at);
                let took = sim.now - began;
                assert_eq!(std::mem::take(&mut sim.chosen), [item], "{takes} {keys:?} from {from:?}: {outcome:?}");
                assert!(matches!(item, Tab(_)) || took < 1500, "{takes} {keys:?}: {took} ms from {from:?} to {item:?}");
                sim.rest();
            }
        }
    }
}

#[test]
fn an_arrow_that_leaves_the_page_does_not_end_the_search_there() {
    use slides::At::{Bar, Tab};
    let mut sim = Slides::new(Bar(0), 300);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    for item in [Bar(1), Bar(3), Bar(2), Tab(2)] {
        (0..20).for_each(|_| steering.pace.reacted(Key::Down, 5));
        let at = middle(sim.place(item));
        let outcome = steering.tap(&mut sim, at);
        assert_eq!(std::mem::take(&mut sim.chosen), [item], "{outcome:?}");
        sim.rest();
    }
}

#[test]
fn a_page_is_not_explored_towards_the_bar_it_came_from() {
    use slides::At::{Bar, Scene, Tab};
    for item in [Scene(0), Scene(1), Scene(3), Tab(0), Tab(2)] {
        let mut sim = Slides::new(Bar(0), 300);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        for item in [Bar(1), Bar(3), Bar(2), item] {
            // Another page came before, where this arrow was of use.
            (0..20).for_each(|_| steering.pace.reacted(Key::Down, 5));
            sim.closed = 0;
            let at = middle(sim.place(item));
            let outcome = steering.tap(&mut sim, at);
            assert_eq!(std::mem::take(&mut sim.chosen), [item], "{outcome:?}");
            sim.rest();
        }
        assert_eq!(sim.closed, 0, "{item:?}");
    }
}

const SCENE_TAPS: usize = 4;
/// Ways to the first, second and last five scenes, and onto a tab.
const REOPENED: [&[Key]; 5] = [
    &[Key::Right],
    &[Key::Left],
    &[Key::Left, Key::Left, Key::Left],
    &[Key::Right, Key::Right, Key::Right, Key::Right, Key::Right, Key::Right],
    &[Key::Up, Key::Right],
];

#[test]
fn pictures_that_slide_on_under_tabs() {
    use slides::At::{Bar, Scene, Tab};
    let starts = [Bar(2), Scene(0), Scene(4), Scene(11), Tab(1)];
    let cases: Vec<_> = [0, 300, 1100]
        .into_iter()
        .flat_map(|takes| starts.map(|start| (takes, start)))
        .flat_map(|(takes, start)| [None, Some(Key::Down), Some(Key::Left)].map(|key| (takes, start, key)))
        .map(|(takes, start, key)| (takes, start, key, &[][..]))
        .chain(REOPENED.into_iter().flat_map(|keys| [0, 1100].map(|takes| (takes, Bar(2), None, keys))))
        .flat_map(|(takes, start, key, keys)| (0..TABS + EACH).map(move |first| (takes, start, key, keys, first)))
        .collect();
    let misses: usize = in_parallel(cases.len(), |i| {
        let (takes, start, key, keys, first) = cases[i];
        tap_scenes(takes, start, key, keys, first)
    })
    .into_iter()
    .sum();
    let taps = cases.len() * SCENE_TAPS;
    println!("{misses} of {taps} missed");
    assert!(misses * 30 < taps, "{misses} of {taps} missed");
}

#[test]
fn a_tap_in_the_middle_of_a_repaint_counts() {
    for (stalls, wait) in [(20, 0), (200, 0), (20, 1000)] {
        let mut sim = Sim::new(Layout { stalls, ..list(6, Style::Bar) }, 0);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        let at = middle(sim.layout.items[3].rect);
        if wait > 0 {
            assert!(matches!(steering.tap(&mut sim, at), Ok(Outcome::Selected(_))));
            sim.activated.clear();
            sim.rest();
        }
        sim.interrupt(Key::Down);
        let outcome = steering.tap(&mut sim, at);
        assert_eq!(sim.activated, [3], "{stalls} {wait}: {outcome:?}");
    }
}

#[test]
fn a_cancelled_tap_selects_nothing() {
    for after in [3, 30, 90, 150] {
        let mut sim = Sim::new(bar(Style::Colour), 0);
        sim.cancel_at = Some(sim.now + after);
        let at = middle(sim.layout.items[3].rect);
        assert_eq!(Steering::new(WIDTH, HEIGHT).tap(&mut sim, at), Err(Cancelled));
        assert!(sim.activated.is_empty());
    }
}

/// Taps two items, the second while the first is still being steered to. Returns the second and
/// what was selected.
fn tap_twice(layout: Layout, latency: u64, after: u64, learned: usize) -> (usize, Vec<usize>, Result<Outcome, Cancelled>) {
    let mut sim = Sim::new(Layout { latency, ..layout }, 0);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    let last = sim.layout.items.len() - 1;
    for n in 0..learned {
        let at = middle(sim.layout.items[[last, 0][n % 2]].rect);
        let _ = steering.tap(&mut sim, at);
        sim.activated.clear();
        sim.rest();
    }
    let second = if sim.selected == 0 { 1 } else { 0 };
    let first = if sim.selected == 0 { last } else { 1 };
    sim.cancel_at = Some(sim.now + after);
    let at = middle(sim.layout.items[first].rect);
    let is_done = steering.tap(&mut sim, at) != Err(Cancelled);
    sim.cancel_at = None;
    if is_done {
        sim.activated.clear();
        sim.rest();
    }
    let at = middle(sim.layout.items[second].rect);
    let outcome = steering.tap(&mut sim, at);
    sim.rest();
    (second, sim.activated.clone(), outcome)
}

#[test]
fn a_second_tap_replaces_the_first() {
    let mut cases = Vec::new();
    for style in [Style::Colour, Style::Bar, Style::Frame] {
        for layout in [bar(style), list(6, style)] {
            for latency in [5, 40, 120, 300] {
                for learned in [0, 2] {
                    cases.extend((2..900).step_by(67).map(|after| (layout.clone(), latency, after, learned)));
                }
            }
        }
    }
    let wrong: Vec<String> = in_parallel(cases.len(), |n| {
        let (layout, latency, after, learned) = cases[n].clone();
        let about = format!("{:?} of {}, latency {latency}, after {after}, learned {learned}", layout.style, layout.items.len());
        let (second, chosen, outcome) = tap_twice(layout, latency, after, learned);
        (chosen != [second]).then(|| format!("{about}: {chosen:?} for {second}, {outcome:?}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(wrong.is_empty(), "{} of {} wrong:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

/// Set `STEER_SEEDS` to try more menus.
pub fn seeds() -> usize {
    std::env::var("STEER_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(25)
}

/// Tap about in a random menu. Returns the taps on an item that selected it, all taps on an item,
/// and what went wrong.
fn tap_about(seed: u32) -> (usize, usize, Vec<String>) {
    let (mut hits, mut tries, mut wrong) = (0, 0, Vec::new());
    let mut rng = Rng(seed);
    let style = STYLES[rng.below(STYLES.len())];
    let (cols, rows) = (1 + rng.below(4) as i32, 1 + rng.below(4) as i32);
    let size = (90 + rng.below(90) as i32, 24 + rng.below(40) as i32);
    let space = (28 + rng.below(40) as i32, 8 + rng.below(30) as i32);
    let mut layout = Layout::grid(cols, rows, size, space, style);
    layout.wraps = rng.below(2) == 0;
    layout.describes = rng.below(3) == 0;
    layout.textured = rng.below(3) == 0;
    layout.latency = [2, 9, 40, 120][rng.below(4)];
    layout.gap = [0, 0, 20][rng.below(3)];
    layout.motion = [Motion::Still, Motion::Still, Motion::Clock, Motion::Loop, Motion::Comet][rng.below(5)];
    for i in 0..layout.items.len() {
        layout.items[i].enabled = i == 0 || rng.below(6) != 0;
    }
    let describe = format!("seed {seed}: {cols}x{rows} {size:?}+{space:?} {:?}", Layout { items: Vec::new(), ..layout.clone() });
    let mut sim = Sim::new(layout, 0);
    let mut steering = Steering::new(WIDTH, HEIGHT);
    for tap in 0..6 {
        let near_item = rng.below(3) > 0;
        let at = if near_item {
            let Item { rect, .. } = sim.layout.items[rng.below(sim.layout.items.len())];
            (rect.x0 + rng.below(rect.width() as usize) as i32, rect.y0 + rng.below(rect.height() as usize) as i32)
        } else {
            (rng.below(WIDTH as usize) as i32, rng.below(HEIGHT as usize) as i32)
        };
        let on = sim.item_near(at, 0);
        let around = sim.item_near(at, 46);
        let outcome = steering.tap(&mut sim, at);
        for chosen in sim.activated.drain(..) {
            let right = if on.is_empty() { around.contains(&chosen) } else { on.contains(&chosen) };
            if !right {
                wrong.push(format!("{describe}: tap {tap} at {at:?} on {on:?} near {around:?} selected {chosen}"));
            }
            hits += usize::from(!on.is_empty());
        }
        if let [item] = on[..] {
            tries += usize::from(sim.layout.items[item].enabled);
            if std::env::var_os("STEER_LOG").is_some() && sim.layout.items[item].enabled && !matches!(outcome, Ok(Outcome::Selected(_))) {
                println!("{describe}: tap {tap} at {at:?} on {on:?}: {outcome:?}");
            }
        }
        sim.rest();
    }
    (hits, tries, wrong)
}

#[test]
fn random_menus_never_select_the_wrong_item() {
    let found = in_parallel(seeds(), |seed| tap_about(seed as u32));
    let (hits, tries) = found.iter().fold((0, 0), |(h, t), f| (h + f.0, t + f.1));
    let wrong: Vec<&str> = found.iter().flat_map(|f| &f.2).map(String::as_str).collect();
    println!("{hits} of {tries} selected");
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
    assert!(hits * 10 >= tries * 6, "{hits} of {tries}");
}
