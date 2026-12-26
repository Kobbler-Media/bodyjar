//! `.bdjo` files: the applications of a BD-J title and what they may use.

use crate::error::Result;
use crate::record::Record;


#[derive(Debug, Clone)]
pub struct TerminalInfo {
    /// Five-character name of the default font in `BDMV/AUXDATA`, or `*****` for none.
    pub default_font: String,
    /// HAVi screen configuration to start with. Valid only when there is no autostart playlist.
    pub initial_havi_config_id: u8,
    /// Whether the user may not call the menu.
    pub menu_call_mask: bool,
    /// Whether the user may not search for titles.
    pub title_search_mask: bool,
}

/// A JAR or directory a player should cache.
#[derive(Debug, Clone)]
pub struct AppCacheItem {
    /// 1 for a JAR file, 2 for a directory.
    pub item_type: u8,
    /// Five-character name of the JAR (without `.jar`) or directory in `BDMV/JAR`.
    pub ref_to_name: String,
    /// Menu language (PSR18) this entry is for. `*.*` means always, `%%%` when no other language
    /// matches.
    pub lang_code: String,
}

#[derive(Debug, Clone)]
pub struct AccessiblePlaylists {
    pub access_to_all: bool,
    pub autostart_first_playlist: bool,
    /// 5-character playlist names (without `.mpls`), e.g. `00800`.
    pub playlists: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppProfile {
    /// 1 for BD-ROM profile 1, 2 for profile 2.
    pub profile_number: u16,
    pub major_version: u8,
    pub minor_version: u8,
    pub micro_version: u8,
}

#[derive(Debug, Clone)]
pub struct AppName {
    /// Three-letter language code.
    pub lang: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct BdjoApp {
    /// 1 = autostart, 2 = present.
    pub control_code: u8,
    /// 1 for a BD-J application.
    pub app_type: u8,
    pub org_id: u32,
    /// Application id within the organisation.
    pub app_id: u16,
    pub profiles: Vec<AppProfile>,
    /// Priority when resources are short; higher wins.
    pub priority: u8,
    /// Binding bits. Bit 1 marks an app that belongs to its title.
    pub binding: u8,
    /// Raw 2-bit visibility code.
    pub visibility: u8,
    pub names: Vec<AppName>,
    /// Icon path, relative to `base_dir`.
    pub icon_locator: String,
    pub icon_flags: u16,
    /// `00000` is the root of `00000.jar`, `00000/base` its directory `base`.
    pub base_dir: String,
    /// Further class path entries, separated by `;`.
    pub classpath_extension: String,
    /// Name of the Xlet class.
    pub initial_class: String,
    pub params: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyInterest {
    pub play: bool,
    pub stop: bool,
    pub fast_forward: bool,
    pub rewind: bool,
    pub next_track: bool,
    pub previous_track: bool,
    pub pause: bool,
    pub still_off: bool,
    pub secondary_audio: bool,
    pub secondary_video: bool,
    pub subtitles: bool,
}

#[derive(Debug, Clone)]
pub struct BdjoFile {
    /// BDMV version as four ASCII digits: `0x30323030` is version 2.
    pub version: u32,
    pub terminal_info: TerminalInfo,
    pub app_cache: Vec<AppCacheItem>,
    pub accessible_playlists: AccessiblePlaylists,
    pub apps: Vec<BdjoApp>,
    pub key_interest: KeyInterest,
    /// Paths the apps may read, relative to the disc root. `.` allows all files.
    pub file_access_paths: Vec<String>,
}
impl BdjoFile {
    /// Parses the contents of a BDJO file. The sections follow each other in a fixed order, so the
    /// table of their addresses at byte 8 is not needed.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (file, version) = Record::open(data, b"BDJO")?;
        let mut rest = file.from(48)?;
        Ok(Self {
            version,
            terminal_info: TerminalInfo::take(&mut rest)?,
            app_cache: AppCacheItem::take_all(&mut rest)?,
            accessible_playlists: AccessiblePlaylists::take(&mut rest)?,
            apps: BdjoApp::take_all(&mut rest)?,
            key_interest: KeyInterest::from_bits(rest.take(4)?.u32(0)?),
            file_access_paths: {
                let len = rest.take(2)?.u16(0)?;
                split_paths(&rest.take(len.into())?.string())
            },
        })
    }

    /// The highest profile any app declares.
    pub fn highest_profile(&self) -> Option<AppProfile> {
        self.apps
            .iter()
            .flat_map(|a| a.profiles.iter().copied())
            .max_by_key(|p| {
                (
                    p.profile_number,
                    p.major_version,
                    p.minor_version,
                    p.micro_version,
                )
            })
    }

    pub fn autostart_app(&self) -> Option<&BdjoApp> {
        self.apps.iter().find(|a| a.control_code == 1)
    }
}

impl TerminalInfo {
    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let info = rest.take(14)?;
        let flags = info.u8(9)?;
        Ok(Self {
            default_font: info.text(4, 5)?,
            initial_havi_config_id: flags >> 4,
            menu_call_mask: flags & 8 != 0,
            title_search_mask: flags & 4 != 0,
        })
    }
}

impl AppCacheItem {
    fn take_all(rest: &mut Record<'_>) -> Result<Vec<Self>> {
        let count = rest.take(6)?.u8(4)?;
        let items = rest.entries::<12>(count.into())?.iter().map(|item| {
            let item = Record::new(item);
            Ok(Self {
                item_type: item.u8(0)?,
                ref_to_name: item.text(1, 5)?,
                lang_code: item.text(6, 3)?,
            })
        });
        items.collect()
    }
}

impl AccessiblePlaylists {
    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let head = rest.take(8)?.u16(4)?;
        let names = rest.entries::<6>(usize::from(head >> 5))?;
        Ok(Self {
            access_to_all: head & 0x10 != 0,
            autostart_first_playlist: head & 8 != 0,
            playlists: names.iter().map(|name| Record::new(name).text(0, 5)).collect::<Result<_>>()?,
        })
    }
}

