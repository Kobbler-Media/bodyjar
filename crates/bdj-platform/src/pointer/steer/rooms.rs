//! A disc whose menu somebody uses with the keys of a remote and with taps in turns: a bar with pages, a
//! page behind one of them that holds nothing but the way back, and a film with a bar like the first.

use super::sim::{Canvas, Style, BLUE, GOLD, HEIGHT, WHITE, WIDTH};
use super::{Cancelled, Eye, Key, Outcome, Stage, Steering};
use crate::awt2d::geom::Rect;

const CYAN: u32 = 0xFF20_D0F0;
/// How long the bar over the film stays after its page.
const BAR_STAYS: u64 = 450;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// Nothing is drawn over the film.
    Closed,
    Bar,
    Settings,
    Scenes,
    /// Opened from the scenes, with one item that leads back to them.
    Marks,
    Extras,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub is_film: bool,
    pub room: Room,
    pub item: usize,
    /// The item of the bar whose page is open.
    opener: usize,
    /// Then the first item over the film says how to go on.
    is_paused: bool,
}

const MORE: usize = 5;
const PLAY: usize = 0;
const HOME: usize = 3;

pub struct Rooms {
    pub now: u64,
    pub at: At,
    /// What ENTER was pressed on.
    pub chosen: Vec<At>,
    /// How often an arrow led to another page.
    turns: usize,
    style: Style,
    latency: u64,
    loads: u64,
    due: Vec<(u64, At)>,
    pixels: Vec<i32>,
    painted: bool,
}

/// The items of a room, with their texts.
fn items(at: At, room: Room) -> Vec<(Rect, usize)> {
    match room {
        Room::Closed => Vec::new(),
        Room::Bar if at.is_film => vec![
            (Rect::xywh(70, 484, 120, 24), if at.is_paused { 1 } else { 11 }),
            (Rect::xywh(250, 484, 150, 24), 2),
            (Rect::xywh(440, 484, 130, 24), 3),
            (Rect::xywh(610, 484, 100, 24), 12),
        ],
        Room::Bar => vec![
            (Rect::xywh(60, 484, 100, 24), 1),
            (Rect::xywh(220, 484, 150, 24), 2),
            (Rect::xywh(420, 484, 130, 24), 3),
            (Rect::xywh(600, 484, 130, 24), 4),
        ],
        Room::Settings => (0..12).map(|n| (Rect::xywh(80 + 380 * (n % 2), 90 + 44 * (n / 2), 220 - 9 * n, 22), 20 + n as usize)).collect(),
        Room::Scenes => (0..5)
            .map(|n| (Rect::xywh(92 + 157 * n, 300, 148, 60), 40 + n as usize))
            .chain([(Rect::xywh(740, 254, 90, 22), 50)])
            .collect(),
        Room::Marks => vec![(Rect::xywh(700, 254, 130, 22), 60)],
        Room::Extras => (0..4).map(|n| (Rect::xywh(640 + 10 * n, 330 + 32 * n, 200 - 10 * n, 22), 70 + n as usize)).collect(),
    }
}

impl Rooms {
    pub fn new(style: Style, latency: u64, loads: u64) -> Rooms {
        let at = At { is_film: false, room: Room::Bar, item: 0, opener: 0, is_paused: false };
        let mut new = Rooms { now: 1000, at, chosen: Vec::new(), turns: 0, style, latency, loads, due: Vec::new(), pixels: vec![0; (WIDTH * HEIGHT) as usize], painted: true };
        new.paint();
        new
    }

    pub fn place(&self, room: Room, item: usize) -> Rect {
        items(self.at, room)[item].0
    }

    /// Somebody presses a key of the remote and looks at what comes of it.
    pub fn remote(&mut self, key: Key) {
        self.key(key);
        self.rest();
    }

    pub fn rest(&mut self) {
        let until = self.due.last().map_or(0, |d| d.0).max(self.now) + 700;
        while self.now < until {
            let _ = self.wait(until);
        }
    }

