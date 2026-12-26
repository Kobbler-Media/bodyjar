//! A `Navigator` for tests: it records every call and answers from what the test put in.

use std::collections::HashMap;

use crate::navigator::{
    BdjoAppEntry, BdjoData, NavCall, Navigator, PlaylistInfoData, Reg, TitleInfoData,
};
use crate::recording::RecordNav;

pub struct MockNavigator {
    pub calls: Vec<NavCall>,
    pub psrs: HashMap<i32, i32>,
    pub gprs: HashMap<i32, i32>,
    pub uo_mask: u64,
    pub titles: Vec<TitleInfoData>,
    pub playlists: HashMap<i32, PlaylistInfoData>,
    pub bdjos: HashMap<String, BdjoData>,
    /// What `tell_time` answers.
    pub time_ms: i64,
    /// What `seek` answers.
    pub seek_result_ms: i64,
    pub select_ok: bool,
    pub sound_ok: bool,
    /// Whether selecting a playlist writes the registers a player would; off by default. An Xlet
    /// may compare the playlist register with what it asked for.
    pub psr_on_select: bool,
}

impl MockNavigator {
    /// No disc and no successful selects.
    pub fn new() -> MockNavigator {
        MockNavigator {
            calls: Vec::new(),
            psrs: HashMap::new(),
            gprs: HashMap::new(),
            uo_mask: 0,
            titles: Vec::new(),
            playlists: HashMap::new(),
            bdjos: HashMap::new(),
            time_ms: 0,
            seek_result_ms: 0,
            select_ok: false,
            sound_ok: false,
            psr_on_select: false,
        }
    }

    /// A disc with one title, two playlists and a BDJO that names one application.
    pub fn with_synthetic_app(oid: u32, aid: u32, xlet_class: &str) -> MockNavigator {
        let mut m = MockNavigator::new();
        m.titles.push(TitleInfoData {
            title_number: 0,
            playlists: vec![0, 1],
        });
        for p in [0, 1] {
            m.playlists.insert(
                p,
                PlaylistInfoData {
                    playlist: p,
                    clip_count: 1,
                    mark_count: 0,
                },
            );
        }
        let name = "00001.bdjo".to_string();
        m.bdjos.insert(
            name.clone(),
            BdjoData {
                name,
                apps: vec![BdjoAppEntry {
                    oid,
                    aid,
                    xlet_class: xlet_class.to_string(),
                    base_dir: "00001".to_string(),
                }],
            },
        );
        m.select_ok = true;
        m
    }

    /// The playlist from its start: its number, first angle, first item, time and first chapter.
    fn open_playlist_psrs(&mut self, playlist: i32) {
        for (num, value) in [(6, playlist), (3, 1), (7, 0), (8, 0), (5, 1)] {
            self.write_reg(Reg::Psr, num, value, u32::MAX);
        }
    }

    pub fn call_names(&self) -> Vec<String> {
        self.calls
            .iter()
            .map(|c| format!("{c:?}").splitn(2, ' ').next().unwrap_or("?").to_string())
            .collect()
    }

    fn reg_map(&self, kind: Reg) -> &HashMap<i32, i32> {
        match kind {
            Reg::Psr => &self.psrs,
            Reg::Gpr => &self.gprs,
        }
    }

    fn reg_map_mut(&mut self, kind: Reg) -> &mut HashMap<i32, i32> {
        match kind {
            Reg::Psr => &mut self.psrs,
            Reg::Gpr => &mut self.gprs,
        }
    }
}

impl Default for MockNavigator {
    fn default() -> MockNavigator {
        MockNavigator::new()
    }
}

impl RecordNav for MockNavigator {
    fn call_log(&mut self) -> &mut Vec<NavCall> {
        &mut self.calls
    }
}

