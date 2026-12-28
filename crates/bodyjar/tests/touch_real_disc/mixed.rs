//! Taps mixed with the keys of a remote, over the main menu and over the film.
//!
//! What counts is what the disc did, not what steering says it did.

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use bodyjar::{Event, Key, KeyAction, PointerStatus};

use super::tour::{place, Item, Page, Rng, Tour, FILM, MENU};
use super::language::{tap_nowhere, NOWHERE};
use super::visit::{menu, menu_after, tapped_menu, REAL_TIME};

const SEEDS: u32 = 32;
const STEPS: u32 = 24;
const AT_ONCE: u32 = 6;
/// Of a hundred taps on items. A wrong pick is worse than a miss, as the keys of the remote are left.
const MISSES: u32 = 10;
const WRONG: u32 = 1;
const QUICK: Duration = Duration::from_millis(1);
/// How long a rest between reads of the menu is, and how many reads there are at once: as fast as it
/// goes, as a player plays it, and as one does that fills its buffers now and then.
const PACES: [(Duration, u32); 3] = [(QUICK, 1), (REAL_TIME, 1), (REAL_TIME, 40)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Hit,
    Miss,
    /// Something else was selected, or another page is open now.
    Wrong,
}

#[derive(Default)]
struct Count {
    taps: u32,
    misses: u32,
    wrong: u32,
    took: Vec<Duration>,
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Count { taps, misses, wrong, .. } = self;
        let mut took = self.took.clone();
        took.sort_unstable();
        let median = took.get(took.len() / 2).copied().unwrap_or_default();
        write!(f, "{taps} taps: {} hits, {misses} misses, {wrong} wrong; half take less than {median:?}", taps - misses - wrong)
    }
}

impl Count {
    fn add(&mut self, other: Count) {
        self.taps += other.taps;
        self.misses += other.misses;
        self.wrong += other.wrong;
        self.took.extend(other.took);
    }
}

struct Walk {
    tour: Tour,
    rng: Rng,
    prefers_film: bool,
    playing: u32,
    /// The scenes pages, found with keys only.
    scenes: Vec<Vec<u8>>,
    subtitle: Option<u32>,
    pace: (Duration, u32),
    languages: Count,
    menu: Count,
    film: Count,
    heads: Count,
    report: Vec<String>,
}

/// What can be seen and heard before and after a tap.
struct Seen {
    page: Page,
    playing: u32,
    tab: Option<usize>,
}

impl Walk {
    fn new(seed: u32) -> Walk {
        let pace = PACES[seed as usize / 2 % PACES.len()];
        let (mut languages, mut report) = (Count::default(), Vec::new());
        let visit = match seed % 4 {
            0 | 2 => menu(),
            1 => tapped_menu(),
            _ => menu_after(|visit| {
                (visit.host.rests, visit.host.burst) = pace;
                for n in 0..3 {
                    languages.taps += 1;
                    match tap_nowhere(visit, NOWHERE[(seed as usize / 4 + n * 2) % NOWHERE.len()]) {
                        Ok(took) => languages.took.push(took),
                        Err(e) => {
                            languages.wrong += 1;
                            report.push(e);
                        }
                    }
                }
                assert!(matches!(visit.tap(745, 508), PointerStatus::Selected(_)));
                (visit.host.rests, visit.host.burst) = PACES[0];
            }),
        };
        let mut walk = Walk {
            tour: Tour::new(visit, Default::default()),
            rng: Rng::new(seed * 7919 + 1),
            prefers_film: seed % 4 < 2,
            playing: MENU,
            scenes: Vec::new(),
            subtitle: None,
            pace,
            languages,
            menu: Count::default(),
            film: Count::default(),
            heads: Count::default(),
            report,
        };
        for key in [Key::RIGHT, Key::RIGHT, Key::ENTER] {
            walk.key(key);
        }
        for tab in 0..3 {
            walk.scenes.push(walk.tour.first_scene());
            (0..if tab < 2 { 5 } else { 0 }).for_each(|_| walk.key(Key::RIGHT));
        }
        walk.key(Key::POPUP);
        walk
    }

    fn key(&mut self, key: Key) {
        self.tour.visit.host.player.key(key, KeyAction::Click).expect("key");
        self.rest();
    }

    /// Plays on until the picture stops changing, and through whatever is neither the menu nor the film.
    fn rest(&mut self) -> Vec<Event> {
        let mut all = Vec::new();
        let until = Instant::now() + Duration::from_secs(120);
        let mut last = Instant::now();
        let mut started = 0;
        while last.elapsed() < Duration::from_millis(700) || ![FILM, MENU].contains(&self.playing) {
            assert!(Instant::now() < until, "{} plays on", self.playing);
            let host = &mut self.tour.visit.host;
            (host.rests, host.burst) = match self.playing {
                FILM => (REAL_TIME, self.pace.1),
                MENU => self.pace,
                _ => PACES[0],
            };
            host.run(Duration::from_millis(40));
            let events = host.take_events();
            for event in &events {
                if let Event::Playlist(n) = event {
                    (self.playing, last) = (*n, Instant::now());
                    started += 1;
                }
            }
            all.extend(events);
            if self.tour.visit.host.screen.take_changes() > 0 {
                last = Instant::now();
            }
            // The menu takes a while to come up.
            if started > 0 && self.playing == MENU && !self.tour.visit.is_painted() {
                last = Instant::now();
            }
        }
        all
    }