    fn paint(&mut self) {
        let mut canvas = Canvas { pixels: &mut self.pixels };
        canvas.fill(Rect::new(0, 0, WIDTH, HEIGHT), 0);
        self.painted = true;
        let At { room, item, opener, .. } = self.at;
        if room == Room::Closed {
            return;
        }
        canvas.fill(Rect::new(0, 460, WIDTH, HEIGHT), BLUE);
        let panel = match room {
            Room::Settings => Rect::new(50, 60, 850, 450),
            Room::Scenes | Room::Marks => Rect::new(60, 240, 900, 420),
            Room::Extras => Rect::new(600, 310, 880, 456),
            Room::Bar | Room::Closed => Rect::default(),
        };
        canvas.fill(panel, BLUE);
        if room == Room::Marks {
            (0..3).for_each(|n| canvas.text(Rect::xywh(90, 270 + 40 * n, 160, 18), 80 + n as usize, WHITE));
        }
        let rooms: &[Room] = if room == Room::Bar { &[Room::Bar] } else { &[Room::Bar, room] };
        for shown in rooms {
            for (n, (rect, text)) in items(self.at, *shown).into_iter().enumerate() {
                let is_lit = *shown == room && n == item;
                let is_opener = *shown != room && n == opener;
                match self.style {
                    Style::Bar if is_lit => canvas.fill(rect, GOLD),
                    Style::Frame if is_lit => {
                        canvas.fill(rect, GOLD);
                        canvas.fill(Rect::new(rect.x0 + 3, rect.y0 + 3, rect.x1 - 3, rect.y1 - 3), BLUE);
                    }
                    _ => {}
                }
                let colour = if is_lit && self.style == Style::Colour { GOLD } else if is_opener { CYAN } else { WHITE };
                canvas.text(Rect::new(rect.x0 + 6, rect.y0 + 4, rect.x1 - 6, rect.y1 - 4), text, colour);
            }
        }
    }

    /// The page an item of the bar opens.
    fn page_of(at: At) -> Option<Room> {
        [None, Some(Room::Settings), Some(Room::Scenes), (!at.is_film).then_some(Room::Extras)][at.item]
    }

    fn arrow(at: At, key: Key) -> At {
        let to = |item| At { item, ..at };
        let bar = At { room: Room::Bar, item: at.opener, ..at };
        match (at.room, key, at.item) {
            (Room::Closed, ..) => At { room: Room::Bar, item: 0, ..at },
            (Room::Bar, Key::Down, _) if at.is_film => At { room: Room::Closed, item: 0, ..at },
            (Room::Bar, Key::Left, n) => to((n + 3) % 4),
            (Room::Bar, Key::Right, n) => to((n + 1) % 4),
            (Room::Bar, Key::Up, n) => Rooms::page_of(at).map_or(at, |room| At { room, item: 0, opener: n, ..at }),
            (Room::Settings, Key::Left, n) if n % 2 == 1 => to(n - 1),
            (Room::Settings, Key::Right, n) if n % 2 == 0 => to(n + 1),
            (Room::Settings, Key::Up, n) if n > 1 => to(n - 2),
            (Room::Settings, Key::Down, n) if n < 10 => to(n + 2),
            (Room::Scenes, Key::Down, MORE) => to(4),
            (Room::Scenes, Key::Up, n) if n < MORE => to(MORE),
            (Room::Scenes, Key::Left, n) if n < MORE => to((n + 4) % 5),
            (Room::Scenes, Key::Right, n) if n < MORE => to((n + 1) % 5),
            (Room::Extras, Key::Up, n) if n > 0 => to(n - 1),
            (Room::Extras, Key::Down, n) if n < 3 => to(n + 1),
            (Room::Settings | Room::Scenes | Room::Marks | Room::Extras, Key::Down, _) => bar,
            _ => at,
        }
    }

    fn enter(at: At) -> At {
        let first = |room| At { room, item: 0, ..at };
        match (at.room, at.item) {
            (Room::Bar, PLAY) if !at.is_film => At { is_film: true, is_paused: false, ..first(Room::Closed) },
            (Room::Bar, PLAY) => At { is_paused: !at.is_paused, ..at },
            (Room::Bar, HOME) if at.is_film => At { is_film: false, ..first(Room::Bar) },
            (Room::Bar, n) => Rooms::page_of(at).map_or(at, |room| At { opener: n, ..first(room) }),
            (Room::Scenes, MORE) => first(Room::Marks),
            (Room::Marks, _) => first(Room::Scenes),
            _ => at,
        }
    }

