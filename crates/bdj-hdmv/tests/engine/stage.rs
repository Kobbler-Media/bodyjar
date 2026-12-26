//! A session showing one authored menu.

use bdj_disc::bdmv::HdmvCommand;
use bdj_hdmv::ig::{Button, Composition, Page};
use bdj_hdmv::registers::psr;
use bdj_hdmv::{HdmvSession, IgTiming, SessionEvent};

use crate::support::cmd;
use crate::support::disc::{bdj, hdmv, index, movie};
use crate::support::ig::{self, Author, Bitmap};

/// One video frame at the 24 fps the menus are authored for.
pub const FRAME: i64 = 3750;
/// Every authored bitmap is a square of this size.
pub const SIZE: u16 = 10;

pub struct Stage {
    pub session: HdmvSession,
    pub now: i64,
}

/// Bitmaps 1-9 are solid squares of palette index 1-9.
pub fn author(composition: Composition) -> Author {
    let palette = |id: u8| {
        let entry = move |i: u8| [i, 235, 128, 128, id * 0x10 + i];
        (id, (1..=9).map(entry).collect())
    };
    Author {
        composition,
        palettes: vec![palette(0), palette(1)],
        bitmaps: (1..=9).map(|c| Bitmap::solid(c.into(), SIZE, SIZE, c)).collect(),
    }
}

/// Buttons 1..=n in a row, linked left and right, at x = 0, 20, 40...
pub fn row(n: u16) -> Vec<Button> {
    (1..=n)
        .map(|id| {
            let mut b = ig::button(id, (id - 1) * 20, 0);
            b.left = id.max(2) - 1;
            b.right = (id + 1).min(n);
            b
        })
        .collect()
}

pub fn with_commands(mut button: Button, commands: Vec<HdmvCommand>) -> Button {
    button.commands = commands.into();
    button
}

impl Stage {
    /// Object 0 loops playlist 1. Object 1 is the target of calls and resumes.
    pub fn new() -> Self {
        Self::with_objects(vec![vec![cmd::play(1), cmd::goto(0)], vec![cmd::resume()]])
    }

    pub fn with_objects(objects: Vec<Vec<HdmvCommand>>) -> Self {
        let index = index(hdmv(0), hdmv(1), vec![hdmv(1), bdj("00007")]);
        let mut session = HdmvSession::new(index, movie(objects));
        session.play_first().unwrap();
        session.take_events();
        Self { session, now: 0 }
    }

    pub fn show(composition: Composition) -> Self {
        let mut stage = Self::new();
        stage.feed(&author(composition));
        stage.session.take_events();
        stage
    }

    pub fn pages(pages: Vec<Page>) -> Self {
        Self::show(ig::composition(pages))
    }

    pub fn feed(&mut self, author: &Author) {
        self.session.begin_ig_stream(IgTiming::Immediate);
        self.feed_more(author);
    }

    pub fn feed_more(&mut self, author: &Author) {
        for payload in author.payloads() {
            self.session.feed_ig(&payload, 0);
        }
    }

    /// Lets `frames` video frames pass without a playback position.
    pub fn wait(&mut self, frames: i64) {
        self.wait_ticks(frames * FRAME);
    }

    pub fn wait_ticks(&mut self, ticks: i64) {
        self.now += ticks;
        self.session.tick(self.now, None);
    }

    /// The palette index showing at a point; palette 1 reads as 0x11-0x19.
    pub fn color(&self, x: u32, y: u32) -> u32 {
        let canvas = self.session.canvas();
        canvas.pixels()[(y * canvas.width() + x) as usize] >> 24
    }

    /// The colors at the first `n` positions of a [`row`].
    pub fn colors(&self, n: u32) -> Vec<u32> {
        (0..n).map(|i| self.color(i * 20, 0)).collect()
    }

    pub fn selected(&self) -> u32 {
        self.session.registers().psr_read(psr::SELECTED_BUTTON)
    }

    pub fn page(&self) -> u32 {
        self.session.registers().psr_read(psr::MENU_PAGE)
    }

    pub fn gpr(&self, reg: u32) -> u32 {
        self.session.registers().gpr_read(reg)
    }

    pub fn events(&mut self) -> Vec<SessionEvent> {
        self.session.take_events()
    }
}
