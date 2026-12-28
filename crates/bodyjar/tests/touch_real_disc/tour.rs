//! 200 random taps. What the disc does after each tells which item it took it for.

use std::collections::HashMap;
use std::ops::Range;
use std::time::Duration;

use bodyjar::{Event, Key, KeyAction, PointerStatus};

use super::screen::WIDTH;
use super::visit::{menu, Visit};

const TAPS: u32 = 200;
/// Items that may be missed, as long as nothing else is selected.
const MISSES: u32 = 4;
const BAR_Y: u32 = 964;
pub const FILM: u32 = 800;
pub const MENU: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Bar,
    Settings,
    Scenes,
    Bookmarks,
    Extras,
    /// Nothing is drawn.
    Gone,
}

#[derive(Clone, Copy, Debug)]
pub enum Item {
    Play,
    Open(Page),
    Audio(u32),
    Subtitle(u32),
    Tab(u32),
    /// Of the arrow beside the scenes that shows the next five, or those before. No key lights it.
    Head(bool),
    Chapter(u32),
    Extra(u32),
    Bookmarks,
    /// Back from the bookmarks to the scenes.
    Return,
    /// Over the film only.
    Pause,
    Home,
    Nothing,
}

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed)
    }

    pub fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % n
    }
}

pub struct Tour {
    pub visit: Visit,
    rng: Rng,
    pub tab: u32,
    extras: HashMap<u32, u32>,
    /// What the first scene of each tab looks like.
    pub scenes: HashMap<u32, Vec<u8>>,
    pub taps: u32,
    pub misses: u32,
}

fn subtitle_at(n: u32) -> (u32, u32) {
    match n {
        0 => (1160, 314),
        1 => (1200, 366),
        2..14 => (1165, 418 + (n - 2) * 38),
        _ => (1615, 314 + (n - 14) * 38),
    }
}

pub fn place(item: Item) -> (u32, u32) {
    match item {
        Item::Play => (381, BAR_Y),
        Item::Open(Page::Settings) => (745, BAR_Y),
        Item::Open(Page::Scenes) => (1139, BAR_Y),
        Item::Open(_) | Item::Home => (1510, BAR_Y),
        Item::Pause => (422, BAR_Y),
        Item::Bookmarks | Item::Return => (1660, 636),
        Item::Audio(n) => (300, 314 + n * 38),
        Item::Subtitle(n) => subtitle_at(n),
        Item::Tab(n) => ([205, 315, 440][n as usize], 630),
        Item::Head(is_next) => (if is_next { 1772 } else { 153 }, 739),
        Item::Chapter(n) => (325 + (n - 1) % 5 * 314, 760),
        Item::Extra(n) => (1650, 672 + n * 43),
        Item::Nothing => (960, 120),
    }
}

impl Tour {
    pub fn new(visit: Visit, scenes: HashMap<u32, Vec<u8>>) -> Tour {
        Tour { visit, rng: Rng(1), tab: 0, extras: HashMap::new(), scenes, taps: 0, misses: 0 }
    }

    /// The picture of the first scene shown.
    pub fn first_scene(&self) -> Vec<u8> {
        let picture = self.visit.host.screen.picture();
        (690..790).step_by(6).flat_map(|y| (200..460).step_by(6).map(move |x| ((y * WIDTH + x) * 4) as usize)).map(|at| picture[at]).collect()
    }

    fn is_painted(&self, x: u32, y: u32) -> bool {
        self.visit.host.screen.picture()[((y * WIDTH + x) * 4 + 3) as usize] != 0
    }

    pub fn page(&self) -> Page {
        if self.is_painted(300, 400) {
            Page::Settings
        } else if self.is_painted(300, 700) {
            // The words that lead back begin further to the left than those that lead there.
            if self.is_light(1504..1580, 624..648) { Page::Bookmarks } else { Page::Scenes }
        } else if self.is_painted(1700, 700) {
            Page::Extras
        } else if self.is_painted(960, 1000) {
            Page::Bar
        } else {
            Page::Gone
        }
    }

