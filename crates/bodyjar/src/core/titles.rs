//! Titles: which one runs, and the ways from one to the next.

use std::time::{SystemTime, UNIX_EPOCH};

use bdj_disc::Bdmv;
use bdj_hdmv::registers::psr;
use bdj_hdmv::session::{MenuState, PlayFrom, SessionEvent};
use bdj_hdmv::vm::HdmvVmError;
use bdj_hdmv::HdmvSession;
use bdj_platform::navigator::BdjEvent;
use bdj_player::Ticks;

use super::{Core, TitleKind};
use crate::error::{Error, Result};
use crate::event::{Event, Fault, VideoWindow};
use crate::java::JavaThread;
use crate::uo::{Restriction, UserOperation, UserOperations};

const FIRST_PLAY: u32 = 0xffff;
const TOP_MENU: u32 = 0;
/// Some discs probe the player with playlists they do not have, but one that
/// does nothing else is stuck.
const MISSING_PLAYLISTS: u32 = 10;

impl Core {
    /// Starts the disc from the beginning.
    pub fn play(&mut self) -> Result<()> {
        self.stop();
        let started = self.boot()?.play_first();
        self.run_hdmv();
        match started {
            // The host goes on to the menu or a title of its choice.
            Err(HdmvVmError::MissingFirstPlay) | Ok(()) => Ok(()),
            Err(_) => Err(Error::NoSuchTitle(FIRST_PLAY)),
        }
    }

    /// Prepares to run the disc's programs, from a clean state.
    fn boot(&mut self) -> Result<&mut HdmvSession> {
        self.announce_registers();
        let index = self.info.index.clone().ok_or(Error::NoMenus)?;
        let mut hdmv = HdmvSession::with_registers(index, self.movie.clone(), self.registers.clone());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        hdmv.seed_random(now.as_nanos() as u64);
        self.kind = TitleKind::Hdmv;
        self.menu = MenuState::default();
        Ok(self.hdmv.insert(hdmv))
    }

    pub fn stop(&mut self) {
        self.close_playlist();
        self.leave_bdj();
        self.kind = TitleKind::None;
        self.hdmv = None;
    }

    /// Starts a title from any state.
    pub fn start(&mut self, title: u32) -> Result<()> {
        if self.kind == TitleKind::None {
            self.boot()?;
        }
        self.start_title(title)
    }

    /// The user's title choice.
    pub fn play_title(&mut self, title: u32) -> Result<()> {
        if self.kind == TitleKind::None && title != FIRST_PLAY {
            return Err(Error::NothingPlaying);
        }
        self.check(UserOperation::TitleSearch, Restriction::Relaxed)?;
        self.start_title(title)
    }

    /// The remote's menu button.
    pub fn menu_call(&mut self) -> Result<()> {
        if self.kind == TitleKind::None {
            return Err(Error::NothingPlaying);
        }
        self.check(UserOperation::MenuCall, Restriction::Relaxed)?;
        if self.kind == TitleKind::Bdj {
            return self.start_title(TOP_MENU);
        }
        self.settle_position();
        let Some(hdmv) = &mut self.hdmv else { return Err(Error::NoMenus) };
        hdmv.open_top_menu().map_err(|_| Error::NoMenus)?;
        self.run_hdmv();
        Ok(())
    }

    /// Starts a title without asking the disc's masks.
    pub(super) fn start_title(&mut self, title: u32) -> Result<()> {
        let was_bdj = self.kind == TitleKind::Bdj;
        let hdmv = self.hdmv.as_mut().ok_or(Error::NoMenus)?;
        hdmv.play_title(title).map_err(|e| match e {
            HdmvVmError::MissingTopMenu => Error::NoMenus,
            _ => Error::NoSuchTitle(title),
        })?;
        if was_bdj {
            self.close_playlist();
            self.kind = TitleKind::Hdmv;
        }
        self.run_hdmv();
        if was_bdj && self.kind != TitleKind::Bdj {
            self.stop_apps();
        }
        Ok(())
    }

    /// Resuming goes back to what was on screen, not to what was read.
    fn settle_position(&mut self) {
        self.tick();
        let Some(item) = self.clock.current().map(|e| e.item as u32) else { return };
        if self.registers.psr_read(psr::PLAY_ITEM) != item {
            self.registers.psr_write(psr::PLAY_ITEM, item);
        }
    }

    /// Carries out what the movie object and the menu asked for.
    pub(super) fn run_hdmv(&mut self) {
        loop {
            self.publish_vm_writes();
            self.update_operations();
            let Some(hdmv) = &mut self.hdmv else { return };
            let events = hdmv.take_events();
            if events.is_empty() {
                return;
            }
            for event in events {
                self.on_session_event(event);
            }
        }
    }

    /// The VM names a playlist in its register before asking for it; the
    /// reader does so again when it opens, and only that counts.
    fn publish_vm_writes(&mut self) {
        let announced = self.events.len();
        self.publish_writes();
        let mut kept = self.events.split_off(announced);
        kept.retain(|e| !matches!(e, Event::Playlist(_)));
        self.events.append(&mut kept);
    }

