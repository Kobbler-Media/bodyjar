//! What the host hears about calling the top menu, and what the call does.

mod common;

use std::time::Duration;

use bodyjar::{Error, Event, Key, KeyAction, UserOperation};
use common::{disc_image, Host};

const PATIENCE: Duration = Duration::from_secs(20);
const MENU_CALL: u32 = 1;

/// A host that knows the menu call only from events, as C players do.
struct Remote {
    host: Host,
    forbidden: bool,
}

impl Remote {
    fn play(disc: &str) -> Self {
        let mut remote = Self { host: Host::open(&disc_image(disc), Duration::ZERO), forbidden: false };
        remote.host.player.play().unwrap();
        remote.follow();
        remote
    }

    fn follow(&mut self) {
        for event in self.host.take_events() {
            if let Event::UserOperations(mask) = event {
                self.forbidden = mask & MENU_CALL != 0;
            }
        }
    }

    fn run(&mut self, time: Duration) {
        self.host.run(time);
        self.follow();
    }

    fn until(&mut self, wanted: Event) {
        assert!(self.host.run_until(PATIENCE, |e| *e == wanted), "no {wanted:?}");
        self.follow();
        self.run(Duration::from_millis(300));
    }

    fn says(&mut self, line: &str) {
        for _ in 0..200 {
            if self.host.printed().iter().any(|l| l.ends_with(line)) {
                return self.follow();
            }
            self.run(Duration::from_millis(100));
        }
        panic!("not said: {line}; but {:#?}", self.host.printed());
    }

    fn key(&mut self, key: Key) {
        self.host.player.key(key, KeyAction::Click).unwrap();
    }

    fn assert_forbidden(&mut self) {
        assert!(self.forbidden);
        let refused = self.host.player.menu_call();
        assert!(matches!(refused, Err(Error::Forbidden(UserOperation::MenuCall))), "{refused:?}");
    }

    fn call(&mut self) {
        assert!(!self.forbidden);
        self.host.player.menu_call().unwrap();
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn an_hdmv_disc_allows_the_call_once_its_opening_is_over() {
    let mut remote = Remote::play("hdmv-pages");
    remote.until(Event::Playlist(0));
    remote.assert_forbidden();
    remote.until(Event::Playlist(1));
    remote.run(Duration::from_secs(1));
    remote.key(Key::ENTER);
    remote.until(Event::Title(1));
    remote.call();
    remote.until(Event::Title(0));
}

#[test]
#[ignore = "needs the built test discs"]
fn a_call_from_a_page_of_the_top_menu_goes_back_to_its_first() {
    let mut remote = Remote::play("hdmv-pages");
    remote.until(Event::Playlist(1));
    remote.run(Duration::from_secs(1));
    let first = remote.host.screen.picture();
    remote.key(Key::DOWN);
    remote.key(Key::ENTER);
    remote.run(Duration::from_secs(1));
    assert!(remote.host.screen.picture() != first);
    remote.call();
    remote.until(Event::Playlist(1));
    remote.run(Duration::from_secs(1));
    assert!(remote.host.screen.picture() == first);
}

#[test]
#[ignore = "needs the built test discs"]
fn a_disc_without_a_top_menu_says_so() {
    let mut remote = Remote::play("hdmv-logic");
    assert!(remote.host.player.info().top_menu.is_none());
    remote.until(Event::Playlist(0));
    assert!(remote.forbidden);
    remote.until(Event::Playlist(1));
    assert!(!remote.forbidden);
    assert!(matches!(remote.host.player.menu_call(), Err(Error::NoMenus)));
}

#[test]
#[ignore = "needs the built test discs"]
fn a_bdj_title_forbids_the_call_from_its_start_not_once_its_programs_are_loaded() {
    let mut remote = Remote::play("bdj-titles");
    remote.says("title 1 visit 1");
    remote.host.player.play_title(2).unwrap();
    assert!(remote.host.player.operations().forbids(UserOperation::MenuCall));
    remote.host.player.play_title(3).unwrap();
    assert!(!remote.host.player.operations().forbids(UserOperation::MenuCall));
}

#[test]
#[ignore = "needs the built test discs"]
fn each_bdj_title_says_whether_it_allows_the_call() {
    let mut remote = Remote::play("bdj-titles");
    remote.says("title 1 visit 1");
    assert!(!remote.forbidden);
    remote.key(Key::RIGHT);
    remote.until(Event::Title(2));
    remote.assert_forbidden();
    remote.says("title 2 visit 2");
    remote.assert_forbidden();
    remote.key(Key::RIGHT);
    remote.says("title 3 visit 3");
    remote.call();
    remote.says("title 0 visit 4");
    remote.call();
    remote.says("title 0 visit 5");
}
