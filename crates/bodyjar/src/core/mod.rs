//! The player's state: one title at a time, HDMV or BD-J, over one reader and
//! one register file. Every method returns without waiting for a menu.

mod bdj;
mod film;
mod graphics;
mod input;
mod playlist;
mod read;
mod settings;
mod titles;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

use bdj_disc::bdmv::MovieObjectFile;
use bdj_disc::{disc_open_registers, SoundEffect};
use bdj_hdmv::pg::Subtitles;
use bdj_hdmv::registers::{psr, RegisterFile};
use bdj_hdmv::session::MenuState;
use bdj_hdmv::HdmvSession;
use bdj_platform::navigator::BdjEvent;
use bdj_platform::playback::registers::mapped_event;
use bdj_player::{Disc, PlaylistReader};

use crate::clock::ScreenClock;
use crate::event::{self, Event, VideoWindow};
use crate::info::DiscInfo;
use crate::java::{JavaPlanes, JavaThread};
use crate::log::Log;
use crate::overlay::OverlaySlot;
use crate::uo::{Restriction, UserOperations};

pub(crate) use read::Step;

/// 90000 is normal speed, as in libbluray.
const NORMAL_RATE: i32 = 90_000;

/// Time registers change with every packet; discs need not hear of each one.
const TIME_STEP: u32 = 45_000 / 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitleKind {
    /// Playlists without menus.
    None,
    Hdmv,
    Bdj,
}

/// How the reader got to where it is, which decides what its next events mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Landing {
    Continuing,
    Opened,
    Jumped,
}

pub(crate) struct Core {
    me: Weak<Mutex<Core>>,
    pub disc: Arc<Disc>,
    pub info: Arc<DiscInfo>,
    movie: MovieObjectFile,
    pub registers: RegisterFile,
    hdmv: Option<HdmvSession>,
    kind: TitleKind,
    reader: Option<PlaylistReader>,
    /// The reader has nothing left.
    ended: bool,
    landing: Landing,
    events: VecDeque<Event>,
    /// Whether the registers' initial values were announced.
    announced: bool,
    clock: ScreenClock,
    started: Instant,
    graphics: graphics::Streams,
    subtitles: Subtitles,
    decode_subtitles: bool,
    pub overlay: OverlaySlot,
    pub java_planes: JavaPlanes,
    film: film::FilmWatch,
    /// Whether the host puts the film where a title wants it.
    pub host_moves_film: bool,
    menu: MenuState,
    menu_told: bool,
    sounds: Option<Arc<Vec<SoundEffect>>>,
    pub restriction: Restriction,
    title_operations: UserOperations,
    playlist_operations: UserOperations,
    /// The mask the host was last told, packed.
    told_operations: u32,
    /// Playlists in a row that an HDMV title named but the disc lacks.
    missing_playlists: u32,
    java: Option<JavaThread>,
    video_window: VideoWindow,
    /// The button a finger or mouse button is holding down.
    pressed: Option<u16>,
    /// Where the pointer was last.
    pointed: (u32, u32),
    java_events: VecDeque<(BdjEvent, i32)>,
    /// A BD-J title chose a playlist but has not started it.
    prepared: bool,
    end_told: bool,
    /// Where BD-J keeps its files; in memory only without one.
    pub storage: Option<PathBuf>,
    pub log: Log,
    closed: bool,
}

impl Core {
    pub fn open(disc: Disc, registers: RegisterFile, log: Log) -> Arc<Mutex<Self>> {
        let bdmv = bdj_disc::Bdmv::new(&**disc.files());
        let index = bdmv.index().map_err(|e| log.error(format!("index.bdmv: {e}"))).ok();
        let movie = bdmv.movie_object().unwrap_or_else(|e| {
            log.error(format!("MovieObject.bdmv: {e}"));
            MovieObjectFile { version: 0, extension_data_start: 0, objects: Vec::new() }
        });
        let info = Arc::new(DiscInfo::read(&**disc.files(), index, disc.volume_id()));
        for (num, value) in info.index.iter().flat_map(disc_open_registers) {
            registers.psr_write(num as u32, value as u32);
        }
        registers.record_writes();
        let overlay = OverlaySlot::default();
        Arc::new_cyclic(|me| {
            Mutex::new(Self {
                me: me.clone(),
                disc: Arc::new(disc),
                info,
                movie,
                registers,
                hdmv: None,
                kind: TitleKind::None,
                reader: None,
                ended: false,
                landing: Landing::Continuing,
                events: VecDeque::new(),
                announced: false,
                clock: ScreenClock::default(),
                started: Instant::now(),
                graphics: graphics::Streams::default(),
                subtitles: Subtitles::default(),
                decode_subtitles: false,
                java_planes: JavaPlanes::new(overlay.clone()),
                overlay,
                film: film::FilmWatch::default(),
                host_moves_film: true,
                menu: MenuState::default(),
                menu_told: false,
                sounds: None,
                restriction: Restriction::default(),
                title_operations: UserOperations::default(),
                playlist_operations: UserOperations::default(),
                told_operations: 0,
                missing_playlists: 0,
                java: None,
                video_window: VideoWindow::default(),
                pressed: None,
                pointed: (0, 0),
                java_events: VecDeque::new(),
                prepared: false,
                end_told: false,
                storage: None,
                log,
                closed: false,
            })
        })
    }

    pub fn kind(&self) -> TitleKind {
        self.kind
    }

    /// Lets go of everything but the BD-J thread, which the caller ends.
    pub fn close(&mut self) -> Option<JavaThread> {
        self.closed = true;
        self.kind = TitleKind::None;
        self.reader = None;
        self.hdmv = None;
        self.events.clear();
        self.java_events.clear();
        self.java.take()
    }