    fn see(&self) -> Seen {
        let page = self.tour.page();
        let scene = (page == Page::Scenes).then(|| self.tour.first_scene());
        Seen { page, playing: self.playing, tab: scene.and_then(|s| self.scenes.iter().position(|t| *t == s)) }
    }

    fn choose(&mut self, seen: &Seen) -> Item {
        let is_film = seen.playing == FILM;
        if self.rng.below(12) == 0 {
            return Item::Nothing;
        }
        if seen.page == Page::Bar || self.rng.below(3) == 0 {
            if !is_film && self.prefers_film && self.rng.below(2) == 0 {
                return Item::Play;
            }
            return match self.rng.below(4) {
                0 if is_film => Item::Pause,
                0 if self.prefers_film => Item::Play,
                0 => Item::Open(Page::Extras),
                1 => Item::Open(Page::Settings),
                2 => Item::Open(Page::Scenes),
                _ if is_film => Item::Home,
                _ => Item::Open(Page::Extras),
            };
        }
        match seen.page {
            Page::Settings if self.rng.below(2) == 0 => Item::Audio(self.rng.below(15)),
            Page::Settings => Item::Subtitle(self.rng.below(17)),
            Page::Bookmarks => Item::Return,
            Page::Scenes if self.rng.below(4) == 0 => Item::Head(self.rng.below(2) == 0),
            Page::Scenes if self.rng.below(2) == 0 => Item::Bookmarks,
            Page::Scenes if self.rng.below(2) == 0 => Item::Tab(self.rng.below(3)),
            Page::Scenes => {
                let tab = seen.tab.unwrap_or(0) as u32;
                Item::Chapter(tab * 5 + 1 + self.rng.below(if tab == 2 { 2 } else { 5 }))
            }
            _ => Item::Extra(self.rng.below(5)),
        }
    }

    fn step(&mut self) {
        if self.playing == FILM && self.tour.page() == Page::Gone {
            return self.key(Key::POPUP);
        }
        if self.rng.below(2) == 0 {
            for _ in 0..=self.rng.below(4) {
                let keys = [Key::RIGHT, Key::DOWN, Key::LEFT, Key::UP];
                let key = match self.rng.below(12) {
                    0 => Key::POPUP,
                    1 | 2 => Key::ENTER,
                    n => keys[n as usize % 4],
                };
                self.key(key);
                self.report.push(format!("{key:?}"));
            }
            return;
        }
        self.tap();
    }

    fn tap(&mut self) {
        let before = self.see();
        if before.page == Page::Gone {
            return;
        }
        let item = self.choose(&before);
        let (x, y) = if before.playing == FILM { over_film(item) } else { place(item) };
        let (dx, dy) = match item {
            // A finger misses something so small.
            Item::Head(is_next) => {
                let inwards = self.rng.below(33) as i32 - 8;
                (if is_next { -inwards } else { inwards }, self.rng.below(49) as i32 - 24)
            }
            _ => (self.rng.below(17) as i32 - 8, self.rng.below(9) as i32 - 4),
        };
        let (x, y) = (x.saturating_add_signed(dx), y.saturating_add_signed(dy));
        let begun = Instant::now();
        let status = self.tour.visit.tap(x, y);
        let took = begun.elapsed();
        let events = self.rest();
        let after = self.see();
        let verdict = self.judge(item, status, &before, &after, &events, (x, y));
        let line = format!(
            "{item:?} at {x},{y} of {:?} over {}: {status:?} in {took:?}, then {:?} {:?} over {}: {verdict:?}",
            before.page, before.playing, after.page, after.tab, after.playing
        );
        println!("{line}");
        self.report.push(line);
        if matches!(item, Item::Nothing) {
            assert_ne!(verdict, Verdict::Miss);
            if verdict == Verdict::Hit {
                return;
            }
        }
        let count = match item {
            Item::Head(_) => &mut self.heads,
            _ if before.playing == FILM => &mut self.film,
            _ => &mut self.menu,
        };
        count.taps += 1;
        match verdict {
            Verdict::Hit => count.took.push(took),
            Verdict::Miss => count.misses += 1,
            Verdict::Wrong => count.wrong += 1,
        }
    }