    /// Whether something light is in front of the red of the menu.
    fn is_light(&self, xs: Range<u32>, ys: Range<u32>) -> bool {
        let picture = self.visit.host.screen.picture();
        let green = |x: u32, y: u32| picture[((y * WIDTH + x) * 4 + 1) as usize];
        ys.flat_map(|y| xs.clone().map(move |x| (x, y))).filter(|(x, y)| green(*x, *y) > 150).count() > 40
    }

    /// Whether the paw is in front of a language.
    pub fn is_ticked(&self, (left, y): (u32, u32)) -> bool {
        let picture = self.visit.host.screen.picture();
        let white = |x: u32, y: u32| picture[((y * WIDTH + x) * 4) as usize..][..3].iter().all(|c| *c > 190);
        (y - 14..y + 14).flat_map(|y| (left..left + 24).map(move |x| (x, y))).filter(|(x, y)| white(*x, *y)).count() > 40
    }

    /// Leaves whatever page is open.
    pub fn close(&mut self) {
        if self.page() != Page::Bar {
            self.visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
            self.rest();
        }
    }

    pub fn rest(&mut self) {
        self.visit.settle(Duration::from_millis(700));
    }

    fn choose(&mut self, page: Page) -> Item {
        let bar = |n| match n {
            0 => Item::Open(Page::Settings),
            1 => Item::Open(Page::Scenes),
            2 => Item::Open(Page::Extras),
            _ => Item::Play,
        };
        if self.rng.below(12) == 0 {
            return Item::Nothing;
        }
        match page {
            Page::Bar | Page::Gone => bar(self.rng.below(4)),
            _ if self.rng.below(4) == 0 => bar(self.rng.below(4)),
            Page::Settings if self.rng.below(2) == 0 => Item::Audio(self.rng.below(15)),
            Page::Settings => Item::Subtitle(self.rng.below(17)),
            Page::Scenes if self.rng.below(2) == 0 => Item::Tab(self.rng.below(3)),
            Page::Scenes => Item::Chapter(self.tab * 5 + 1 + self.rng.below(if self.tab == 2 { 2 } else { 5 })),
            Page::Bookmarks => Item::Return,
            Page::Extras => Item::Extra(self.rng.below(5)),
        }
    }

    fn tap(&mut self) {
        let item = self.choose(self.page());
        self.tap_on(item);
    }

    /// Tap an item and see to it that the disc did that and nothing else.
    pub fn tap_on(&mut self, item: Item) {
        let page = self.page();
        let (x, y) = place(item);
        self.visit.host.take_events();
        self.taps += 1;
        let status = self.visit.tap(x, y);
        let about = format!("tap {} on {item:?} of {page:?}: {status:?}", self.taps);
        println!("{about}");
        let PointerStatus::Selected(rect) = status else {
            self.visit.host.run(Duration::from_millis(500));
            let started = self.playlists();
            assert!(started.is_empty(), "{about}, but it played {started:?}");
            if !matches!(item, Item::Nothing) {
                self.misses += 1;
                self.visit.save(&format!("miss{:03}", self.taps));
            }
            return self.rest();
        };
        let on = Rect16::around(rect.x0, rect.y0, rect.x1, rect.y1);
        assert!(on.has(x as i32, y as i32), "{about}");
        self.verify(item, &about);
    }

    fn playlists(&mut self) -> Vec<u32> {
        let events = self.visit.host.take_events();
        events.iter().filter_map(|e| if let Event::Playlist(n) = e { Some(*n) } else { None }).collect()
    }