    /// A monotonic clock in the 90 kHz of the disc's timestamps.
    fn now(&self) -> i64 {
        (self.started.elapsed().as_micros() as i64) * 9 / 100
    }

    pub fn next_event(&mut self) -> Option<Event> {
        self.announce_registers();
        self.events.pop_front()
    }

    fn tell(&mut self, event: Event) {
        if self.announced {
            self.events.push_back(event);
        }
    }

    /// Hosts that follow events start from the registers' initial values.
    pub fn announce_registers(&mut self) {
        if std::mem::replace(&mut self.announced, true) {
            return;
        }
        let read = |num| self.registers.psr_read(num);
        let secondary = read(psr::SECONDARY_STREAMS);
        self.events.extend([
            Event::Angle(read(psr::ANGLE)),
            Event::Title(read(psr::TITLE)),
            Event::InteractiveStream(read(psr::IG_STREAM)),
            Event::AudioStream(read(psr::PRIMARY_AUDIO)),
        ]);
        event::subtitles(read(psr::PG_STREAM), |e| self.events.push_back(e));
        self.events.extend([
            Event::ShowSecondaryVideo(secondary >> 31 == 1),
            Event::SecondaryVideoSize(secondary >> 24 & 0xf),
            Event::SecondaryVideoStream(secondary >> 8 & 0xff),
            Event::ShowSecondaryAudio(secondary >> 30 & 1 == 1),
            Event::SecondaryAudioStream(secondary & 0xff),
        ]);
    }

    /// Passes register writes on to the host and to BD-J.
    fn publish_writes(&mut self) {
        let mut streams_changed = false;
        for write in self.registers.take_writes() {
            event::of_write(&write, |e| {
                if self.announced {
                    self.events.push_back(e);
                }
            });
            streams_changed |= matches!(write.num, psr::IG_STREAM | psr::PG_STREAM);
            if self.kind == TitleKind::Bdj && !write.restored {
                let mapped = mapped_event(write.num as i32, write.old as i32, write.new as i32);
                if let Some((event, param)) = mapped {
                    self.tell_java(event, param);
                }
            }
        }
        if streams_changed {
            self.follow_streams();
        }
    }

    pub fn video_window(&self) -> VideoWindow {
        self.video_window
    }

    fn set_video_window(&mut self, window: VideoWindow) {
        if std::mem::replace(&mut self.video_window, window) != window {
            self.tell(Event::VideoWindow(window));
        }
    }

    fn update_operations(&mut self) {
        let packed = self.operations().packed();
        if std::mem::replace(&mut self.told_operations, packed) != packed {
            self.tell(Event::UserOperations(packed));
        }
    }

    /// Tells the host whether a menu is up, of either kind.
    fn update_menu(&mut self) {
        let open = match self.kind {
            TitleKind::Bdj => self.java_planes.is_visible(),
            _ => self.menu.visible,
        };
        if std::mem::replace(&mut self.menu_told, open) != open {
            self.tell(Event::Menu(open));
        }
    }

    /// What the title, playlist and menu page forbid together.
    pub fn operations(&self) -> UserOperations {
        let title = match (&self.hdmv, self.kind) {
            (Some(hdmv), TitleKind::Hdmv) => {
                use bdj_hdmv::uo::UserOp;
                UserOperations::from_table(hdmv.page_uo_mask().0)
                    | UserOperations::title(
                        hdmv.forbids(UserOp::MenuCall),
                        hdmv.forbids(UserOp::TitleSearch),
                    )
            }
            _ => self.title_operations,
        };
        title | self.playlist_operations
    }

    /// Moves menus and timers on to what is on screen now.
    pub fn tick(&mut self) {
        if self.closed {
            return;
        }
        let now = self.now();
        while self.clock.is_behind(now) {
            self.leave_epoch(now);
        }
        self.present_epoch(self.clock.pts(now), now);
        self.write_time(now);
        self.tell_end(now);
        self.follow_film(now);
        self.update_operations();
        self.update_menu();
    }

    /// Takes the PTS on screen.
    pub fn set_position(&mut self, pts: i64) {
        let now = self.now();
        for _ in 0..self.clock.report(pts, now) {
            self.leave_epoch(now);
        }
        self.clock.report(pts, now);
        self.tick();
    }

    pub fn expect_positions(&mut self) {
        self.clock.expect_reports();
    }

    pub fn set_paused(&mut self, paused: bool) {
        if std::mem::replace(&mut self.clock.paused, paused) != paused {
            self.tell_java(BdjEvent::Rate, if paused { 0 } else { NORMAL_RATE });
        }
    }

    /// Shows the rest of the epoch on screen, then turns to the next one.
    fn leave_epoch(&mut self, now: i64) {
        let out = self.clock.current().map(|e| e.out_pts());
        self.present_epoch(out, now);
        self.clock.leave_current();
        if self.clock.current().is_some_and(|e| e.reset) {
            self.restart_graphics();
        }
    }

    fn write_time(&mut self, now: i64) {
        let Some(pts) = self.clock.pts(now) else { return };
        let time = (pts / 2) as u32;
        if time.abs_diff(self.registers.psr_read(psr::TIME)) >= TIME_STEP {
            self.registers.psr_write(psr::TIME, time);
            self.publish_writes();
        }
    }

    /// BD-J hears of the end when the screen gets there.
    fn tell_end(&mut self, now: i64) {
        if self.kind == TitleKind::Bdj && self.ended && !self.end_told && self.clock.is_done(now) {
            self.end_told = true;
            let playlist = self.registers.psr_read(psr::PLAYLIST);
            self.tell_java(BdjEvent::EndOfPlaylist, playlist as i32);
        }
    }
}
