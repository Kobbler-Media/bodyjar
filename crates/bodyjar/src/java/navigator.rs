//! The player as BD-J sees it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bdj_disc::Bdmv;
use bdj_platform::navigator::{
    BdjEvent, BdjoData, Navigator, PlaylistInfoData, Reg, TitleInfoData,
};
use bdj_platform::playback::disc::DiscStructure;
use bdj_player::Disc;

use crate::core::Core;

pub(super) struct CoreNavigator {
    core: Arc<Mutex<Core>>,
    disc: Arc<Disc>,
    /// Read when a disc first asks: it takes every playlist file.
    structure: Option<DiscStructure>,
}

impl CoreNavigator {
    pub fn new(core: Arc<Mutex<Core>>, disc: Arc<Disc>) -> Self {
        Self { core, disc, structure: None }
    }

    fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn structure(&mut self) -> Option<&DiscStructure> {
        if self.structure.is_none() {
            let read = DiscStructure::from_bdmv(&Bdmv::new(&**self.disc.files()));
            match read {
                Ok(structure) => self.structure = Some(structure),
                Err(e) => self.core().log.error(format!("disc structure: {e}")),
            }
        }
        self.structure.as_ref()
    }
}

impl Navigator for CoreNavigator {
    fn select_playlist(&mut self, playlist: i32, playitem: i32, playmark: i32, time: i64) -> bool {
        self.core().java_select(playlist, playitem, playmark, time)
    }

    fn select_title(&mut self, title: i32) -> bool {
        self.core().java_title(title)
    }

    fn seek(&mut self, playitem: i32, playmark: i32, time: i64) -> i64 {
        self.core().java_seek(playitem, playmark, time)
    }

    fn tell_time(&mut self) -> i64 {
        self.core().java_time()
    }

    fn select_angle(&mut self, angle: i32) -> bool {
        self.core().java_angle(angle)
    }

    fn select_rate(&mut self, rate: f32, mode: i32) -> bool {
        self.core().java_rate(rate, mode)
    }

    fn show_video(&mut self, source: [f32; 4], destination: [f32; 4]) {
        self.core().java_show_video(source, destination);
    }

    fn sound_effect(&mut self, id: i32) -> bool {
        self.core().java_sound(id)
    }

    fn get_uo_mask(&mut self) -> u64 {
        self.core().operations().0
    }

    fn set_uo_mask(&mut self, menu_call: bool, title_search: bool) {
        self.core().java_set_operations(menu_call, title_search);
    }

    fn set_key_interest(&mut self, mask: i32) {
        self.core().java_key_interest(mask);
    }

    fn read_reg(&mut self, kind: Reg, num: i32) -> i32 {
        self.core().java_read(kind, num)
    }

    fn write_reg(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32 {
        self.core().java_write(kind, num, value, mask)
    }

    fn title_infos(&mut self) -> Vec<TitleInfoData> {
        self.structure().map(DiscStructure::title_infos).unwrap_or_default()
    }

    fn playlist_info(&mut self, playlist: i32) -> PlaylistInfoData {
        let known = u32::try_from(playlist).ok().and_then(|n| self.disc.playlist(n).ok());
        known.map_or(PlaylistInfoData { playlist: -1, ..Default::default() }, |mpls| PlaylistInfoData {
            playlist,
            clip_count: mpls.play_items.len() as i32,
            mark_count: mpls.marks.len() as i32,
        })
    }

    fn bdjo(&mut self, name: &str) -> Option<BdjoData> {
        self.structure()?.bdjo(name)
    }

    fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {
        self.core().take_java_events()
    }
}
