//! The interface a player drives. Every method runs the VM as far as it can go and returns without
//! blocking. Afterwards collect [`HdmvSession::take_events`] and [`HdmvSession::take_dirty`].

mod event;

use std::collections::VecDeque;

use bdj_disc::bdmv::{IndexFile, MovieObjectFile};

use crate::canvas::{Canvas, Rect};
use crate::ig::{Assembler, ColorMatrix, DisplaySet};
use crate::menu::{Key, Menu, MenuButton};
use crate::registers::{psr, RegisterFile};
use crate::uo::{UoMask, UserOp};
use crate::vm::{HdmvEvent, HdmvVm, HdmvVmError};

pub use event::{MenuState, PlayFrom, SecondaryStreams, SessionEvent, SubtitleStream};
use event::StreamRegisters;

/// Button programs run back to back in one call before the disc is taken to be
/// stuck, as when auto-action buttons keep triggering each other.
const MAX_BUTTON_PROGRAMS: usize = 256;
const NO_SOUND: u8 = 0xff;

/// When the display sets of an IG stream become visible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IgTiming {
    /// At their PTS on the playback clock: streams muxed with the video.
    #[default]
    AtPts,
    /// As soon as they are complete: preloaded out-of-mux sub-paths.
    Immediate,
}

/// Where playback is, reported by the host so that discs can read it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub play_item: u32,
    /// Chapter number, 0xffff when unknown.
    pub chapter: u32,
    /// Presentation time in 45 kHz ticks, as PSR8 holds it.
    pub time_45k: u32,
}

#[derive(Debug)]
pub struct HdmvSession {
    vm: HdmvVm,
    menu: Menu,
    assembler: Assembler,
    timing: IgTiming,
    /// Decoded display sets waiting for their PTS.
    waiting: VecDeque<DisplaySet>,
    pts: Option<i64>,
    playlist_open: bool,
    streams: StreamRegisters,
    menu_state: MenuState,
    events: VecDeque<SessionEvent>,
}

impl HdmvSession {
    pub fn new(index: IndexFile, movie: MovieObjectFile) -> Self {
        Self::with_registers(index, movie, RegisterFile::new())
    }

    /// Runs on registers shared with playback and the BD-J side.
    pub fn with_registers(index: IndexFile, movie: MovieObjectFile, regs: RegisterFile) -> Self {
        let vm = HdmvVm::with_registers(index, movie, regs);
        let streams = StreamRegisters::read(vm.registers());
        Self {
            vm,
            menu: Menu::default(),
            assembler: Assembler::default(),
            timing: IgTiming::default(),
            waiting: VecDeque::new(),
            pts: None,
            playlist_open: false,
            streams,
            menu_state: MenuState::default(),
            events: VecDeque::new(),
        }
    }

    /// Seeds the disc's random numbers. Without it every session repeats.
    pub fn seed_random(&mut self, seed: u64) {
        self.vm.seed_random(seed);
    }

    /// Overrides the YCbCr matrix, for menus over BT.2020 video.
    pub fn set_color_matrix(&mut self, matrix: Option<ColorMatrix>) {
        self.menu.set_color_matrix(matrix);
        self.menu.render();
    }

    pub fn registers(&self) -> &RegisterFile {
        self.vm.registers()
    }

    /// Changes registers from the host, for player settings (languages, region,
    /// parental level) or streams the user picked. No events are sent back.
    pub fn update_registers(&mut self, change: impl FnOnce(&mut RegisterFile)) {
        change(self.vm.registers_mut());
        self.streams = StreamRegisters::read(self.vm.registers());
    }

    /// Starts the disc.
    pub fn play_first(&mut self) -> Result<(), HdmvVmError> {
        self.enter_title(0xffff)
    }

    /// Starts a title: 1-based, or 0 for the top menu without resume.
    pub fn play_title(&mut self, title: u32) -> Result<(), HdmvVmError> {
        self.enter_title(title)
    }

    /// The remote's menu button: opens the top menu, keeping the playlist so
    /// that the disc can resume it. Returns `false` where the disc forbids it.
    pub fn menu_call(&mut self) -> Result<bool, HdmvVmError> {
        if self.forbids(UserOp::MenuCall) {
            return Ok(false);
        }
        self.open_top_menu()?;
        Ok(true)
    }

    /// [`Self::menu_call`] whether the disc allows it or not.
    pub fn open_top_menu(&mut self) -> Result<(), HdmvVmError> {
        if !self.vm.have_top_menu() {
            return Err(HdmvVmError::MissingTopMenu);
        }
        self.menu.save_page();
        self.vm.suspend_playlist();
        self.enter_title(0)
    }

