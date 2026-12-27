//! The disc, from its start to its menu and through what is tapped there.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bodyjar::{Event, Key, KeyAction, LogLevel, Player, PlayerOptions, PointerKind, PointerStatus, Read};
use super::disc_image::disc_image;
use super::screen::{Screen, HEIGHT, WIDTH};

/// There may be logos and trailers before the menu.
const PATIENCE: Duration = Duration::from_secs(90);
const MENU_LANGUAGE: u32 = 18;
const ENGLISH: u32 = u32::from_be_bytes(*b"\0eng");
const STEP: Duration = Duration::from_millis(50);

/// A host that shows no video, so films and logos last as long as reading them takes.
pub struct Host {
    pub player: Player,
    pub screen: Screen,
    /// How long to wait between reads.
    pub rests: Duration,
    /// How much a player with buffers reads at once before it rests for as long as that lasts.
    pub burst: u32,
    reads: u32,
    events: Vec<Event>,
}

impl Host {
    fn open() -> Host {
        let screen = Screen::default();
        let options = PlayerOptions {
            overlay: Some(Box::new(screen.clone())),
            log: Some(Arc::new(|level, line| {
                if level != LogLevel::Info || std::env::var_os("BODYJAR_LOG").is_some() {
                    println!("{level:?} {line}");
                }
            })),
            ..PlayerOptions::default()
        };
        let player = Player::open_path(&disc_image(), options).expect("open");
        player.write_register(MENU_LANGUAGE, ENGLISH, u32::MAX);
        Host { player, screen, rests: Duration::from_millis(1), burst: 1, reads: 0, events: Vec::new() }
    }

    pub fn run(&mut self, time: Duration) {
        let end = Instant::now() + time;
        let mut buf = vec![0; 192 * 32 * 16];
        while Instant::now() < end {
            match self.player.read(&mut buf).expect("read") {
                Read::Event(event) => self.events.push(event),
                Read::Data(_) => {
                    self.reads += 1;
                    if self.reads.is_multiple_of(self.burst) {
                        std::thread::sleep(self.rests * self.burst);
                    }
                }
                Read::Idle => std::thread::sleep(Duration::from_millis(2)),
            }
            if let Some(Event::EndOfTitle | Event::StillTime(_)) = self.events.last() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
}

/// The rest between reads with which a film takes about as long as it should. Menus go by that time too.
pub const REAL_TIME: Duration = Duration::from_millis(18);

pub struct Visit {
    pub host: Host,
    begun: Instant,
}

impl Visit {
    pub fn note(&self, what: &str) {
        println!("[{:7.2}s] {what}", self.begun.elapsed().as_secs_f32());
    }

    pub fn is_painted(&self) -> bool {
        self.host.screen.picture().iter().skip(3).step_by(4).any(|a| *a != 0)
    }

    /// Plays on until something is painted and has stopped changing.
    pub fn settle(&mut self, quiet: Duration) {
        let deadline = Instant::now() + PATIENCE;
        let mut last = Instant::now();
        while last.elapsed() < quiet || !self.is_painted() {
            assert!(Instant::now() < deadline, "the menu does not come to rest");
            self.host.run(STEP);
            if self.host.screen.take_changes() > 0 {
                last = Instant::now();
            }
        }
    }

    pub fn save(&self, name: &str) {
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("touch");
        std::fs::create_dir_all(&out).expect("folder");
        let file = std::fs::File::create(out.join(format!("{name}.png"))).expect("file");
        let mut png = png::Encoder::new(file, WIDTH, HEIGHT);
        png.set_color(png::ColorType::Rgba);
        png.write_header().and_then(|mut w| w.write_image_data(&self.host.screen.picture())).expect("png");
        self.note(&format!("saved {}", out.join(name).display()));
    }

    pub fn tap(&mut self, x: u32, y: u32) -> PointerStatus {
        let begun = Instant::now();
        let ticket = self.host.player.pointer_event(PointerKind::Tap, x, y).expect("a BD-J title");
        while self.host.player.pointer_status(ticket) == PointerStatus::Pending {
            self.host.run(Duration::from_millis(5));
        }
        let status = self.host.player.pointer_status(ticket);
        self.note(&format!("tap {x},{y}: {status:?} after {} ms", begun.elapsed().as_millis()));
        status
    }
}

pub fn menu() -> Visit {
    menu_after(|visit| visit.host.player.key(Key::ENTER, KeyAction::Click).map(drop).expect("key"))
}

/// The main menu, with English chosen by a tap, which teaches steering the arrows of that page.
pub fn tapped_menu() -> Visit {
    menu_after(|visit| assert!(matches!(visit.tap(745, 508), PointerStatus::Selected(_))))
}

/// The disc has just started, and asks for a language.
pub fn language_page() -> Visit {
    let mut visit = Visit { host: Host::open(), begun: Instant::now() };
    visit.host.player.play().expect("play");
    visit.settle(Duration::from_secs(2));
    visit.save("language");
    visit
}

/// The main menu, after `choose_english` left the page that asks for a language.
pub fn menu_after(choose_english: impl FnOnce(&mut Visit)) -> Visit {
    let mut visit = language_page();
    choose_english(&mut visit);
    let deadline = Instant::now() + Duration::from_secs(60);
    while visit.is_painted() {
        assert!(Instant::now() < deadline, "the language page stays");
        visit.host.run(STEP);
    }
    visit.settle(Duration::from_secs(2));
    visit.save("menu");
    visit
}