    fn on_session_event(&mut self, event: SessionEvent) {
        match event {
            SessionEvent::PlayPlaylist { playlist, from } => self.play_playlist(playlist, from),
            SessionEvent::StopPlaylist => self.close_playlist(),
            SessionEvent::SeekPlayItem(item) => self.follow_link(|r| r.seek_item(item as usize)),
            SessionEvent::SeekMark(mark) => self.follow_link(|r| r.seek_mark(mark as usize)),
            SessionEvent::Still(on) => self.tell(Event::Pause(on)),
            SessionEvent::StartBdj { title, bdjo_name } => self.enter_bdj(title, &bdjo_name),
            SessionEvent::SoundEffect(id) => self.tell(Event::SoundEffect(id)),
            SessionEvent::Menu(state) => {
                let old = std::mem::replace(&mut self.menu, state);
                self.update_menu();
                if old.popup_available != state.popup_available {
                    self.tell(Event::Popup(state.popup_available));
                }
            }
            SessionEvent::Problem(what) => self.log.error(what),
            // The registers these come from are followed directly.
            SessionEvent::Title(_)
            | SessionEvent::SelectAudio(_)
            | SessionEvent::SelectSubtitle(_)
            | SessionEvent::SelectSecondarySubtitle(_)
            | SessionEvent::SelectSecondaryStreams(_)
            | SessionEvent::SelectIgStream(_)
            | SessionEvent::Output3d(_) => {}
            SessionEvent::SelectAngle(angle) => {
                let current = self.reader.as_ref().map(|r| u32::from(r.angle()) + 1);
                if current.is_some_and(|current| current != angle) {
                    self.follow_link(|r| {
                        r.set_angle_seamlessly(angle.saturating_sub(1) as u8)?;
                        Ok(r.position())
                    });
                }
            }
            SessionEvent::ObjectEnded => {}
        }
    }

    fn follow_link(
        &mut self,
        jump: impl FnOnce(&mut bdj_player::PlaylistReader) -> bdj_player::Result<bdj_player::Position>,
    ) {
        if let Err(e) = self.jump(|r| jump(r).map(drop)) {
            self.log.error(format!("link: {e}"));
        }
    }

    fn play_playlist(&mut self, playlist: u32, from: PlayFrom) {
        let angle = match from {
            PlayFrom::Resume { .. } => self.registers.psr_read(psr::ANGLE).saturating_sub(1) as u8,
            _ => 0,
        };
        let opened = self.open_playlist(playlist, angle).or_else(|e| match angle {
            0 => Err(e),
            _ => self.open_playlist(playlist, 0),
        });
        if let Err(e) = opened {
            self.log.error(format!("playlist {playlist}: {e}"));
            self.missing_playlists += 1;
            if self.missing_playlists >= MISSING_PLAYLISTS {
                self.tell(Event::Error(Fault::Hdmv));
            } else if let Some(hdmv) = &mut self.hdmv {
                hdmv.on_playlist_end();
            }
            return;
        }
        self.missing_playlists = 0;
        match from {
            PlayFrom::Start => {}
            PlayFrom::PlayItem(item) => self.follow_link(|r| r.seek_item(item as usize)),
            PlayFrom::Mark(mark) => self.follow_link(|r| r.seek_mark(mark as usize)),
            PlayFrom::Resume { play_item, time_45k } => self.follow_link(|r| {
                r.seek_item(play_item as usize)?;
                let segment = &r.timeline().segments[play_item as usize];
                let into = Ticks::from(time_45k.saturating_sub(segment.in_time));
                r.seek_time(segment.title_time + into)
            }),
        }
    }

    fn enter_bdj(&mut self, title: u32, bdjo: &str) {
        self.close_playlist();
        self.kind = TitleKind::Bdj;
        // The apps' runtime says so too, but only once it has loaded them.
        self.title_operations = Bdmv::new(&**self.disc.files())
            .bdjo(bdjo)
            .map(|bdjo| bdjo.terminal_info)
            .map(|info| UserOperations::title(info.menu_call_mask, info.title_search_mask))
            .unwrap_or_default();
        self.set_video_window(VideoWindow::default());
        self.prepared = false;
        if self.java.is_none() {
            self.java = JavaThread::spawn(self.me.clone(), self.log.clone());
        }
        self.tell_java(BdjEvent::Start, title as i32);
    }

    fn leave_bdj(&mut self) {
        if self.kind == TitleKind::Bdj {
            self.kind = TitleKind::None;
            self.stop_apps();
        }
    }

    fn stop_apps(&mut self) {
        self.java_events.clear();
        self.java_events.push_back((BdjEvent::Stop, 0));
        if let Some(java) = &self.java {
            java.wake();
        }
        self.title_operations = UserOperations::default();
        self.set_video_window(VideoWindow::default());
        self.tell(Event::Pause(false));
        self.tell(Event::KeyInterest(0));
    }

    /// Queues an event for the title's apps, if it has any.
    pub(super) fn tell_java(&mut self, event: BdjEvent, param: i32) {
        if self.kind != TitleKind::Bdj {
            return;
        }
        match self.java_events.back_mut() {
            Some(last) if last.0 == event && event == BdjEvent::Pts => last.1 = param,
            _ => self.java_events.push_back((event, param)),
        }
        if let Some(java) = &self.java {
            java.wake();
        }
    }
}