    fn key(&mut self, key: Key) {
        let at = self.due.last().map_or(self.at, |d| d.1);
        let mut soon = self.due.last().map_or(0, |d| d.0).max(self.now) + self.latency;
        let to = match key {
            Key::Popup if at.is_film && at.room == Room::Closed => At { room: Room::Bar, item: 0, ..at },
            Key::Popup if at.is_film => {
                let bar = At { room: Room::Bar, item: at.opener, ..at };
                match at.room {
                    // This page closes by itself, the others with all of the menu.
                    Room::Settings => bar,
                    Room::Bar => At { room: Room::Closed, ..at },
                    _ => {
                        self.due.push((soon, bar));
                        soon += BAR_STAYS;
                        At { room: Room::Closed, ..at }
                    }
                }
            }
            Key::Popup if at.room != Room::Bar => At { room: Room::Bar, item: at.opener, ..at },
            Key::Popup => at,
            Key::Enter => {
                if at.room != Room::Closed {
                    self.chosen.push(at);
                }
                Rooms::enter(at)
            }
            _ => {
                let to = Rooms::arrow(at, key);
                self.turns += usize::from(to.room != at.room);
                to
            }
        };
        if to != at {
            let loads = if to.room != at.room && ![Room::Bar, Room::Closed].contains(&to.room) { self.loads } else { 0 };
            self.due.push((soon + loads, to));
        }
    }
}

impl Stage for Rooms {
    fn now(&self) -> u64 {
        self.now
    }

    fn wait(&mut self, until: u64) -> Result<(), Cancelled> {
        match self.due.first() {
            Some((at, _)) if *at <= until => {
                let (at, shown) = self.due.remove(0);
                self.now = at.max(self.now);
                self.at = shown;
                self.paint();
            }
            _ => self.now = until.max(self.now + 1),
        }
        Ok(())
    }

    fn show(&mut self, eye: &mut Eye) {
        if std::mem::take(&mut self.painted) {
            eye.look(&self.pixels, &[Rect::new(0, 0, WIDTH, HEIGHT)], self.now);
        }
    }

    fn press(&mut self, key: Key, eye: &mut Eye, expected: &mut dyn FnMut(&Eye) -> bool) -> Result<bool, Cancelled> {
        self.show(eye);
        if !expected(eye) {
            return Ok(false);
        }
        self.now += 1;
        self.key(key);
        Ok(true)
    }
}

mod tests {
    use super::super::tests::{in_parallel, middle, seeds, Rng};
    use super::*;

    const STEPS: usize = 30;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Verdict {
        Hit,
        Miss,
        /// Nothing was selected, but another page is open now.
        Astray,
        /// Something else was selected.
        Wrong,
    }

    fn remote(sim: &mut Rooms, steering: &mut Steering, keys: &[Key]) {
        for key in keys {
            sim.remote(*key);
        }
        steering.was_overtaken();
        sim.chosen.clear();
    }

    /// Taps an item of what is shown, or where nothing is.
    fn tap(sim: &mut Rooms, steering: &mut Steering, item: Option<(Room, usize)>, at: (i32, i32)) -> (Verdict, Result<Outcome, Cancelled>) {
        let before = sim.at;
        let outcome = steering.tap(sim, at);
        sim.rest();
        let chosen = std::mem::take(&mut sim.chosen);
        let is_selected = matches!(outcome, Ok(Outcome::Selected(_)));
        let verdict = match (item, &chosen[..]) {
            (Some(item), [one]) if (one.room, one.item) == item && is_selected => Verdict::Hit,
            (None, []) if sim.at.room == before.room => Verdict::Hit,
            (Some(_), []) if [before.room, Room::Closed].contains(&sim.at.room) => Verdict::Miss,
            (_, []) => Verdict::Astray,
            _ => Verdict::Wrong,
        };
        (verdict, outcome)
    }

    const STYLES: [Style; 3] = [Style::Colour, Style::Bar, Style::Frame];
    const PACES: [(u64, u64); 5] = [(2, 0), (40, 60), (120, 300), (250, 600), (40, 650)];

    enum Act {
        Keys(&'static [Key]),
        Tap(Room, usize),
    }