    /// Whether the current object or menu page forbids a user operation. The
    /// playlist and play item have masks of their own, which the host holds.
    pub fn forbids(&self, op: UserOp) -> bool {
        let by_object = self.vm.current_object().is_some_and(|o| match op {
            UserOp::MenuCall => o.menu_call_mask,
            UserOp::TitleSearch => o.title_search_mask,
            _ => false,
        });
        by_object || self.menu.uo_mask().forbids(op)
    }

    /// The visible menu page's whole mask table.
    pub fn page_uo_mask(&self) -> UoMask {
        self.menu.uo_mask()
    }

    fn enter_title(&mut self, title: u32) -> Result<(), HdmvVmError> {
        self.vm.enter_title(title)?;
        self.settle();
        Ok(())
    }

    /// Advances time, in 90 kHz ticks. `now` is any monotonic clock and must
    /// keep running while playback is paused or still, because it drives
    /// animations and timers. `pts` is the playback position, if any.
    pub fn tick(&mut self, now: i64, pts: Option<i64>) {
        self.pts = pts;
        self.menu.tick(now, pts, self.vm.registers_mut());
        self.vm.tick(now);
        self.present_due();
        self.settle();
    }

    /// Call when the playlist from [`SessionEvent::PlayPlaylist`] ran to its
    /// end, or could not be opened. Not needed after `StopPlaylist`.
    pub fn on_playlist_end(&mut self) {
        self.playlist_open = false;
        self.waiting.clear();
        if self.vm.resume_after_playlist().is_ok() {
            self.settle();
        }
    }

    /// Reports the playback position into PSR5, PSR7 and PSR8.
    pub fn set_position(&mut self, position: Position) {
        let regs = self.vm.registers_mut();
        regs.psr_write(psr::PLAY_ITEM, position.play_item);
        regs.psr_write(psr::CHAPTER, position.chapter);
        regs.psr_write(psr::TIME, position.time_45k);
    }

    /// Call when a new IG stream starts, or the current one restarts after a
    /// seek. The menu on screen stays until the next display set.
    pub fn begin_ig_stream(&mut self, timing: IgTiming) {
        self.assembler = Assembler::default();
        self.timing = timing;
        self.waiting.clear();
    }

    /// Feeds one PES payload (the bytes after the PES header) and its PTS.
    pub fn feed_ig(&mut self, payload: &[u8], pts: i64) {
        let decoded = self.assembler.push(payload, pts);
        self.events.extend(decoded.errors.iter().map(|e| SessionEvent::Problem(e.to_string())));
        if !decoded.sets.is_empty() {
            self.waiting.extend(decoded.sets);
            self.present_due();
            self.settle();
        }
    }

    fn present_due(&mut self) {
        while let Some(set) = self.waiting.front() {
            let due = match self.timing {
                IgTiming::Immediate => true,
                IgTiming::AtPts => self.pts.is_some_and(|pts| pts >= set.pts),
            };
            if !due {
                break;
            }
            if let Some(set) = self.waiting.pop_front() {
                self.menu.present(set, self.vm.registers_mut());
            }
        }
    }

    /// Handles a key. Returns whether the menu used it.
    pub fn key(&mut self, key: Key) -> bool {
        self.input(|menu, regs| menu.key(key, regs))
    }

    /// Selects the button with a number, for multi-digit entry.
    pub fn select_number(&mut self, number: u16) -> bool {
        self.input(|menu, regs| menu.select_number(number, regs))
    }

    /// Moves the selection to the button under a point, in graphics-plane
    /// pixels. Returns whether there is a button.
    pub fn select_at(&mut self, x: u32, y: u32) -> bool {
        self.input(|menu, regs| menu.select_at(x, y, regs))
    }

    /// Activates the button under a point: a click or a tap.
    pub fn activate_at(&mut self, x: u32, y: u32) -> bool {
        self.input(|menu, regs| menu.activate_at(x, y, regs))
    }

    /// The selectable buttons on screen, for a host with its own touch UI.
    /// Where rects overlap, later ones are on top.
    pub fn buttons(&self) -> Vec<MenuButton> {
        self.menu.buttons()
    }

