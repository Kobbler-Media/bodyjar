//! Compiled xlets, one for each way a menu can be written.

use std::time::{Duration, Instant};

use bdj_platform::pointer::{Kind, Status};

use super::visit::{Rng, Visit};

struct Item {
    x: i32,
    y: i32,
    enabled: bool,
}

fn items(visit: &Visit) -> Vec<Item> {
    let printed = visit.printed();
    let numbers = |line: &str| -> Vec<i32> { line.split(' ').filter_map(|n| n.parse().ok()).collect() };
    printed
        .lines()
        .filter_map(|l| l.strip_prefix("item "))
        .map(|l| {
            let n = numbers(l);
            Item { x: n[0] + n[2] / 2, y: n[1] + n[3] / 2, enabled: l.ends_with("true") }
        })
        .collect()
}

fn is_selected(status: Status) -> bool {
    matches!(status, Status::Selected(_))
}

fn selections(visit: &Visit) -> Vec<usize> {
    let printed = visit.printed();
    printed.lines().filter_map(|l| l.strip_prefix("selected ")?.parse().ok()).collect()
}

fn keys(visit: &Visit) -> usize {
    visit.printed().lines().filter(|l| l.starts_with("key ")).count()
}

const TAPS: usize = 12;
/// More than this for a tap in a menu of twelve items is going round in circles.
const KEYS: usize = 14;
/// The soonest that a tap is given up: its 8 s, less those kept for putting the highlight back.
const PATIENCE: Duration = Duration::from_millis(5500);

#[test]
fn menus_that_only_know_keys_are_steered() {
    for mode in ["bar", "list", "grid", "labels", "wrap", "animated", "slow", "sprite", "grow", "disabled"] {
        let visit = Visit::xlet("pointer/KeyMenu", mode);
        let items = items(&visit);
        let mut rng = Rng(7);
        let mut given_up = 0;
        for tap in 0..TAPS {
            let n = rng.below(items.len());
            let item = &items[n];
            let want = if item.enabled { vec![n] } else { vec![] };
            visit.clear();
            let begun = Instant::now();
            let got = visit.finish(Kind::Tap, item.x, item.y);
            let (took, keys) = (begun.elapsed(), keys(&visit));
            let about = format!("{mode}: tap {tap} on {n}: {got:?}, {keys} keys, {took:?}");
            println!("{about}");
            if got == Status::TooSlow && took >= PATIENCE {
                // Only an overloaded machine gets here. The way back takes keys too, and must not select anything.
                assert!(keys <= 2 * KEYS, "{about}");
                assert!(selections(&visit).is_empty(), "{about}");
                given_up += 1;
                continue;
            }
            assert!(keys <= KEYS, "{about}");
            assert!(if item.enabled { is_selected(got) } else { got == Status::Nothing }, "{about}");
            if item.enabled {
                visit.expect(&format!("selected {n}"));
            }
            assert_eq!(selections(&visit), want, "{mode}: tap {tap}");
        }
        assert!(given_up * 2 < TAPS, "{mode}: gave up {given_up} times");
        assert!(visit.targets() >= 2, "{mode}");
        visit.clear();
        assert_eq!(visit.finish(Kind::Tap, 1700, 300), Status::Nothing, "{mode}");
        assert!(selections(&visit).is_empty(), "{mode}");
    }
}

#[test]
fn widgets_take_the_focus_and_act() {
    let visit = Visit::xlet("pointer/Widgets", "buttons");
    for n in [3, 0, 1] {
        assert!(is_selected(visit.finish(Kind::Tap, 350 + 400 * n, 550)));
        visit.expect(&format!("selected {n}"));
    }
    visit.clear();
    assert_eq!(visit.finish(Kind::Tap, 350 + 400 * 2, 550), Status::Nothing);
    assert_eq!(visit.finish(Kind::Tap, 350, 900), Status::Nothing);
    assert!(selections(&visit).is_empty());
    visit.finish(Kind::Move, 350 + 400 * 3, 550);
    visit.expect("focus 3");
    assert_eq!(visit.targets(), 3);
}

#[test]
fn listeners_hear_the_mouse() {
    let visit = Visit::xlet("pointer/Widgets", "listeners");
    for (kind, x, y) in [(Kind::Move, 160, 170), (Kind::Down, 160, 170), (Kind::Move, 170, 180), (Kind::Up, 170, 180), (Kind::Move, 5, 5)] {
        visit.finish(kind, x, y);
    }
    for line in [
        "entered",
        "pressed 10,20 16 0 1",
        "dragged 20,30 16 0 0",
        "released 20,30 16 0 1",
        "clicked 20,30 0 1 1",
        "exited",
    ] {
        visit.expect(line);
    }
    assert_eq!(visit.finish(Kind::Tap, 510, 160), Status::Handled);
    visit.expect("overridden 500 10,10 0 1 1");
}

#[test]
fn gestures_reach_a_menu_of_keys() {
    let visit = Visit::xlet("pointer/KeyMenu", "popup");
    visit.finish(Kind::Down, 900, 500);
    assert_eq!(visit.finish(Kind::SecondDown, 1100, 500), Status::Handled);
    visit.expect("popup");
    visit.finish(Kind::Up, 900, 500);
    // The menu is closed now, so there is nothing to tap.
    assert_eq!(visit.finish(Kind::Tap, 330, 520), Status::Nothing);
    visit.clear();

    let visit = Visit::xlet("pointer/KeyMenu", "list");
    visit.finish(Kind::Down, 900, 800);
    assert_eq!(visit.finish(Kind::Up, 900, 550), Status::Handled);
    // An overloaded machine may give up a few times first.
    let status = (0..TAPS).map(|_| visit.finish(Kind::Tap, 340, 480 + 2 * 90 + 30)).find(|s| *s != Status::TooSlow);
    assert!(status.is_some_and(is_selected), "{status:?}");
    visit.expect("selected 2");
    // Its popup key does nothing.
    assert_eq!(visit.finish(Kind::Back, 0, 0), Status::Nothing);
}
