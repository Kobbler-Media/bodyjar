//! What the host hears about the menus of BD-J titles.

mod common;

use std::time::Duration;

use bodyjar::{Event, Key, KeyAction};
use common::{disc_image, Host};

#[test]
#[ignore = "needs the built test discs"]
fn a_popup_counts_as_a_menu_only_while_it_shows() {
    let mut host = Host::open(&disc_image("bdj-popup"), Duration::ZERO);
    host.player.play().unwrap();
    host.run(Duration::from_secs(5));
    assert_eq!(menu_events(&mut host), []);
    for (key, shown) in [(Key::POPUP, true), (Key::ENTER, false)] {
        host.player.key(key, KeyAction::Click).unwrap();
        host.run(Duration::from_secs(1));
        assert_eq!(menu_events(&mut host), [Event::Menu(shown)]);
    }
}

fn menu_events(host: &mut Host) -> Vec<Event> {
    host.take_events().into_iter().filter(|e| matches!(e, Event::Menu(_) | Event::Popup(_))).collect()
}
