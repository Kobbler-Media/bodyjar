//! In-memory discs of fixture apps, one per test.

use std::collections::HashMap;

use bdj_disc::bdmv::{
    AccessiblePlaylists, AppInfo, BdjRef, BdjoApp, BdjoFile, HdmvCommand, HdmvRef, IndexFile,
    IndexTitle, KeyInterest, MovieObject, MovieObjectFile, ObjectRef, PlayItem, PlaybackType,
    TerminalInfo, TitleAccess,
};
use bdj_platform::titles::{ClassFiles, TitleSource};

pub const TITLE_BOUND: u8 = 3;
pub const DISC_BOUND: u8 = 1;
const JAR: &str = "00001";

pub struct FakeDisc {
    index: IndexFile,
    movie: MovieObjectFile,
    bdjos: HashMap<String, BdjoFile>,
    jars: HashMap<String, ClassFiles>,
}

/// What a title's index entry points at.
pub enum Entry {
    Apps(Vec<BdjoApp>),
    MovieObject(u16),
}

/// An autostart app: `name` and `behaviours` are the fixture's arguments.
pub fn app(name: &str, id: u16, binding: u8, behaviours: &[&str]) -> BdjoApp {
    let mut params = vec![name.to_string()];
    params.extend(behaviours.iter().map(|b| b.to_string()));
    BdjoApp {
        control_code: 1,
        app_type: 1,
        org_id: 0x7fff_0001,
        app_id: id,
        profiles: Vec::new(),
        priority: 1,
        binding,
        visibility: 0,
        names: Vec::new(),
        icon_locator: String::new(),
        icon_flags: 0,
        base_dir: JAR.to_string(),
        classpath_extension: String::new(),
        initial_class: "fx.TitleXlet".to_string(),
        params,
    }
}

/// An app of `fx.HabitXlet`.
pub fn habit(name: &str, id: u16, binding: u8, habit: &str) -> BdjoApp {
    BdjoApp { initial_class: "fx.HabitXlet".to_string(), ..app(name, id, binding, &[habit]) }
}

/// The app of `fx.KeepsXlet`.
pub fn keeps() -> BdjoApp {
    BdjoApp { initial_class: "fx.KeepsXlet".to_string(), ..app("keeps", 1, TITLE_BOUND, &[]) }
}

/// A movie object that sets GPR 3 to 7 and jumps to `title`.
pub fn jump_object(title: u32) -> MovieObject {
    let command = |group, subgroup, branch, set, operand_count, dst_is_value, dst, src| HdmvCommand {
        operand_count,
        group,
        subgroup,
        dst_is_value,
        src_is_value: true,
        branch,
        compare: 0,
        set,
        dst,
        src,
    };
    MovieObject {
        resume_intention_flag: false,
        menu_call_mask: false,
        title_search_mask: false,
        commands: vec![
            command(2, 0, 0, 1, 2, false, 3, 7),
            command(0, 1, 1, 0, 1, true, title, 0),
        ],
    }
}

impl FakeDisc {
    /// First Playback and Top Menu run movie objects 0 and 1, which jump
    /// to the given titles; `titles` are numbered from 1.
    pub fn new(first_play: u32, top_menu: u32, titles: Vec<Entry>) -> FakeDisc {
        let movie_object = |object_id| {
            ObjectRef::Hdmv(HdmvRef {
                playback_type: PlaybackType::Movie,
                object_id,
            })
        };
        let play_item = |object_id| PlayItem {
            object_type: 1,
            object: movie_object(object_id),
        };
        let mut bdjos = HashMap::new();
        let titles = titles
            .into_iter()
            .enumerate()
            .map(|(i, entry)| IndexTitle {
                access: TitleAccess::default(),
                object: match entry {
                    Entry::MovieObject(id) => movie_object(id),
                    Entry::Apps(apps) => {
                        let name = format!("{:05}", i + 1);
                        bdjos.insert(name.clone(), bdjo(apps));
                        ObjectRef::Bdj(BdjRef {
                            playback_type: PlaybackType::Movie,
                            name,
                        })
                    }
                },
            })
            .collect();
        FakeDisc {
            index: IndexFile {
                version: 0x0200,
                index_start: 0,
                extension_data_start: 0,
                app_info: AppInfo {
                    initial_output_mode_preference: false,
                    content_exist_flag: true,
                    initial_dynamic_range_type: 1,
                    video_format: 6,
                    frame_rate: 1,
                    user_data: [0; 32],
                },
                first_play: play_item(0),
                top_menu: play_item(1),
                titles,
            },
            movie: MovieObjectFile {
                version: 0x0200,
                extension_data_start: 0,
                objects: vec![jump_object(first_play), jump_object(top_menu)],
            },
            bdjos,
            jars: HashMap::new(),
        }
    }

