//! What the platform asks of the player, the events the player sends back, and a record of the
//! calls.
//!
//! Handles are checked in `session` before a call gets here.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Reg {
    Psr,
    Gpr,
}

impl Reg {
    /// The number Java uses for the kind.
    pub fn wire(self) -> i32 {
        match self {
            Reg::Psr => 0,
            Reg::Gpr => 1,
        }
    }

    pub fn from_wire(v: i32) -> Option<Reg> {
        match v {
            0 => Some(Reg::Psr),
            1 => Some(Reg::Gpr),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TitleInfoData {
    pub title_number: i32,
    pub playlists: Vec<i32>,
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistInfoData {
    pub playlist: i32,
    pub clip_count: i32,
    pub mark_count: i32,
}

#[derive(Clone, Debug)]
pub struct BdjoAppEntry {
    pub oid: u32,
    pub aid: u32,
    /// The Xlet class as an internal name.
    pub xlet_class: String,
    /// The base directory, such as `00001` or `00001/base`; it leads to the jar and the home
    /// directory.
    pub base_dir: String,
}

#[derive(Clone, Debug)]
pub struct BdjoData {
    pub name: String,
    /// In table order.
    pub apps: Vec<BdjoAppEntry>,
}

/// What the player reports. The numbers must match libbluray's `bdj.h`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BdjEvent {
    /// Nothing; never sent.
    None,
    /// A title starts; the parameter is its number.
    Start,
    Stop,
    /// Register 102 changed, which BD+ uses.
    Psr102,
    Playlist,
    Playitem,
    Chapter,
    Mark,
    Pts,
    EndOfPlaylist,
    Seek,
    Rate,
    Angle,
    AudioStream,
    Subtitle,
    SecondaryStream,
    VkKey,
    /// A user operation was refused.
    UoMasked,
    Mouse,
}

impl BdjEvent {
    /// The number in `bdj.h`.
    pub fn wire(self) -> u32 {
        self as u32
    }

    pub const LAST: u32 = 18;

    pub fn from_wire(v: u32) -> Option<BdjEvent> {
        match v {
            0 => Some(BdjEvent::None),
            1 => Some(BdjEvent::Start),
            2 => Some(BdjEvent::Stop),
            3 => Some(BdjEvent::Psr102),
            4 => Some(BdjEvent::Playlist),
            5 => Some(BdjEvent::Playitem),
            6 => Some(BdjEvent::Chapter),
            7 => Some(BdjEvent::Mark),
            8 => Some(BdjEvent::Pts),
            9 => Some(BdjEvent::EndOfPlaylist),
            10 => Some(BdjEvent::Seek),
            11 => Some(BdjEvent::Rate),
            12 => Some(BdjEvent::Angle),
            13 => Some(BdjEvent::AudioStream),
            14 => Some(BdjEvent::Subtitle),
            15 => Some(BdjEvent::SecondaryStream),
            16 => Some(BdjEvent::VkKey),
            17 => Some(BdjEvent::UoMasked),
            18 => Some(BdjEvent::Mouse),
            _ => None,
        }
    }
}

/// One call to a [`Navigator`], with its arguments.
#[derive(Clone, Debug, PartialEq)]
pub enum NavCall {
    SelectPlaylist {
        playlist: i32,
        playitem: i32,
        playmark: i32,
        /// In ms.
        time: i64,
    },
    SelectTitle {
        title: i32,
    },
    Seek {
        playitem: i32,
        playmark: i32,
        /// In ms.
        time: i64,
    },
    TellTime,
    SelectAngle {
        angle: i32,
    },
    SelectRate {
        rate: f32,
        mode: i32,
    },
    SoundEffect {
        id: i32,
    },
    GetUoMask,
    SetUoMask {
        menu_call: bool,
        title_search: bool,
    },
    SetKeyInterest {
        mask: i32,
    },
    ReadReg {
        kind: Reg,
        num: i32,
    },
    WriteReg {
        kind: Reg,
        num: i32,
        value: i32,
        mask: u32,
    },
    TitleInfos,
    PlaylistInfo {
        playlist: i32,
    },
    Bdjo {
        name: String,
    },
    SetVirtualPackage {
        path: String,
        /// The psrBackup flag.
        backup: bool,
    },
    CacheBdRomFile {
        path: String,
        cache: String,
    },
    ListBdFiles {
        path: String,
        bd_rom_only: bool,
    },
}

/// The player, as Java sees it.
pub trait Navigator {
    /// Starts a playlist; false when that fails.
    fn select_playlist(&mut self, playlist: i32, playitem: i32, playmark: i32, time: i64) -> bool;
    /// Starts a title of either kind; false when that fails.
    fn select_title(&mut self, title: i32) -> bool;
    /// Jumps within the playlist; returns the time playback landed on.
    fn seek(&mut self, playitem: i32, playmark: i32, time: i64) -> i64;
    fn tell_time(&mut self) -> i64;
    /// Switches the angle; false when that fails.
    fn select_angle(&mut self, angle: i32) -> bool;
    /// Changes the playback rate; false when that fails.
    fn select_rate(&mut self, rate: f32, mode: i32) -> bool;
    /// Plays a menu sound; false when there is none.
    fn sound_effect(&mut self, id: i32) -> bool;
    fn get_uo_mask(&mut self) -> u64;
    /// Masks menu calls and title searches, or allows them again.
    fn set_uo_mask(&mut self, menu_call: bool, title_search: bool);
    fn set_key_interest(&mut self, mask: i32);
    fn read_reg(&mut self, kind: Reg, num: i32) -> i32;
    /// Writes the bits of a register that are set in `mask`; returns its value afterwards.
    fn write_reg(&mut self, kind: Reg, num: i32, value: i32, mask: u32) -> i32;
    fn title_infos(&mut self) -> Vec<TitleInfoData>;
    fn playlist_info(&mut self, playlist: i32) -> PlaylistInfoData;
    /// Reads a BDJO file; `None` when it is missing or broken.
    fn bdjo(&mut self, name: &str) -> Option<BdjoData>;
    fn set_virtual_package(&mut self, _path: &str, _backup: bool) -> i32 {
        0
    }
    /// Notes that a disc file is copied to the cache; the platform does the copying.
    fn cache_bd_rom_file(&mut self, _path: &str, _cache: &str) -> i32 {
        0
    }
    fn list_bd_files(&mut self, _path: &str, _bd_rom_only: bool) -> Vec<String> {
        Vec::new()
    }
    /// Takes the events that register writes have caused. They are delivered after the navigator
    /// lock is released, so that a listener can call back in.
    fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {
        Vec::new()
    }
    /// Shows part of the video in a part of the screen: x, y, width and height as fractions.
    fn show_video(&mut self, _source: [f32; 4], _destination: [f32; 4]) {}
}