    fn verify(&mut self, item: Item, about: &str) {
        match item {
            Item::Nothing | Item::Pause | Item::Home | Item::Head(_) => panic!("{about}"),
            Item::Play => self.leave_film(None, about),
            Item::Chapter(n) => self.leave_film(Some(n), about),
            Item::Extra(n) => {
                let played = self.play_until(|p| p == MENU);
                let first = *played.first().unwrap_or_else(|| panic!("{about}: nothing plays"));
                let known = *self.extras.entry(n).or_insert(first);
                assert_eq!(known, first, "{about}");
                let same = self.extras.values().filter(|p| **p == first).count();
                assert_eq!(same, 1, "{about}: {:?}", self.extras);
                self.rest();
            }
            Item::Bookmarks | Item::Return => {
                self.rest();
                let page = if matches!(item, Item::Return) { Page::Scenes } else { Page::Bookmarks };
                assert_eq!(self.page(), page, "{about}");
            }
            Item::Open(page) => {
                self.rest();
                assert_eq!(self.page(), page, "{about}");
                self.tab = 0;
            }
            Item::Tab(n) => {
                self.rest();
                assert_eq!(self.page(), Page::Scenes, "{about}");
                let shown = self.first_scene();
                assert_eq!(*self.scenes.entry(n).or_insert_with(|| shown.clone()), shown, "{about}");
                assert_eq!(self.scenes.values().filter(|s| **s == shown).count(), 1, "{about}");
                self.tab = n;
            }
            Item::Audio(n) => {
                self.rest();
                assert!(self.is_ticked((198, place(item).1)), "{about}: row {n} is not ticked");
            }
            Item::Subtitle(n) => {
                self.rest();
                // Choosing one closes the page.
                if self.page() == Page::Bar {
                    self.open_settings();
                }
                let left = if n < 14 { 1106 } else { 1568 };
                assert!(self.is_ticked((left, place(item).1)), "{about}: row {n} is not ticked");
            }
        }
    }

    fn open_settings(&mut self) {
        let (x, y) = place(Item::Open(Page::Settings));
        self.taps += 1;
        let status = self.visit.tap(x, y);
        assert!(matches!(status, PointerStatus::Selected(_)), "settings do not open again: {status:?}");
        self.rest();
        assert_eq!(self.page(), Page::Settings);
    }

    /// Plays until a playlist starts, and returns those before it.
    fn play_until(&mut self, is_last: impl Fn(u32) -> bool) -> Vec<u32> {
        let mut seen = Vec::new();
        for _ in 0..600 {
            self.visit.host.run(Duration::from_millis(100));
            for playlist in self.playlists() {
                if is_last(playlist) {
                    return seen;
                }
                seen.push(playlist);
            }
        }
        panic!("only {seen:?} played");
    }

    /// The film must start, at the chapter if one was chosen (PLAY goes on where it was left).
    /// Then its popup menu leads back.
    fn leave_film(&mut self, chapter: Option<u32>, about: &str) {
        let mut events = Vec::new();
        for _ in 0..300 {
            self.visit.host.run(Duration::from_millis(50));
            events.extend(self.visit.host.take_events());
            if events.iter().any(|e| matches!(e, Event::Playlist(FILM))) {
                break;
            }
        }
        self.visit.host.run(Duration::from_millis(300));
        events.extend(self.visit.host.take_events());
        let film = events.iter().position(|e| matches!(e, Event::Playlist(FILM)));
        let film = &events[film.unwrap_or_else(|| panic!("{about}: no film in {events:?}"))..];
        let from = film.iter().rposition(|e| matches!(e, Event::Seek(_))).unwrap_or(0);
        let begun = film[from..].iter().find_map(|e| if let Event::Chapter(n) = e { Some(*n) } else { None });
        assert!(chapter.is_none() || begun == chapter, "{about}: began at {begun:?}");
        self.visit.host.player.key(Key::POPUP, KeyAction::Click).expect("key");
        self.rest();
        self.taps += 1;
        let (x, y) = place(Item::Home);
        let status = self.visit.tap(x, y);
        assert!(matches!(status, PointerStatus::Selected(_)), "{about}: no way back, {status:?}");
        self.play_until(|p| p == MENU);
        self.rest();
    }
}

/// An item with its surroundings, where a tap still counts.
struct Rect16(i32, i32, i32, i32);

impl Rect16 {
    fn around(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect16 {
        Rect16(x0 - 16, y0 - 16, x1 + 16, y1 + 16)
    }

    fn has(&self, x: i32, y: i32) -> bool {
        (self.0..self.2).contains(&x) && (self.1..self.3).contains(&y)
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn random_taps_never_select_the_wrong_item() {
    let mut tour = Tour::new(menu(), HashMap::new());
    while tour.taps < TAPS {
        tour.tap();
    }
    println!("{} of {} taps missed", tour.misses, tour.taps);
    assert!(tour.misses <= MISSES, "{} of {} taps missed", tour.misses, tour.taps);
}