impl Navigator for MockNavigator {
    fn select_playlist(&mut self, playlist: i32, playitem: i32, playmark: i32, time: i64) -> bool {
        self.record(NavCall::SelectPlaylist {
            playlist,
            playitem,
            playmark,
            time,
        });
        if self.psr_on_select && self.select_ok && playlist >= 0 {
            self.open_playlist_psrs(playlist);
        }
        self.select_ok
    }

    fn select_title(&mut self, title: i32) -> bool {
        self.record(NavCall::SelectTitle { title });
        if self.psr_on_select && self.select_ok && title >= 0 {
            let _ = self.write_reg(Reg::Psr, 4, title, u32::MAX);
            if let Some(first) = self
                .titles
                .iter()
                .find(|t| t.title_number == title)
                .and_then(|t| t.playlists.first().copied())
            {
                self.open_playlist_psrs(first);
            }
        }
        self.select_ok
    }

    fn seek(&mut self, playitem: i32, playmark: i32, time: i64) -> i64 {
        self.record(NavCall::Seek {
            playitem,
            playmark,
            time,
        });
        self.seek_result_ms
    }

    fn tell_time(&mut self) -> i64 {
        self.record(NavCall::TellTime);
        self.time_ms
    }

    fn select_angle(&mut self, angle: i32) -> bool {
        self.record(NavCall::SelectAngle { angle });
        self.select_ok
    }

    fn select_rate(&mut self, rate: f32, mode: i32) -> bool {
        self.record(NavCall::SelectRate { rate, mode });
        self.select_ok
    }

    fn sound_effect(&mut self, id: i32) -> bool {
        self.record(NavCall::SoundEffect { id });
        self.sound_ok
    }

    fn get_uo_mask(&mut self) -> u64 {
        self.record(NavCall::GetUoMask);
        self.uo_mask
    }

    fn set_uo_mask(&mut self, menu_call: bool, title_search: bool) {
        self.record(NavCall::SetUoMask {
            menu_call,
            title_search,
        });
        self.uo_mask = (menu_call as u64) | ((title_search as u64) << 1);
    }

    fn set_key_interest(&mut self, mask: i32) {
        self.record(NavCall::SetKeyInterest { mask });
    }

    fn read_reg(&mut self, kind: Reg, num: i32) -> i32 {
        self.record(NavCall::ReadReg { kind, num });
        *self.reg_map(kind).get(&num).unwrap_or(&0)
    }

    fn write_reg(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32 {
        self.record(NavCall::WriteReg {
            kind,
            num,
            value,
            mask,
        });
        let m = self.reg_map_mut(kind);
        let old = *m.get(&num).unwrap_or(&0);
        let merged = (old & !mask as i32) | (value & mask as i32);
        m.insert(num, merged);
        merged
    }

    fn title_infos(&mut self) -> Vec<TitleInfoData> {
        self.record(NavCall::TitleInfos);
        self.titles.clone()
    }

    fn playlist_info(&mut self, playlist: i32) -> PlaylistInfoData {
        self.record(NavCall::PlaylistInfo { playlist });
        self.playlists
            .get(&playlist)
            .cloned()
            .unwrap_or_default()
    }

    fn bdjo(&mut self, name: &str) -> Option<BdjoData> {
        self.record(NavCall::Bdjo {
            name: name.to_string(),
        });
        self.bdjos.get(name).cloned()
    }

    fn set_virtual_package(&mut self, path: &str, backup: bool) -> i32 {
        self.record(NavCall::SetVirtualPackage {
            path: path.to_string(),
            backup,
        });
        0
    }

    fn cache_bd_rom_file(&mut self, path: &str, cache: &str) -> i32 {
        self.record(NavCall::CacheBdRomFile {
            path: path.to_string(),
            cache: cache.to_string(),
        });
        0
    }

    fn list_bd_files(&mut self, path: &str, bd_rom_only: bool) -> Vec<String> {
        self.record(NavCall::ListBdFiles {
            path: path.to_string(),
            bd_rom_only,
        });
        Vec::new()
    }
}