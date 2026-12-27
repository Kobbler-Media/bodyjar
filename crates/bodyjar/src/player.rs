//! The public face: a handle that any thread may use.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bdj_disc::{DiscFiles, DiscSource, FolderFiles, LocalDiscSource, SoundEffect};
use bdj_hdmv::MenuButton;
use bdj_platform::pointer::{Kind as PointerKind, Status as PointerStatus};
use bdj_player::{CacheConfig, Disc, Position, StreamSelection, Ticks, Timeline};

use crate::core::{Core, Step, TitleKind};
use crate::error::Result;
use crate::event::{Event, VideoWindow};
use crate::info::DiscInfo;
use crate::input::{Key, KeyAction};
use crate::interruptible::{Interrupter, Interruptible};
use crate::log::{Log, LogSink};
use crate::overlay::{OverlaySink, Rect};
use crate::registers::RegisterFile;
use crate::uo::{Restriction, UserOperation, UserOperations};

/// How long closing waits for a BD-J title that will not stop.
const APP_PATIENCE: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct PlayerOptions {
    /// Where BD-J titles keep scores, settings and bookmarks between runs.
    /// Without a folder they last until the player closes.
    pub storage: Option<PathBuf>,
    /// Draw bitmap subtitles on the overlay instead of leaving them to the
    /// host's decoder.
    pub subtitles: bool,
    pub overlay: Option<Box<dyn OverlaySink>>,
    pub log: Option<LogSink>,
    pub cache: CacheConfig,
    /// Registers with the user's languages, region and so on already set.
    pub registers: Option<RegisterFile>,
}

/// What [`Player::read`] found next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Read {
    /// This many bytes of 192-byte source packets.
    Data(usize),
    Event(Event),
    /// Nothing for now, as in a still or before a BD-J title plays something.
    Idle,
}

/// An open disc. Dropping it closes it.
pub struct Player {
    core: Arc<Mutex<Core>>,
    interrupter: Option<Interrupter>,
    closed: AtomicBool,
}

impl Player {
    /// Opens a disc image.
    pub fn open(source: Arc<dyn DiscSource>, options: PlayerOptions) -> Result<Self> {
        let source = Interruptible::new(source);
        let interrupter = source.interrupter();
        let disc = Disc::open_with(Arc::new(source), options.cache)?;
        Ok(Self::with_disc(disc, Some(interrupter), options))
    }

    /// Opens an image file or an extracted disc's folder.
    pub fn open_path(path: &Path, options: PlayerOptions) -> Result<Self> {
        if path.is_dir() {
            Self::open_files(Arc::new(FolderFiles::open(path)?), options)
        } else {
            Self::open(Arc::new(LocalDiscSource::open(path)?), options)
        }
    }

    /// Opens a disc whose files the host provides one by one.
    pub fn open_files(files: Arc<dyn DiscFiles>, options: PlayerOptions) -> Result<Self> {
        Ok(Self::with_disc(Disc::from_files(files), None, options))
    }

    fn with_disc(disc: Disc, interrupter: Option<Interrupter>, options: PlayerOptions) -> Self {
        let core = Core::open(disc, options.registers.unwrap_or_default(), Log(options.log));
        {
            let mut core = core.lock().unwrap_or_else(PoisonError::into_inner);
            core.storage = options.storage;
            core.overlay.set(options.overlay);
            core.decode_subtitles(options.subtitles);
        }
        Self { core, interrupter, closed: AtomicBool::new(false) }
    }

    fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends playback and every thread. A read in progress on another thread
    /// fails; nothing calls the overlay sink after this returns.
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(interrupter) = &self.interrupter {
            interrupter.interrupt();
        }
        let (java, overlay) = {
            let mut core = self.core();
            (core.close(), core.overlay.clone())
        };
        if let Some(java) = java {
            java.stop(APP_PATIENCE);
        }
        overlay.set(None);
    }

    pub fn info(&self) -> Arc<DiscInfo> {
        self.core().info.clone()
    }

    /// The disc's playlists and files, for lists of titles and the like.
    pub fn disc(&self) -> Arc<Disc> {
        self.core().disc.clone()
    }

    /// Menu sounds, by the numbers in [`Event::SoundEffect`].
    pub fn sounds(&self) -> Arc<Vec<SoundEffect>> {
        self.core().sounds()
    }

    /// The player's registers. Discs read languages, region and parental
    /// level from them.
    pub fn registers(&self) -> RegisterFile {
        self.core().registers.clone()
    }

    /// Changes the bits of a player status register that `mask` selects.
    pub fn write_register(&self, num: u32, value: u32, mask: u32) {
        self.core().write_register(num, value, mask);
    }

    /// Starts the disc the way it wants to be started.
    pub fn play(&self) -> Result<()> {
        self.core().play()
    }

    /// Starts a title by its number in the disc's index.
    pub fn play_title(&self, title: u32) -> Result<()> {
        self.core().play_title(title)
    }

    /// Starts a title whatever plays now, and without asking the disc. The top
    /// menu is title 0.
    pub fn start_title(&self, title: u32) -> Result<()> {
        self.core().start(title)
    }

    /// Ends the current title or playlist. The disc stays open.
    pub fn stop(&self) {
        self.core().stop();
    }

    /// The menu button: opens the top menu, or from there goes back to the
    /// film where the disc arranged for it.
    pub fn menu_call(&self) -> Result<()> {
        self.core().menu_call()
    }

    /// Plays a playlist without the disc's menus.
    pub fn play_playlist(&self, playlist: u32) -> Result<()> {
        self.core().open_playlist(playlist, 0)
    }

    /// Whether the disc's own programs are in charge.
    pub fn has_menus_running(&self) -> bool {
        self.core().kind() != TitleKind::None
    }

    /// Reads on up to the next event. An event applies to the data after it.
    pub fn read(&self, buf: &mut [u8]) -> Result<Read> {
        let mut core = self.core();
        core.tick();
        loop {
            if let Some(event) = core.next_event() {
                return Ok(Read::Event(event));
            }
            if buf.is_empty() {
                return Ok(Read::Idle);
            }
            match core.step(buf)? {
                Step::Data(n) => return Ok(Read::Data(n)),
                Step::Event => {}
                Step::Waiting => return Ok(core.next_event().map_or(Read::Idle, Read::Event)),
            }
        }
    }

    /// Reads data only, 0 at an end or a still. The events passed on the way
    /// wait in [`Player::next_event`], and apply before the data.
    pub fn read_data(&self, buf: &mut [u8]) -> Result<usize> {
        let mut core = self.core();
        loop {
            match core.step(buf)? {
                Step::Data(n) => return Ok(n),
                Step::Event => {}
                Step::Waiting => return Ok(0),
            }
        }
    }

    /// Starts the event queue, which begins with the registers' values. The
    /// other calls that return events do so too.
    pub fn follow_events(&self) {
        self.core().announce_registers();
    }

    pub fn next_event(&self) -> Option<Event> {
        let mut core = self.core();
        core.tick();
        core.next_event()
    }

    /// Moves on from a timed still; false if there is none.
    pub fn skip_still(&self) -> Result<bool> {
        self.core().skip_still()
    }

    /// Reports the timestamp on screen, exactly as the stream has it (90 kHz).
    /// Call it a few times a second at least, also while paused.
    pub fn set_position(&self, pts: i64) {
        self.core().set_position(pts);
    }

    /// Announces that positions will be reported, so that nothing on the disc
    /// runs ahead of a video that starts late.
    pub fn expect_positions(&self) {
        self.core().expect_positions();
    }

    /// Tells the disc that playback paused or goes on, also after `Event::Pause`.
    /// A picture standing still is then not taken for the last one, and a
    /// BD-J menu can show what is true.
    pub fn set_paused(&self, paused: bool) {
        self.core().set_paused(paused);
    }

    /// Lets menus advance without reading. Reading does so too.
    pub fn tick(&self) {
        self.core().tick();
    }

    /// Title time on screen.
    pub fn shown_time(&self) -> Ticks {
        self.core().shown_time()
    }

    /// Where reading is.
    pub fn read_position(&self) -> Option<Position> {
        self.core().reader().ok().map(|r| r.position())
    }

    pub fn timeline(&self) -> Option<Arc<Timeline>> {
        self.core().reader().ok().map(|r| r.timeline().clone())
    }

    pub fn seek_time(&self, time: Ticks) -> Result<()> {
        let mut core = self.core();
        core.check(UserOperation::TimeSearch, Restriction::Safe)?;
        core.seek_time(time)
    }

    /// Counts from zero.
    pub fn seek_chapter(&self, chapter: usize) -> Result<()> {
        let mut core = self.core();
        core.check(UserOperation::ChapterSearch, Restriction::Compliant)?;
        core.jump(|r| r.seek_chapter(chapter).map(drop))
    }

    /// Counts from zero.
    pub fn seek_mark(&self, mark: usize) -> Result<()> {
        self.core().jump(|r| r.seek_mark(mark).map(drop))
    }

    /// Counts from zero.
    pub fn seek_item(&self, item: usize) -> Result<()> {
        self.core().jump(|r| r.seek_item(item).map(drop))
    }

    /// `byte` is an offset in the playlist's stream.
    pub fn seek_byte(&self, byte: u64) -> Result<()> {
        self.core().jump(|r| r.seek_byte(byte).map(drop))
    }

    /// `stream` counts from one, in the play item's stream table.
    pub fn select_audio(&self, stream: u32) -> Result<()> {
        self.core().select_audio(stream)
    }

    /// `stream` counts from one.
    pub fn select_subtitle(&self, stream: u32, show: bool) -> Result<()> {
        self.core().select_subtitle(stream, show)
    }

    pub fn selection(&self) -> Option<StreamSelection> {
        self.core().reader().ok().map(|r| r.selection())
    }

    /// Changes angle at once. Counts from zero.
    pub fn select_angle(&self, angle: u8) -> Result<()> {
        let mut core = self.core();
        core.check(UserOperation::AngleChange, Restriction::Safe)?;
        core.set_angle(angle)
    }

    /// Changes angle at the next point where playback need not break.
    pub fn select_angle_seamlessly(&self, angle: u8) -> Result<()> {
        self.core().set_angle_seamlessly(angle)
    }

    /// Whether bitmap subtitles are drawn on the overlay.
    pub fn set_decode_subtitles(&self, decode: bool) {
        self.core().decode_subtitles(decode);
    }

    pub fn key(&self, key: Key, action: KeyAction) -> Result<bool> {
        self.core().key(key, action)
    }

    /// Moves the selection to the button under a point of the menu plane.
    pub fn pointer_move(&self, x: u32, y: u32) -> bool {
        self.core().pointer_move(x, y)
    }

    /// A mouse button or finger went down. The release activates what was
    /// pressed, unless it ends up somewhere else.
    pub fn pointer_press(&self, x: u32, y: u32) -> Result<bool> {
        self.core().pointer_press(x, y)
    }

    pub fn pointer_release(&self, x: u32, y: u32) -> Result<bool> {
        self.core().pointer_release(x, y)
    }

    /// Activates what is under a point of the menu plane.
    pub fn tap(&self, x: u32, y: u32) -> Result<bool> {
        self.core().tap(x, y)
    }

    /// Passes a touch or mouse event on to a BD-J title, whose menus react
    /// later: [`Player::pointer_status`] tells how. `None` without such a
    /// title; HDMV menus take the calls above.
    pub fn pointer_event(&self, kind: PointerKind, x: u32, y: u32) -> Option<u32> {
        self.core().point_java(kind, x, y)
    }

    /// What became of a pointer event.
    pub fn pointer_status(&self, ticket: u32) -> PointerStatus {
        let pointer = self.core().java_pointer();
        pointer.map_or(PointerStatus::Unknown, |pointer| pointer.status(ticket))
    }

    /// Where a BD-J menu is known to have something to select. Menus that only
    /// know keys reveal that with every tap. Waits for the title's machine.
    pub fn pointer_targets(&self) -> Vec<Rect> {
        let pointer = self.core().java_pointer();
        let targets = pointer.map(|pointer| pointer.targets()).unwrap_or_default();
        targets
            .iter()
            .map(|r| Rect::new(r.x0 as u32, r.y0 as u32, r.width() as u32, r.height() as u32))
            .collect()
    }

    /// Selects a button of an HDMV menu by a number of any length.
    pub fn select_number(&self, number: u16) -> bool {
        self.core().select_number(number)
    }

    /// The buttons an HDMV menu shows. BD-J menus draw theirs themselves, so
    /// for those there are none.
    pub fn buttons(&self) -> Vec<MenuButton> {
        self.core().buttons()
    }

    /// Where BD-J titles started from now on keep their files.
    pub fn set_storage(&self, folder: Option<PathBuf>) {
        self.core().storage = folder;
    }

    /// Where the film goes on the screen; menus may shrink it into a corner.
    pub fn video_window(&self) -> VideoWindow {
        self.core().video_window()
    }

    /// Tells the player whether the host follows [`Self::video_window`], which
    /// it is taken to do. Around a film that fills the screen all the same, no
    /// background is drawn.
    pub fn set_follows_video_window(&self, follows: bool) {
        self.core().host_moves_film = follows;
    }

    /// Replaces the overlay sink. A new one gets the current picture.
    pub fn set_overlay(&self, sink: Option<Box<dyn OverlaySink>>) {
        let overlay = self.core().overlay.clone();
        overlay.set(sink);
        self.core().repaint();
    }

    pub fn operations(&self) -> UserOperations {
        self.core().operations()
    }

    pub fn set_restriction(&self, restriction: Restriction) {
        self.core().restriction = restriction;
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_can_be_shared_between_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<Player>();
    }
}
