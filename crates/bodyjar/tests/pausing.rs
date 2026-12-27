//! Pausing is the disc's and the host's: each hears of the other's.

mod common;

use std::time::Duration;

use bodyjar::{Event, Key, KeyAction};
use common::{disc_image, Host};

const PATIENCE: Duration = Duration::from_secs(10);

struct Film(Host);

impl Film {
    fn play() -> Self {
        let mut film = Self(Host::open(&disc_image("bdj-transport"), Duration::ZERO));
        film.0.player.play().unwrap();
        film.says("film", 1);
        film.0.run(Duration::from_secs(1));
        film.0.take_events();
        film
    }

    fn says(&mut self, word: &str, times: usize) {
        let line = format!("TRACE {word}");
        for _ in 0..100 {
            if self.0.printed().iter().filter(|l| l.ends_with(&line)).count() >= times {
                return;
            }
            self.0.run(Duration::from_millis(50));
        }
        panic!("not said {times} times: {word}; but {:#?}", self.0.printed());
    }

    fn keys(&mut self, keys: &[Key]) {
        for &key in keys {
            self.0.player.key(key, KeyAction::Click).unwrap();
            self.0.run(Duration::from_millis(200));
        }
    }

    /// Whether the disc paused, by the last it said.
    fn told(&mut self) -> Option<bool> {
        self.0.take_events().iter().rev().find_map(|e| if let Event::Pause(on) = e { Some(*on) } else { None })
    }
}

#[test]
#[ignore = "needs the built test discs"]
fn a_disc_pauses_and_goes_on() {
    let mut film = Film::play();
    film.keys(&[Key::POPUP, Key::ENTER]);
    assert_eq!(film.told(), Some(true));
    film.keys(&[Key::ENTER]);
    assert_eq!(film.told(), Some(false));
}

#[test]
#[ignore = "needs the built test discs"]
fn a_disc_hears_the_host_pause_and_go_on() {
    let mut film = Film::play();
    for time in 1..3 {
        film.0.player.set_paused(true);
        film.says("paused", time);
        film.0.player.set_paused(false);
        film.says("running", time);
    }
    assert_eq!(film.told(), None);
}

#[test]
#[ignore = "needs the built test discs"]
fn a_film_the_disc_paused_goes_on_by_the_host_and_the_other_way_round() {
    let mut film = Film::play();
    film.keys(&[Key::POPUP, Key::ENTER]);
    film.says("paused", 1);
    film.0.player.set_paused(true);
    film.0.player.set_paused(false);
    film.says("running", 1);
    film.0.player.set_paused(true);
    film.says("paused", 2);
    film.keys(&[Key::ENTER]);
    assert_eq!(film.told(), Some(false));
}

#[test]
#[ignore = "needs the built test discs"]
fn leaving_a_paused_film_goes_on() {
    let mut film = Film::play();
    film.keys(&[Key::POPUP, Key::ENTER]);
    film.0.player.set_paused(true);
    film.0.take_events();
    film.keys(&[Key::RIGHT, Key::RIGHT, Key::RIGHT]);
    film.0.player.key(Key::ENTER, KeyAction::Click).unwrap();
    assert!(film.0.run_until(PATIENCE, |e| *e == Event::Playlist(1)));
    assert!(film.0.run_until(PATIENCE, |e| *e == Event::Pause(false)));
}
