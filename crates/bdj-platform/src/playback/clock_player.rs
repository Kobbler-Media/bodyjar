//! Plays a disc's titles without video, by a clock that its owner moves. For tests, and for hosts
//! that have no player.

use bdj_disc::IndexFile;
use bdj_hdmv::registers::{psr, RegisterFile};

use crate::navigator::{BdjEvent, BdjoData, Navigator, PlaylistInfoData, Reg, TitleInfoData};
use crate::playback::disc::{DiscStructure, PlaylistGeometry};
use crate::playback::registers::{is_read_only, mapped_event};

const TICKS_PER_MS: u64 = 45;

/// A navigator whose playback is a position that [`ClockPlayer::advance`] moves.
#[derive(Debug, Default)]
pub struct ClockPlayer {
    /// The player's registers.
    pub registers: RegisterFile,
    disc: DiscStructure,
    playing: Option<Playing>,
    uo_mask: u64,
    events: Vec<(BdjEvent, i32)>,
}

#[derive(Debug)]
struct Playing {
    playlist: PlaylistGeometry,
    /// Ticks of 45 kHz from the playlist's start.
    position: u64,
    /// `None` while paused, stopped or at the end.
    rate: Option<f32>,
}

impl ClockPlayer {
    /// Puts a disc in, with the registers that its index asks for.
    pub fn open(disc: DiscStructure, index: &IndexFile) -> Self {
        let player = Self { disc, ..Self::default() };
        for (num, value) in bdj_disc::disc_open_registers(index) {
            player.registers.psr_write(num as u32, value as u32);
        }
        player
    }

    /// Lets `ms` milliseconds pass.
    pub fn advance(&mut self, ms: u64) {
        let Some(playing) = &mut self.playing else { return };
        let Some(rate) = playing.rate else { return };
        let from = playing.position;
        let end = playing.playlist.length();
        let to = from + (ms as f64 * f64::from(rate)) as u64 * TICKS_PER_MS;
        playing.position = to.min(end);
        let marks = playing.playlist.mark_positions();
        let passed = marks.iter().enumerate().filter(|(_, at)| (from + 1..=to).contains(at));
        let passed: Vec<_> = passed.map(|(mark, _)| (BdjEvent::Mark, mark as i32)).collect();
        if to >= end {
            playing.rate = None;
        }
        self.show_position(false);
        self.events.extend(passed);
        if to >= end {
            self.events.push((BdjEvent::EndOfPlaylist, self.psr(psr::PLAYLIST)));
        }
    }

    fn psr(&self, num: u32) -> i32 {
        self.registers.psr_read(num) as i32
    }

    /// Writes a register and queues the event that applications get for it.
    fn set(&mut self, num: u32, value: i32) {
        let old = self.psr(num);
        self.registers.psr_write(num, value as u32);
        self.events.extend(mapped_event(num as i32, old, value));
    }

    fn show_position(&mut self, jumped: bool) {
        let Some(playing) = &self.playing else { return };
        let position = playing.position;
        let (item, clip_time) = playing.playlist.item_at(position);
        let chapters = playing.playlist.mark_positions();
        let chapter = chapters.iter().filter(|at| **at <= position).count().max(1);
        if jumped || self.psr(psr::PLAY_ITEM) != item as i32 {
            self.set(psr::PLAY_ITEM, item as i32);
        }
        self.set(psr::TIME, clip_time as i32);
        if jumped {
            self.events.push((BdjEvent::Seek, position as i32));
        }
        self.set(psr::CHAPTER, chapter as i32);
    }
}

impl Navigator for ClockPlayer {
    fn select_playlist(&mut self, playlist: i32, playitem: i32, playmark: i32, time: i64) -> bool {
        let found = self.disc.playlist_geometry(playlist).filter(|p| p.length() > 0).cloned();
        self.playing = found.map(|playlist| Playing { playlist, position: 0, rate: None });
        if self.playing.is_some() {
            self.set(psr::PLAYLIST, playlist);
            self.set(psr::ANGLE, 1);
            self.seek(playitem, playmark, time);
        }
        self.playing.is_some() || playlist < 0
    }

    fn select_title(&mut self, title: i32) -> bool {
        let titles = self.disc.title_infos();
        let playlist = titles.iter().find(|t| t.title_number == title).and_then(|t| t.playlists.first());
        playlist.is_some_and(|&playlist| self.select_playlist(playlist, -1, -1, 0))
    }

    /// Goes to a time, a mark or an item, whichever is given first.
    fn seek(&mut self, playitem: i32, playmark: i32, time: i64) -> i64 {
        if let Some(playing) = &mut self.playing {
            let at = |list: Vec<u64>, index: i32| list.get(usize::try_from(index).ok()?).copied();
            let target = at(playing.playlist.mark_positions(), playmark)
                .or_else(|| at(playing.playlist.item_positions(), playitem))
                .or_else(|| Some(u64::try_from(time).ok()? * TICKS_PER_MS));
            if let Some(target) = target.filter(|t| *t <= playing.playlist.length()) {
                playing.position = target;
                self.show_position(true);
            }
        }
        self.tell_time()
    }

    fn tell_time(&mut self) -> i64 {
        self.playing.as_ref().map_or(0, |p| (p.position / TICKS_PER_MS) as i64)
    }

    fn select_angle(&mut self, angle: i32) -> bool {
        if self.playing.is_some() && (1..=9).contains(&angle) && angle != self.psr(psr::ANGLE) {
            self.set(psr::ANGLE, angle);
        }
        self.playing.is_some()
    }

    fn select_rate(&mut self, rate: f32, mode: i32) -> bool {
        const STOP: i32 = 2;
        if let Some(playing) = &mut self.playing {
            playing.rate = (mode != STOP && rate > 0.0).then_some(rate);
        }
        if mode == STOP {
            self.events.push((BdjEvent::Stop, 0));
        }
        true
    }

    fn sound_effect(&mut self, id: i32) -> bool {
        u8::try_from(id).is_ok()
    }

    fn get_uo_mask(&mut self) -> u64 {
        self.uo_mask
    }

    fn set_uo_mask(&mut self, menu_call: bool, title_search: bool) {
        self.uo_mask = u64::from(menu_call) | u64::from(title_search) << 1;
    }

    fn set_key_interest(&mut self, _mask: i32) {}

    fn read_reg(&mut self, kind: Reg, num: i32) -> i32 {
        match kind {
            Reg::Psr => self.psr(num as u32),
            Reg::Gpr => self.registers.gpr_read(num as u32) as i32,
        }
    }

    fn write_reg(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32 {
        match kind {
            Reg::Psr if !is_read_only(num) => {
                let old = self.psr(num as u32) as u32;
                self.set(num as u32, (old & !mask | value as u32 & mask) as i32);
            }
            Reg::Psr => {}
            Reg::Gpr => self.registers.gpr_write(num as u32, value as u32),
        }
        self.read_reg(kind, num)
    }

    fn title_infos(&mut self) -> Vec<TitleInfoData> {
        self.disc.title_infos()
    }

    fn playlist_info(&mut self, playlist: i32) -> PlaylistInfoData {
        self.disc.playlist_info(playlist)
    }

    fn bdjo(&mut self, name: &str) -> Option<BdjoData> {
        self.disc.bdjo(name)
    }

    fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {
        std::mem::take(&mut self.events)
    }
}