    fn play(acts: &[Act], start: impl Fn(&mut Rooms)) {
        for style in STYLES {
            for (latency, loads) in PACES {
                let mut sim = Rooms::new(style, latency, loads);
                let mut steering = Steering::new(WIDTH, HEIGHT);
                start(&mut sim);
                for (n, act) in acts.iter().enumerate() {
                    match *act {
                        Act::Keys(keys) => remote(&mut sim, &mut steering, keys),
                        Act::Tap(room, item) => {
                            let (from, began) = (sim.at, sim.now);
                            // Up was of use on the page before.
                            (0..20).for_each(|_| steering.pace.reacted(Key::Up, 5));
                            sim.turns = 0;
                            let r = sim.place(room, item);
                            let at = (r.x0 + r.width() * 3 / 10, r.y0 - 4);
                            let found = tap(&mut sim, &mut steering, Some((room, item)), at);
                            let about = format!("{style:?} {latency} {loads}, {n}: {room:?} {item} from {from:?} to {:?}", sim.at);
                            assert_eq!(found.0, Verdict::Hit, "{about} in {} ms: {:?}", sim.now - began, found.1);
                            assert!(from.room != Room::Bar || sim.turns == 0, "{about}: {} pages on the way", sim.turns);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_item_lit_since_a_key_closed_its_page_opens_it_again() {
        let acts = [
            Act::Keys(&[Key::Right, Key::Right, Key::Enter]),
            Act::Tap(Room::Scenes, MORE),
            Act::Keys(&[Key::Down]),
            Act::Tap(Room::Bar, 2),
            Act::Keys(&[Key::Down, Key::Right]),
            Act::Tap(Room::Bar, 2),
        ];
        play(&acts, |_| ());
    }

    #[test]
    fn a_page_that_closes_alone_says_nothing_about_the_others() {
        let acts = [
            Act::Keys(&[Key::Popup]),
            Act::Tap(Room::Bar, 1),
            Act::Tap(Room::Bar, 2),
            Act::Tap(Room::Bar, HOME),
            Act::Keys(&[Key::Enter, Key::Popup]),
            Act::Tap(Room::Bar, 2),
            Act::Tap(Room::Bar, 1),
            Act::Tap(Room::Bar, 2),
            Act::Tap(Room::Bar, HOME),
        ];
        play(&acts, |sim| sim.at = At { is_film: true, room: Room::Closed, ..sim.at });
    }

    fn walk(seed: usize) -> (usize, usize, Vec<String>) {
        let mut rng = Rng(seed as u32 * 31 + 5);
        let style = [Style::Colour, Style::Bar, Style::Frame][rng.below(3)];
        let (latency, loads) = ([2, 40, 120][rng.below(3)], [0, 60, 300][rng.below(3)]);
        let mut sim = Rooms::new(style, latency, loads);
        let mut steering = Steering::new(WIDTH, HEIGHT);
        let (mut taps, mut misses, mut wrong) = (0, 0, Vec::new());
        for _ in 0..STEPS {
            if sim.at.room == Room::Closed {
                remote(&mut sim, &mut steering, &[Key::Popup]);
                continue;
            }
            if rng.below(2) == 0 {
                let keys: Vec<Key> = (0..=rng.below(5)).map(|_| match rng.below(12) {
                    0 => Key::Popup,
                    1 | 2 => Key::Enter,
                    n => super::super::key::ARROWS[n % 4],
                }).collect();
                remote(&mut sim, &mut steering, &keys);
                continue;
            }
            let room = if rng.below(4) == 0 { Room::Bar } else { sim.at.room };
            let item = rng.below(items(sim.at, room).len());
            let is_on_item = rng.below(10) > 0;
            let r = sim.place(room, item);
            let at = if is_on_item { (r.x0 + 8 + rng.below(r.width() as usize - 16) as i32, middle(r).1) } else { (300, 30) };
            let from = sim.at;
            let (verdict, outcome) = tap(&mut sim, &mut steering, is_on_item.then_some((room, item)), at);
            taps += 1;
            misses += usize::from([Verdict::Miss, Verdict::Astray].contains(&verdict));
            if verdict != Verdict::Hit && std::env::var_os("STEER_LOG").is_some() {
                println!("seed {seed} {style:?} {latency} {loads}: {room:?} {item} {is_on_item} from {from:?} to {:?}: {verdict:?} {outcome:?}", sim.at);
            }
            if verdict == Verdict::Wrong {
                wrong.push(format!("seed {seed} {style:?} {latency} {loads}: {room:?} {item} {is_on_item} at {at:?} from {from:?} to {:?}: {outcome:?}", sim.at));
            }
        }
        (taps, misses, wrong)
    }

    #[test]
    fn taps_work_between_the_keys_of_a_remote() {
        let found = in_parallel(4 * seeds(), walk);
        let (taps, misses) = found.iter().fold((0, 0), |(t, m), f| (t + f.0, m + f.1));
        let wrong: Vec<&str> = found.iter().flat_map(|f| &f.2).map(String::as_str).collect();
        println!("{taps} taps: {misses} misses, {} wrong", wrong.len());
        assert!(wrong.is_empty(), "{} of {taps} wrong:\n{}", wrong.len(), wrong.join("\n"));
        assert!(misses * 100 <= taps, "{misses} of {taps} missed");
    }
}
