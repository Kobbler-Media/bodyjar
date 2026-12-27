//! Taps on the test discs that have menus for keys, HAVi widgets and a popup key.

mod common;

use std::time::Duration;

use bodyjar::{Key, KeyAction, Player, PointerKind, PointerStatus};
use common::{disc_image, Host};

const NOTHING: &[&str] = &[];

struct Visit {
    host: Host,
    read: usize,
}

impl Visit {
    fn new(disc: &str, starts: Duration) -> Visit {
        let mut host = Host::open(&disc_image(disc), Duration::from_millis(80));
        host.player.play().expect("play");
        host.run(starts);
        let read = host.printed().len();
        Visit { host, read }
    }

    fn send(&mut self, kind: PointerKind, (x, y): (u32, u32)) -> PointerStatus {
        let player: &Player = &self.host.player;
        let ticket = player.pointer_event(kind, x, y).expect("a BD-J title");
        while self.host.player.pointer_status(ticket) == PointerStatus::Pending {
            self.host.run(Duration::from_millis(5));
        }
        let status = self.host.player.pointer_status(ticket);
        self.host.run(Duration::from_millis(500));
        println!("{kind:?} at {x},{y}: {status:?}");
        status
    }

    /// What the xlet printed since the last time.
    fn printed(&mut self) -> Vec<String> {
        let all = self.host.printed();
        let new = all[self.read..]
            .iter()
            .filter_map(|l| l.split_once("TRACE "))
            .map(|(_, said)| said.to_string())
            .collect();
        self.read = all.len();
        new
    }
}

fn is_selected(status: PointerStatus) -> bool {
    matches!(status, PointerStatus::Selected(_))
}

#[test]
#[ignore = "needs the built test discs"]
fn widgets_are_focused_and_act() {
    let mut visit = Visit::new("bdj-havi", Duration::from_secs(5));
    let cases = [
        ((400, 536), "action picture"),
        ((400, 417), "action text1"),
        ((900, 417), "action toggle1"),
        ((900, 297), "action toggle0"),
        ((400, 297), "action text0"),
    ];
    for (at, action) in cases {
        assert!(is_selected(visit.send(PointerKind::Tap, at)), "{action}");
        let printed = visit.printed();
        let actions: Vec<&String> = printed.iter().filter(|l| l.starts_with("action")).collect();
        assert_eq!(actions, [action], "{printed:?}");
    }
    assert_eq!(
        visit.send(PointerKind::Tap, (1600, 800)),
        PointerStatus::Nothing
    );
    assert_eq!(visit.printed(), NOTHING);
}

#[test]
#[ignore = "needs the built test discs"]
fn a_popup_menu_opens_and_its_items_react() {
    let mut visit = Visit::new("bdj-popup", Duration::from_secs(5));
    visit.printed();
    for (x, item) in [(1500, "CLOSE"), (959, "CHAPTER 2"), (417, "PLAY")] {
        assert_eq!(
            visit.send(PointerKind::Tap, (x, 974)),
            PointerStatus::Nothing,
            "nothing is open"
        );
        assert_eq!(
            visit.send(PointerKind::Popup, (0, 0)),
            PointerStatus::Handled
        );
        assert!(
            is_selected(visit.send(PointerKind::Tap, (x, 974))),
            "{item}"
        );
        let printed = visit.printed();
        let chosen: Vec<&String> = printed.iter().filter(|l| l.starts_with("chose")).collect();
        assert_eq!(chosen, [&format!("chose {item}")], "{printed:?}");
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn a_menu_that_listens_to_the_mouse_is_clicked() {
    let mut visit = Visit::new("cookbook-menu", Duration::from_secs(14));
    let is_drawn = |visit: &Visit, x: usize, y: usize| {
        visit.host.screen.picture()[(y * 1920 + x) * 4 + 3] != 0
    };
    let is_open = |visit: &Visit| is_drawn(visit, 1100, 400);
    assert!(is_drawn(&visit, 313, 912), "the menu did not come up");
    assert!(!is_open(&visit));
    assert_eq!(
        visit.send(PointerKind::Tap, (300, 300)),
        PointerStatus::Handled
    );
    visit.host.run(Duration::from_secs(2));
    assert!(!is_open(&visit), "a tap beside the items opened a page");
    assert_eq!(
        visit.send(PointerKind::Tap, (845, 906)),
        PointerStatus::Handled
    );
    visit.host.run(Duration::from_secs(2));
    assert!(is_open(&visit), "the setup page is not there");
}

#[test]
#[ignore = "needs the built test discs"]
fn a_tap_whose_keys_change_the_title_stops() {
    let mut visit = Visit::new("bdj-titles", Duration::from_secs(3));
    for at in [(300, 300), (960, 540), (150, 120), (150, 120)] {
        visit.printed();
        let status = visit.send(PointerKind::Tap, at);
        assert!(!is_selected(status), "{at:?}");
        visit.host.run(Duration::from_secs(2));
        let printed = visit.printed();
        let changes = printed.iter().filter(|l| l.starts_with("go")).count();
        assert!(changes <= 1, "{at:?}: {printed:?}");
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn a_click_beside_the_buttons_of_an_hdmv_menu_does_nothing() {
    let mut host = Host::open(&disc_image("hdmv-pages"), Duration::from_millis(80));
    host.player.play().expect("play");
    host.run(Duration::from_secs(4));
    let main: Vec<u16> = host.player.buttons().iter().map(|b| b.id).collect();
    assert_eq!(main, [1, 2, 3, 4]);
    host.take_events();
    // As the C interface does it.
    let mut click = |x: u32, y: u32| {
        host.player.pointer_move(x, y);
        let is_used = host.player.key(Key::POINTER_ACTIVATE, KeyAction::Click).expect("key");
        host.run(Duration::from_millis(1500));
        (is_used, host.player.buttons().iter().map(|b| b.id).collect::<Vec<_>>())
    };
    for (x, y) in [(755, 410), (420, 464), (1500, 900)] {
        assert_eq!(click(x, y), (false, main.clone()), "{x},{y}");
    }
    let (is_used, setup) = click(420, 615);
    assert!(is_used && setup != main, "{setup:?}");
}