    pub fn with_jar(mut self, name: &str, classes: ClassFiles) -> FakeDisc {
        self.jars.insert(name.to_string(), classes);
        self
    }

    /// Point First Playback straight at title `n`'s BDJO.
    pub fn with_direct_first_play(mut self, n: usize) -> FakeDisc {
        self.index.first_play = PlayItem {
            object_type: 2,
            object: self.index.titles[n - 1].object.clone(),
        };
        self
    }

    pub fn with_screen(mut self, title: usize, default_font: &str, havi_config: u8) -> FakeDisc {
        let bdjo = self.bdjos.get_mut(&format!("{title:05}")).expect("a BD-J title");
        bdjo.terminal_info.default_font = default_font.to_string();
        bdjo.terminal_info.initial_havi_config_id = havi_config;
        self
    }

    pub fn with_autostart_playlist(mut self, title: usize, playlist: &str) -> FakeDisc {
        let bdjo = self.bdjos.get_mut(&format!("{title:05}")).expect("a BD-J title");
        bdjo.accessible_playlists = AccessiblePlaylists {
            access_to_all: true,
            autostart_first_playlist: true,
            playlists: vec![playlist.to_string()],
        };
        self
    }

    pub fn without_bdjo(mut self, title: usize) -> FakeDisc {
        self.bdjos.remove(&format!("{title:05}"));
        self
    }
}

fn bdjo(apps: Vec<BdjoApp>) -> BdjoFile {
    BdjoFile {
        version: 0x0200,
        terminal_info: TerminalInfo {
            default_font: "*****".to_string(),
            initial_havi_config_id: 0,
            menu_call_mask: false,
            title_search_mask: true,
        },
        app_cache: Vec::new(),
        accessible_playlists: AccessiblePlaylists {
            access_to_all: true,
            autostart_first_playlist: false,
            playlists: Vec::new(),
        },
        apps,
        key_interest: KeyInterest {
            stop: true,
            ..KeyInterest::default()
        },
        file_access_paths: Vec::new(),
    }
}

impl TitleSource for FakeDisc {
    fn index(&self) -> &IndexFile {
        &self.index
    }

    fn movie_objects(&self) -> Result<MovieObjectFile, String> {
        Ok(self.movie.clone())
    }

    fn bdjo(&self, name: &str) -> Result<BdjoFile, String> {
        self.bdjos.get(name).cloned().ok_or_else(|| "missing".to_string())
    }

    fn class_files(&self, entry: &str) -> Result<ClassFiles, String> {
        if let Some(classes) = self.jars.get(entry) {
            return Ok(classes.clone());
        }
        if entry != JAR {
            return Err(format!("no {entry}"));
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/titles/classes/fx");
        let files = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
        files
            .map(|file| {
                let path = file?.path();
                let name = path.file_stem().expect("a class file").to_string_lossy();
                Ok((format!("fx/{name}"), std::fs::read(&path)?))
            })
            .collect::<std::io::Result<_>>()
            .map_err(|e| e.to_string())
    }
}