    fn judge(&mut self, item: Item, status: PointerStatus, before: &Seen, after: &Seen, events: &[Event], at: (u32, u32)) -> Verdict {
        let started: Vec<u32> = events.iter().filter_map(|e| if let Event::Playlist(n) = e { Some(*n) } else { None }).collect();
        let is_selected = matches!(status, PointerStatus::Selected(_));
        let is_on = matches!(status, PointerStatus::Selected(r)
            if (r.x0 - 16..r.x1 + 16).contains(&(at.0 as i32)) && (r.y0 - 16..r.y1 + 16).contains(&(at.1 as i32)));
        let is_there = |page| is_selected && after.page == page && started.is_empty();
        let is_seek = events.iter().any(|e| matches!(e, Event::Seek(_)));
        let reached = |n: u32| {
            let from = events.iter().rposition(|e| matches!(e, Event::Seek(_))).unwrap_or(0);
            let chapter = events[from..].iter().find_map(|e| if let Event::Chapter(n) = e { Some(*n) } else { None });
            // A film that is paused goes there without saying so.
            chapter.map_or(is_seek && before.playing == FILM, |c| c == n)
        };
        let is_done = match item {
            Item::Nothing => !is_selected && started.is_empty() && after.page == before.page,
            Item::Head(is_next) => {
                let next = before.tab.map(|t| (t + if is_next { 1 } else { 2 }) % 3);
                !is_selected && started.is_empty() && after.page == before.page && after.tab == next
            }
            Item::Play => is_on && started.contains(&FILM),
            Item::Home => is_on && started.contains(&MENU),
            Item::Pause => is_on && started.is_empty() && matches!(after.page, Page::Bar | Page::Gone),
            Item::Open(page) => is_there(page),
            Item::Bookmarks => is_there(Page::Bookmarks),
            Item::Return => is_there(Page::Scenes),
            Item::Tab(n) => is_there(Page::Scenes) && after.tab == Some(n as usize),
            Item::Chapter(n) => is_on && reached(n) && (before.playing == FILM || started.contains(&FILM)),
            Item::Extra(_) => is_on && started.iter().any(|p| ![FILM, MENU].contains(p)),
            Item::Audio(_) => is_on && self.tour.is_ticked((198, at.1)),
            Item::Subtitle(n) => {
                self.subtitle = is_selected.then_some(n);
                is_on && after.page != before.page
            }
        };
        let is_turned = matches!(item, Item::Head(_)) && after.tab != before.tab;
        let is_untouched = !is_selected && !is_turned && started.is_empty() && (after.page == before.page || after.page == Page::Gone);
        match (is_done, is_untouched) {
            (true, _) => Verdict::Hit,
            (_, true) if !matches!(item, Item::Nothing) => Verdict::Miss,
            _ => Verdict::Wrong,
        }
    }

    /// The subtitles chosen before close their page, so they are seen when it is open again.
    fn check_subtitle(&mut self) {
        if self.tour.page() != Page::Settings {
            return;
        }
        let Some(n) = self.subtitle.take() else { return };
        let left = if n < 14 { 1106 } else { 1568 };
        if !self.tour.is_ticked((left, place(Item::Subtitle(n)).1)) {
            self.report.push(format!("row {n} of the subtitles is not ticked: Wrong"));
            self.menu.wrong += 1;
        }
    }
}

fn over_film(item: Item) -> (u32, u32) {
    match item {
        Item::Open(Page::Settings) => (800, 964),
        Item::Open(_) => (1196, 964),
        Item::Home => (1540, 964),
        _ => place(item),
    }
}

fn walk(seed: u32) -> ([Count; 4], Vec<String>) {
    let mut walk = Walk::new(seed);
    for _ in 0..STEPS {
        walk.step();
        walk.check_subtitle();
    }
    ([walk.languages, walk.menu, walk.film, walk.heads], walk.report)
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO; takes minutes"]
fn taps_work_between_the_keys_of_a_remote() {
    let next = AtomicU32::new(0);
    let mut counts: [Count; 4] = Default::default();
    std::thread::scope(|scope| {
        let work = || {
            let seeds = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed)).take_while(|n| *n < SEEDS);
            seeds.map(|seed| (seed, walk(seed))).collect::<Vec<_>>()
        };
        let threads: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(work)).collect();
        for (seed, (found, report)) in threads.into_iter().flat_map(|t| t.join().expect("walk")) {
            if found.iter().any(|c| c.wrong + c.misses > 0) {
                println!("--- seed {seed}\n{}", report.join("\n"));
            }
            counts.iter_mut().zip(found).for_each(|(all, c)| all.add(c));
        }
    });
    for (name, count) in ["nowhere", "menu", "film", "arrow heads"].iter().zip(&counts) {
        println!("{name}: {count}");
    }
    for count in counts {
        assert!(count.wrong * 100 <= count.taps * WRONG, "{count}");
        assert!(count.misses * 100 <= count.taps * MISSES, "{count}");
    }
}
