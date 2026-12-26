//! `BLURAY_DISC_INFO`.

use std::ptr::{null, null_mut};

use bodyjar::{Player, TitleEntry};

use crate::handle::{with, Bluray};
use crate::memory::{char_array, Arena, Tree};
use crate::types::{DiscInfo, Title};

pub type InfoTable = Tree<DiscInfo>;

impl InfoTable {
    pub fn without_disc() -> Self {
        Tree::build(|_| empty())
    }

    pub fn read(player: &Player) -> Self {
        Tree::build(|arena| fill(arena, player))
    }
}

fn empty() -> DiscInfo {
    DiscInfo {
        bluray_detected: 0,
        disc_name: null(),
        udf_volume_id: null(),
        disc_id: [0; 20],
        no_menu_support: 0,
        first_play_supported: 0,
        top_menu_supported: 0,
        num_titles: 0,
        titles: null(),
        first_play: null(),
        top_menu: null(),
        num_hdmv_titles: 0,
        num_bdj_titles: 0,
        num_unsupported_titles: 0,
        bdj_detected: 0,
        bdj_supported: 1,
        libjvm_detected: 1,
        bdj_handled: 1,
        bdj_org_id: [0; 9],
        bdj_disc_id: [0; 33],
        video_format: 0,
        frame_rate: 0,
        content_exist_3d: 0,
        initial_output_mode_preference: 0,
        provider_data: [0; 32],
        aacs_detected: 0,
        libaacs_detected: 0,
        aacs_handled: 0,
        aacs_error_code: 0,
        aacs_mkbv: 0,
        bdplus_detected: 0,
        libbdplus_detected: 0,
        bdplus_handled: 0,
        bdplus_gen: 0,
        bdplus_date: 0,
        initial_dynamic_range_type: 0,
    }
}

fn fill(arena: &mut Arena, player: &Player) -> DiscInfo {
    let info = player.info();
    let mut out = empty();
    if let Some(name) = &info.volume_id {
        out.udf_volume_id = arena.text(name);
    }
    let Some(index) = &info.index else {
        let playlists = player.disc().playlists().unwrap_or_default();
        out.bluray_detected = (!playlists.is_empty()).into();
        out.no_menu_support = 1;
        return out;
    };
    let mut title = |entry: &TitleEntry| Title {
        name: entry.name.as_ref().map_or(null_mut(), |name| arena.text(name)),
        interactive: entry.interactive.into(),
        accessible: entry.accessible.into(),
        hidden: entry.hidden.into(),
        bdj: entry.bdj.into(),
        id_ref: entry.object,
    };
    // The top menu is title 0; first play has the place after the last one.
    let mut special = |entry: &Option<TitleEntry>| entry.as_ref().map_or(NO_TITLE, &mut title);
    let ends = [special(&info.top_menu), special(&info.first_play)];
    let [top_menu, first_play] = ends;
    let mut titles = vec![top_menu];
    titles.extend(info.titles.iter().map(&mut title));
    titles.push(first_play);
    let count = titles.len();
    let first: *const Title = arena.array(titles);
    let pointers: Vec<*const Title> = (0..count).map(|i| first.wrapping_add(i)).collect();
    if info.top_menu.is_some() {
        out.top_menu = pointers[0];
    }
    if info.first_play.is_some() {
        out.first_play = pointers[count - 1];
    }
    out.titles = arena.array(pointers);
    if let Some(name) = &info.name {
        out.disc_name = arena.text(name);
    }
    out.bluray_detected = 1;
    out.top_menu_supported = info.top_menu.is_some().into();
    out.first_play_supported = info.first_play.is_some().into();
    out.num_titles = info.titles.len() as u32;
    out.num_bdj_titles = info.titles.iter().filter(|t| t.bdj).count() as u32;
    out.num_hdmv_titles = out.num_titles - out.num_bdj_titles;
    out.video_format = index.app_info.video_format;
    out.frame_rate = index.app_info.frame_rate;
    out.content_exist_3d = index.app_info.content_exist_flag.into();
    out.initial_output_mode_preference = index.app_info.initial_output_mode_preference.into();
    out.provider_data = index.app_info.user_data;
    out.initial_dynamic_range_type = index.app_info.initial_dynamic_range_type;
    if info.has_bdj() {
        out.bdj_detected = 1;
        out.bdj_org_id = char_array(&hex(&info.organisation_id));
        out.bdj_disc_id = char_array(&hex(&info.disc_id));
    }
    out
}

const NO_TITLE: Title =
    Title { name: null(), interactive: 0, accessible: 0, hidden: 0, bdj: 0, id_ref: 0 };

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[no_mangle]
pub unsafe extern "C" fn bd_get_disc_info(bd: *mut Bluray) -> *const DiscInfo {
    with(bd, null(), |bd| Some(bd.disc.get().map_or(&bd.no_disc, |d| &d.info).as_ptr()))
}