impl BdjoApp {
    fn take_all(rest: &mut Record<'_>) -> Result<Vec<Self>> {
        let count = rest.take(6)?.u8(4)?;
        (0..count).map(|_| Self::take(rest)).collect()
    }

    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let head = rest.take(20)?;
        let profiles = rest.entries::<6>(usize::from(head.u8(18)? >> 4))?;
        let [priority, bits] = rest.take(2)?.array(0)?;
        Ok(Self {
            control_code: head.u8(0)?,
            app_type: head.u8(1)? >> 4,
            org_id: head.u32(2)?,
            app_id: head.u16(6)?,
            profiles: profiles.iter().map(AppProfile::decode).collect(),
            priority,
            binding: bits >> 6,
            visibility: bits >> 4 & 3,
            names: app_names(take_padded(rest, Prefix::Two)?).unwrap_or_default(),
            icon_locator: take_padded(rest, Prefix::One)?.string(),
            icon_flags: rest.take(2)?.u16(0)?,
            base_dir: take_padded(rest, Prefix::One)?.string(),
            classpath_extension: take_padded(rest, Prefix::One)?.string(),
            initial_class: take_padded(rest, Prefix::One)?.string(),
            params: strings(take_padded(rest, Prefix::One)?).unwrap_or_default(),
        })
    }
}

impl AppProfile {
    fn decode(&[high, low, major_version, minor_version, micro_version, _]: &[u8; 6]) -> Self {
        Self {
            profile_number: u16::from_be_bytes([high, low]),
            major_version,
            minor_version,
            micro_version,
        }
    }
}

impl KeyInterest {
    /// One bit for each key, from the top.
    fn from_bits(bits: u32) -> Self {
        let key = |n: u32| bits << n >> 31 == 1;
        Self {
            play: key(0),
            stop: key(1),
            fast_forward: key(2),
            rewind: key(3),
            next_track: key(4),
            previous_track: key(5),
            pause: key(6),
            still_off: key(7),
            secondary_audio: key(8),
            secondary_video: key(9),
            subtitles: key(10),
        }
    }
}

/// The size of a length field, in bytes.
#[derive(Clone, Copy)]
enum Prefix {
    One,
    Two,
}

/// The bytes that a length field announces. Field and bytes together are padded to an even size.
fn take_padded<'a>(rest: &mut Record<'a>, prefix: Prefix) -> Result<Record<'a>> {
    let len = match prefix {
        Prefix::One => rest.take(1)?.u8(0)?.into(),
        Prefix::Two => rest.take(2)?.u16(0)?,
    };
    let body = rest.take(len.into())?;
    let is_odd = match prefix {
        Prefix::One => len % 2 == 0,
        Prefix::Two => len % 2 == 1,
    };
    rest.take(is_odd.into())?;
    Ok(body)
}

/// Length-prefixed strings that fill `list` exactly.
fn strings(mut list: Record<'_>) -> Result<Vec<String>> {
    let mut out = Vec::new();
    while list.len() > 0 {
        let len = list.take(1)?.u8(0)?;
        out.push(list.take(len.into())?.string());
    }
    Ok(out)
}

/// As [`strings`], with a language code before each length.
fn app_names(mut list: Record<'_>) -> Result<Vec<AppName>> {
    let mut out = Vec::new();
    while list.len() > 0 {
        let head = list.take(4)?;
        let name = list.take(head.u8(3)?.into())?.string();
        out.push(AppName { lang: head.text(0, 3)?, name });
    }
    Ok(out)
}

fn split_paths(paths: &str) -> Vec<String> {
    paths.split(';').filter(|path| !path.is_empty()).map(str::to_string).collect()
}
