//! A navigator wrapper that records every host call, so tests can compare the call trace of the
//! player with the expected one.

use crate::navigator::{
    BdjoData, BdjEvent, NavCall, Navigator, PlaylistInfoData, Reg, TitleInfoData,
};

pub trait RecordNav {
    fn call_log(&mut self) -> &mut Vec<NavCall>;

    fn record(&mut self, call: NavCall) {
        self.call_log().push(call);
    }
}

/// Logs each call to `inner` before passing it on.
pub struct RecordingNav<N> {
    pub inner: N,
    pub calls: Vec<NavCall>,
}

impl<N: Navigator> RecordingNav<N> {
    pub fn new(inner: N) -> RecordingNav<N> {
        RecordingNav { inner, calls: Vec::new() }
    }
}

impl<N> RecordNav for RecordingNav<N> {
    fn call_log(&mut self) -> &mut Vec<NavCall> {
        &mut self.calls
    }
}

impl<N: Navigator> Navigator for RecordingNav<N> {
    fn select_playlist(&mut self, playlist: i32, playitem: i32, playmark: i32, time: i64) -> bool {
        self.record(NavCall::SelectPlaylist { playlist, playitem, playmark, time });
        self.inner.select_playlist(playlist, playitem, playmark, time)
    }

    fn select_title(&mut self, title: i32) -> bool {
        self.record(NavCall::SelectTitle { title });
        self.inner.select_title(title)
    }

    fn seek(&mut self, playitem: i32, playmark: i32, time: i64) -> i64 {
        self.record(NavCall::Seek { playitem, playmark, time });
        self.inner.seek(playitem, playmark, time)
    }

    fn tell_time(&mut self) -> i64 {
        self.record(NavCall::TellTime);
        self.inner.tell_time()
    }

    fn select_angle(&mut self, angle: i32) -> bool {
        self.record(NavCall::SelectAngle { angle });
        self.inner.select_angle(angle)
    }

    fn select_rate(&mut self, rate: f32, mode: i32) -> bool {
        self.record(NavCall::SelectRate { rate, mode });
        self.inner.select_rate(rate, mode)
    }

    fn sound_effect(&mut self, id: i32) -> bool {
        self.record(NavCall::SoundEffect { id });
        self.inner.sound_effect(id)
    }

    fn get_uo_mask(&mut self) -> u64 {
        self.record(NavCall::GetUoMask);
        self.inner.get_uo_mask()
    }

    fn set_uo_mask(&mut self, menu_call: bool, title_search: bool) {
        self.record(NavCall::SetUoMask { menu_call, title_search });
        self.inner.set_uo_mask(menu_call, title_search)
    }

    fn set_key_interest(&mut self, mask: i32) {
        self.record(NavCall::SetKeyInterest { mask });
        self.inner.set_key_interest(mask)
    }

    fn read_reg(&mut self, kind: Reg, num: i32) -> i32 {
        self.record(NavCall::ReadReg { kind, num });
        self.inner.read_reg(kind, num)
    }

    fn write_reg(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32 {
        self.record(NavCall::WriteReg { kind, num, value, mask });
        self.inner.write_reg(kind, num, value, mask)
    }

    fn title_infos(&mut self) -> Vec<TitleInfoData> {
        self.record(NavCall::TitleInfos);
        self.inner.title_infos()
    }

    fn playlist_info(&mut self, playlist: i32) -> PlaylistInfoData {
        self.record(NavCall::PlaylistInfo { playlist });
        self.inner.playlist_info(playlist)
    }

    fn bdjo(&mut self, name: &str) -> Option<BdjoData> {
        self.record(NavCall::Bdjo { name: name.to_string() });
        self.inner.bdjo(name)
    }

    fn set_virtual_package(&mut self, path: &str, backup: bool) -> i32 {
        self.record(NavCall::SetVirtualPackage { path: path.to_string(), backup });
        self.inner.set_virtual_package(path, backup)
    }

    fn cache_bd_rom_file(&mut self, path: &str, cache: &str) -> i32 {
        self.record(NavCall::CacheBdRomFile { path: path.to_string(), cache: cache.to_string() });
        self.inner.cache_bd_rom_file(path, cache)
    }

    fn list_bd_files(&mut self, path: &str, bd_rom_only: bool) -> Vec<String> {
        self.record(NavCall::ListBdFiles { path: path.to_string(), bd_rom_only });
        self.inner.list_bd_files(path, bd_rom_only)
    }

    fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {
        self.inner.take_emissions()
    }
}
