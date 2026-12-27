//! What BD-J titles ask of the player.

use bdj_platform::navigator::{BdjEvent, Reg};
use bdj_platform::playback::registers::is_read_only;
use bdj_player::Ticks;

use super::{Core, TitleKind};
use crate::event::{Event, Fault, VideoWindow};
use crate::uo::UserOperations;

/// Slower than this is a pause.
const SLOWEST_PLAY: f32 = 0.5;
const RATE_START: i32 = 1;
const RATE_STOP: i32 = 2;

impl Core {
    pub fn take_java_events(&mut self) -> Vec<(BdjEvent, i32)> {
        self.java_events.drain(..).collect()
    }

    /// A title the apps' runtime cannot play itself.
    pub fn java_title(&mut self, title: i32) -> bool {
        if self.kind != TitleKind::Bdj {
            return false;
        }
        let started = u32::try_from(title).is_ok_and(|title| self.start_title(title).is_ok());
        if !started {
            self.java_failed();
        }
        started
    }

    pub fn java_failed(&mut self) {
        if self.kind == TitleKind::Bdj {
            self.tell(Event::Error(Fault::Bdj));
        }
    }

    /// Prepares a playlist without starting it, or closes the current one.
    pub fn java_select(&mut self, playlist: i32, item: i32, mark: i32, time_ms: i64) -> bool {
        let Ok(playlist) = u32::try_from(playlist) else {
            if self.kind == TitleKind::Bdj {
                self.close_playlist();
            }
            return true;
        };
        if self.kind != TitleKind::Bdj {
            return false;
        }
        if let Err(e) = self.open_playlist(playlist, 0) {
            self.log.error(format!("playlist {playlist}: {e}"));
            return false;
        }
        self.prepared = true;
        if item > 0 || mark >= 0 || time_ms > 0 {
            self.java_seek(item, mark, time_ms);
        }
        true
    }

    pub fn java_seek(&mut self, item: i32, mark: i32, time_ms: i64) -> i64 {
        if self.kind == TitleKind::Bdj && self.reader.is_some() {
            let mut result = Ok(());
            if item > 0 {
                result = self.jump(|r| r.seek_item(item as usize).map(drop));
            }
            if mark >= 0 {
                result = self.jump(|r| r.seek_mark(mark as usize).map(drop));
            }
            if time_ms >= 0 {
                result = self.seek_time(Ticks::from_millis(time_ms as u64));
            }
            if let Err(e) = result {
                self.log.error(format!("BD-J seek: {e}"));
            }
        }
        self.java_time()
    }

    /// Title time on screen in milliseconds.
    pub fn java_time(&self) -> i64 {
        self.shown_time().as_millis() as i64
    }

    pub fn java_angle(&mut self, angle: i32) -> bool {
        let Some(angle) = u8::try_from(angle).ok().and_then(|a| a.checked_sub(1)) else {
            return false;
        };
        self.kind == TitleKind::Bdj && self.set_angle(angle).is_ok()
    }

    pub fn java_rate(&mut self, rate: f32, mode: i32) -> bool {
        if self.kind != TitleKind::Bdj || mode == RATE_STOP {
            return true;
        }
        if mode == RATE_START {
            self.prepared = false;
        }
        self.pause(rate < SLOWEST_PLAY);
        true
    }

    /// The disc pauses or goes on.
    pub(super) fn pause(&mut self, paused: bool) {
        self.clock.paused = paused;
        self.tell(Event::Pause(paused));
    }

    pub fn java_show_video(&mut self, source: [f32; 4], destination: [f32; 4]) {
        if self.kind == TitleKind::Bdj {
            let window = VideoWindow { source: source.into(), destination: destination.into() };
            self.set_video_window(window);
        }
    }

    pub fn java_sound(&mut self, id: i32) -> bool {
        let known = u8::try_from(id).ok().filter(|&id| usize::from(id) < self.sounds().len());
        if let (Some(id), TitleKind::Bdj) = (known, self.kind) {
            self.tell(Event::SoundEffect(id));
        }
        known.is_some()
    }

    pub fn java_set_operations(&mut self, menu_call: bool, title_search: bool) {
        if self.kind == TitleKind::Bdj {
            self.title_operations = UserOperations::title(menu_call, title_search);
            self.update_operations();
        }
    }

    pub fn java_key_interest(&mut self, mask: i32) {
        if self.kind == TitleKind::Bdj {
            self.tell(Event::KeyInterest(mask as u32));
        }
    }

    pub fn java_read(&self, kind: Reg, num: i32) -> i32 {
        match kind {
            Reg::Psr => self.registers.psr_read(num as u32) as i32,
            Reg::Gpr => self.registers.gpr_read(num as u32) as i32,
        }
    }

    pub fn java_write(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32 {
        if self.kind == TitleKind::Bdj {
            match kind {
                Reg::Gpr => self.registers.gpr_write(num as u32, value as u32),
                Reg::Psr if is_read_only(num) => {}
                Reg::Psr => {
                    self.registers.psr_update(num as u32, value as u32, mask);
                    self.publish_writes();
                }
            }
        }
        self.java_read(kind, num)
    }
}
