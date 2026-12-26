//! The structures of `include/libbluray`, field by field.

use std::ffi::{c_char, c_int, c_uint, c_void};

#[repr(C)]
pub struct Title {
    pub name: *const c_char,
    pub interactive: u8,
    pub accessible: u8,
    pub hidden: u8,
    pub bdj: u8,
    pub id_ref: u32,
}

#[repr(C)]
pub struct DiscInfo {
    pub bluray_detected: u8,
    pub disc_name: *const c_char,
    pub udf_volume_id: *const c_char,
    pub disc_id: [u8; 20],
    pub no_menu_support: u8,
    pub first_play_supported: u8,
    pub top_menu_supported: u8,
    pub num_titles: u32,
    pub titles: *const *const Title,
    pub first_play: *const Title,
    pub top_menu: *const Title,
    pub num_hdmv_titles: u32,
    pub num_bdj_titles: u32,
    pub num_unsupported_titles: u32,
    pub bdj_detected: u8,
    pub bdj_supported: u8,
    pub libjvm_detected: u8,
    pub bdj_handled: u8,
    pub bdj_org_id: [c_char; 9],
    pub bdj_disc_id: [c_char; 33],
    pub video_format: u8,
    pub frame_rate: u8,
    pub content_exist_3d: u8,
    pub initial_output_mode_preference: u8,
    pub provider_data: [u8; 32],
    pub aacs_detected: u8,
    pub libaacs_detected: u8,
    pub aacs_handled: u8,
    pub aacs_error_code: c_int,
    pub aacs_mkbv: c_int,
    pub bdplus_detected: u8,
    pub libbdplus_detected: u8,
    pub bdplus_handled: u8,
    pub bdplus_gen: u8,
    pub bdplus_date: u32,
    pub initial_dynamic_range_type: u8,
}

#[repr(C)]
pub struct StreamInfo {
    pub coding_type: u8,
    pub format: u8,
    pub rate: u8,
    pub char_code: u8,
    pub lang: [u8; 4],
    pub pid: u16,
    pub aspect: u8,
    pub subpath_id: u8,
    pub dynamic_range_type: u8,
    pub color_space: u8,
    pub cr_flag: u8,
    pub hdr_plus_flag: u8,
}

#[repr(C)]
pub struct ClipInfo {
    pub pkt_count: u32,
    pub still_mode: u8,
    pub still_time: u16,
    pub video_stream_count: u8,
    pub audio_stream_count: u8,
    pub pg_stream_count: u8,
    pub ig_stream_count: u8,
    pub sec_audio_stream_count: u8,
    pub sec_video_stream_count: u8,
    pub dv_stream_count: u8,
    pub video_streams: *mut StreamInfo,
    pub audio_streams: *mut StreamInfo,
    pub pg_streams: *mut StreamInfo,
    pub ig_streams: *mut StreamInfo,
    pub sec_audio_streams: *mut StreamInfo,
    pub sec_video_streams: *mut StreamInfo,
    pub dv_streams: *mut StreamInfo,
    pub start_time: u64,
    pub in_time: u64,
    pub out_time: u64,
    pub clip_id: [c_char; 6],
}

#[repr(C)]
pub struct Chapter {
    pub idx: u32,
    pub start: u64,
    pub duration: u64,
    pub offset: u64,
    pub clip_ref: c_uint,
    pub chapter_name: *const c_char,
}

#[repr(C)]
pub struct Mark {
    pub idx: u32,
    pub kind: c_int,
    pub start: u64,
    pub duration: u64,
    pub offset: u64,
    pub clip_ref: c_uint,
}

#[repr(C)]
pub struct TitleInfo {
    pub idx: u32,
    pub playlist: u32,
    pub duration: u64,
    pub clip_count: u32,
    pub angle_count: u8,
    pub chapter_count: u32,
    pub mark_count: u32,
    pub clips: *mut ClipInfo,
    pub chapters: *mut Chapter,
    pub marks: *mut Mark,
    pub mvc_base_view_r_flag: u8,
    pub sdr_conversion_notification_flag: u8,
}

#[repr(C)]
pub struct SoundEffect {
    pub num_channels: u8,
    pub num_frames: u32,
    pub samples: *const i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Event {
    pub event: u32,
    pub param: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaletteEntry {
    pub y: u8,
    pub cr: u8,
    pub cb: u8,
    pub t: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub len: u16,
    pub color: u16,
}

#[repr(C)]
pub struct Overlay {
    pub pts: i64,
    pub plane: u8,
    pub cmd: u8,
    pub palette_update_flag: u8,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub palette: *const PaletteEntry,
    pub img: *const Run,
}

#[repr(C)]
pub struct ArgbOverlay {
    pub pts: i64,
    pub plane: u8,
    pub cmd: u8,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub stride: u16,
    pub argb: *const u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DirtyArea {
    pub x0: u16,
    pub y0: u16,
    pub x1: u16,
    pub y1: u16,
}

#[repr(C)]
pub struct ArgbBuffer {
    pub lock: Option<unsafe extern "C" fn(*mut ArgbBuffer)>,
    pub unlock: Option<unsafe extern "C" fn(*mut ArgbBuffer)>,
    pub buf: [*mut u32; 6],
    pub width: c_int,
    pub height: c_int,
    pub dirty: [DirtyArea; 3],
}

pub type OverlayProc = unsafe extern "C" fn(*mut c_void, *const Overlay);
pub type ArgbOverlayProc = unsafe extern "C" fn(*mut c_void, *const ArgbOverlay);

#[repr(C)]
pub struct File {
    pub internal: *mut c_void,
    pub close: Option<unsafe extern "C" fn(*mut File)>,
    pub seek: Option<unsafe extern "C" fn(*mut File, i64, i32) -> i64>,
    pub tell: Option<unsafe extern "C" fn(*mut File) -> i64>,
    pub eof: Option<unsafe extern "C" fn(*mut File) -> c_int>,
    pub read: Option<unsafe extern "C" fn(*mut File, *mut u8, i64) -> i64>,
    pub write: Option<unsafe extern "C" fn(*mut File, *const u8, i64) -> i64>,
}

#[repr(C)]
pub struct DirEntry {
    pub d_name: [c_char; 256],
}

#[repr(C)]
pub struct Dir {
    pub internal: *mut c_void,
    pub close: Option<unsafe extern "C" fn(*mut Dir)>,
    pub read: Option<unsafe extern "C" fn(*mut Dir, *mut DirEntry) -> c_int>,
}

pub type FileOpener = unsafe extern "C" fn(*const c_char, *const c_char) -> *mut File;
pub type DirOpener = unsafe extern "C" fn(*const c_char) -> *mut Dir;
pub type RelativeFileOpener = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut File;
pub type RelativeDirOpener = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut Dir;
pub type ReadBlocks = unsafe extern "C" fn(*mut c_void, *mut c_void, c_int, c_int) -> c_int;

#[repr(C)]
pub struct MetaThumbnail {
    pub path: *mut c_char,
    pub xres: u32,
    pub yres: u32,
}

#[repr(C)]
pub struct MetaTitle {
    pub title_number: u32,
    pub title_name: *mut c_char,
}

#[repr(C)]
pub struct MetaLibrary {
    pub language_code: [c_char; 4],
    pub filename: *mut c_char,
    pub di_name: *mut c_char,
    pub di_alternative: *mut c_char,
    pub di_num_sets: u8,
    pub di_set_number: u8,
    pub toc_count: u32,
    pub toc_entries: *mut MetaTitle,
    pub thumb_count: u8,
    pub thumbnails: *mut MetaThumbnail,
}