    fn input(&mut self, act: impl FnOnce(&mut Menu, &mut RegisterFile) -> bool) -> bool {
        let used = act(&mut self.menu, self.vm.registers_mut());
        self.settle();
        used
    }

    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        self.events.drain(..).collect()
    }

    pub fn menu_state(&self) -> MenuState {
        self.menu_state
    }

    /// The overlay. See [`Canvas`] for the pixel format.
    pub fn canvas(&self) -> &Canvas {
        self.menu.canvas()
    }

    pub fn repaint(&mut self) {
        self.menu.canvas_mut().repaint();
    }

    /// The overlay areas that changed since the last call.
    pub fn take_dirty(&mut self) -> Vec<Rect> {
        self.menu.canvas_mut().take_dirty()
    }

    /// Runs movie objects and button programs until only the host can make
    /// progress, then repaints.
    fn settle(&mut self) {
        let mut stuck = true;
        for _ in 0..MAX_BUTTON_PROGRAMS {
            self.run_vm();
            let Some(commands) = self.menu.take_commands() else {
                stuck = false;
                break;
            };
            self.vm.run_buttons(commands);
        }
        if stuck {
            self.problem("the menu keeps triggering its own buttons");
        }
        self.finish();
    }

    fn run_vm(&mut self) {
        loop {
            let polled = self.vm.poll();
            self.report_streams();
            match polled {
                Ok(Some(event)) => self.on_vm_event(event),
                Ok(None) => break,
                Err(e) => self.problem(e),
            }
        }
        for message in self.vm.take_crit() {
            self.problem(message);
        }
    }

    fn on_vm_event(&mut self, event: HdmvEvent) {
        match event {
            HdmvEvent::PlayPl { pl_ref, playitem, mark } => {
                let from = match (playitem, mark) {
                    (Some(item), _) => PlayFrom::PlayItem(item),
                    (_, Some(mark)) => PlayFrom::Mark(mark),
                    _ => PlayFrom::Start,
                };
                self.vm.registers_mut().psr_write(psr::PLAYLIST, pl_ref);
                self.open_playlist(pl_ref, from);
            }
            HdmvEvent::ResumePlaylist => {
                self.stop_playlist();
                let regs = self.vm.registers();
                let from = PlayFrom::Resume {
                    play_item: regs.psr_read(psr::PLAY_ITEM),
                    time_45k: regs.psr_read(psr::TIME),
                };
                self.open_playlist(regs.psr_read(psr::PLAYLIST), from);
                self.menu.restore_next();
            }
            HdmvEvent::JumpTitle { .. } => {
                self.menu.forget_saved_page();
                self.stop_playlist();
            }
            HdmvEvent::CallTitle { .. } | HdmvEvent::CallObject { .. } => self.menu.save_page(),
            HdmvEvent::JumpObject { .. } | HdmvEvent::Resume | HdmvEvent::TerminatePlaylist => {
                self.stop_playlist()
            }
            HdmvEvent::LandedBdjo { title, bdjo_name } => {
                self.stop_playlist();
                self.events.push_back(SessionEvent::StartBdj { title, bdjo_name });
            }
            HdmvEvent::LinkPlayItem(item) => {
                self.events.push_back(SessionEvent::SeekPlayItem(item))
            }
            HdmvEvent::LinkMark(mark) => self.events.push_back(SessionEvent::SeekMark(mark)),
            HdmvEvent::Still(on) => self.events.push_back(SessionEvent::Still(on)),
            HdmvEvent::SetButtonPage(target) => {
                self.menu.set_button_page(target, self.vm.registers_mut())
            }
            HdmvEvent::EnableButton(id) => {
                self.menu.enable_button(id, self.vm.registers_mut())
            }
            HdmvEvent::DisableButton(id) => {
                self.menu.disable_button(id, self.vm.registers_mut())
            }
            HdmvEvent::PopupOff => self.menu.popup_off(),
            HdmvEvent::ButtonEnd => self.menu.commands_done(self.vm.registers_mut()),
            HdmvEvent::End => self.events.push_back(SessionEvent::ObjectEnded),
        }
    }

    fn open_playlist(&mut self, playlist: u32, from: PlayFrom) {
        self.close_menu();
        self.playlist_open = true;
        self.events.push_back(SessionEvent::PlayPlaylist { playlist, from });
    }

    fn stop_playlist(&mut self) {
        self.close_menu();
        if std::mem::take(&mut self.playlist_open) {
            self.events.push_back(SessionEvent::StopPlaylist);
        }
    }

    fn close_menu(&mut self) {
        self.menu.reset();
        self.begin_ig_stream(IgTiming::default());
    }

    fn report_streams(&mut self) {
        let current = StreamRegisters::read(self.vm.registers());
        current.changes_since(&self.streams, &mut self.events);
        self.streams = current;
    }

    fn finish(&mut self) {
        self.menu.render();
        let sounds = self.menu.take_sounds().into_iter().filter(|&s| s != NO_SOUND);
        self.events.extend(sounds.map(SessionEvent::SoundEffect));
        let state = MenuState {
            visible: self.menu.is_visible(),
            popup_available: self.menu.is_popup(),
        };
        if state != self.menu_state {
            self.menu_state = state;
            self.events.push_back(SessionEvent::Menu(state));
        }
    }

    fn problem(&mut self, what: impl ToString) {
        self.events.push_back(SessionEvent::Problem(what.to_string()));
    }
}
