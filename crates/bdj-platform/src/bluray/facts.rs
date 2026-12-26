//! `org.bodyjar.DiscTitles`: what the disc's own files say about its titles.

use std::sync::Arc;

use bdj_disc::bdmv::{Bdmv, ObjectRef, PlaybackType};
use bdj_disc::mpls::{MplsStream, MplsStreams};
use bdj_disc::{DirEntry, DiscFiles, DiscSource, Error};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::vfs::{Vfs, VfsError};
use bdj_vm::{Machine, Value};

use crate::awt::list::{new_array, new_int_array};
use crate::bluray::nav;
use crate::natutil::int_arg;
use crate::session::Session;
use crate::table::Ret;
use crate::titles::{TITLE_FIRST_PLAY, TITLE_TOP_MENU};

const CLASS: &str = "org/bodyjar/DiscTitles";
const SUSPENDED: i32 = 65534;
const LAST_TITLE: i32 = 999;

/// The machine's files as the disc parsers read them: whole files only.
pub(super) struct Files(Arc<dyn Vfs>);

impl DiscFiles for Files {
    fn open(&self, path: &str) -> bdj_disc::Result<Box<dyn DiscSource>> {
        Err(Error::NotFound(path.into()))
    }

    fn list(&self, dir: &str) -> bdj_disc::Result<Vec<DirEntry>> {
        Err(Error::NotFound(dir.into()))
    }

    fn read(&self, path: &str) -> bdj_disc::Result<Vec<u8>> {
        self.0.read_file(path).map_err(|e| match e {
            VfsError::NotFound => Error::NotFound(path.into()),
            other => Error::format(other),
        })
    }
}

pub(super) fn files(c: &NativeCtx<'_>) -> Option<Files> {
    c.get_vfs().map(Files)
}

fn object(c: &NativeCtx<'_>, title: i32) -> Option<ObjectRef> {
    let index = Bdmv::new(&files(c)?).index().ok()?;
    match title {
        TITLE_TOP_MENU => Some(index.top_menu.object),
        TITLE_FIRST_PLAY => Some(index.first_play.object),
        n => index.titles.get(usize::try_from(n).ok()?.checked_sub(1)?).map(|t| t.object.clone()),
    }
}

fn exists(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let title = int_arg(a, 0);
    let known = if s.titles_managed() {
        s.title_exists(title)
    } else {
        let last = files(c).and_then(|f| Bdmv::new(&f).index().ok()).map_or(LAST_TITLE, |i| i.titles.len() as i32);
        (0..=last).contains(&title) || title == SUSPENDED || title == TITLE_FIRST_PLAY
    };
    Ok(Some(Value::Int(known.into())))
}

fn numbers(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let index = files(c).and_then(|f| Bdmv::new(&f).index().ok());
    let numbers = match index {
        Some(index) => (0..=index.titles.len() as i32).chain([TITLE_FIRST_PLAY]).collect(),
        None => title_infos(s).iter().map(|t| t.title_number).collect::<Vec<_>>(),
    };
    Ok(Some(Value::Ref(new_int_array(c.machine(), &numbers)?)))
}

fn title_infos(s: &Session) -> Vec<crate::navigator::TitleInfoData> {
    nav(s).map_or_else(Vec::new, |n| n.lock().unwrap_or_else(|e| e.into_inner()).title_infos())
}

fn title_type(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (kind, playback) = match object(c, int_arg(a, 0)) {
        Some(ObjectRef::Bdj(o)) => ("BDJ", o.playback_type),
        Some(ObjectRef::Hdmv(o)) => ("HDMV", o.playback_type),
        None => return Ok(Some(Value::Ref(bdj_vm::mem::JRef::NULL))),
    };
    let playback = match playback {
        PlaybackType::Movie => "MOVIE",
        PlaybackType::Interactive => "INTERACTIVE",
    };
    Ok(Some(Value::Ref(c.new_string(&format!("{kind}_{playback}"))?)))
}

fn autostarts(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let bdjo = match object(c, int_arg(a, 0)) {
        Some(ObjectRef::Bdj(o)) => files(c).and_then(|f| Bdmv::new(&f).bdjo(&o.name).ok()),
        _ => None,
    };
    let starts = bdjo.is_some_and(|b| b.accessible_playlists.autostart_first_playlist);
    Ok(Some(Value::Int(starts.into())))
}

fn play_lists(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let title = int_arg(a, 0);
    let lists = title_infos(s).into_iter().find(|t| t.title_number == title).map(|t| t.playlists);
    Ok(Some(Value::Ref(new_int_array(c.machine(), &lists.unwrap_or_default())?)))
}

fn play_items(a: &[Value], _: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let count = nav(s).map_or(0, |n| {
        n.lock().unwrap_or_else(|e| e.into_inner()).playlist_info(int_arg(a, 0)).clip_count
    });
    Ok(Some(Value::Int(count.max(0))))
}

/// The `CodingType` constant of a stream coding, or nothing for one the API cannot name.
fn coding(code: u8) -> &'static str {
    match code {
        0x02 => "MPEG2_VIDEO",
        0x1B => "MPEG4_AVC_VIDEO",
        0xEA => "SMPTE_VC1_VIDEO",
        0x80 => "LPCM_AUDIO",
        0x81 => "DOLBY_AC3_AUDIO",
        0x82 => "DTS_AUDIO",
        0x83 => "DOLBY_LOSSLESS_AUDIO",
        0x84 | 0xA1 => "DOLBY_DIGITAL_PLUS_AUDIO",
        0x85 => "DTS_HD_AUDIO_EXCEPT_XLL",
        0x86 => "DTS_HD_AUDIO_XLL",
        0xA2 => "DTS_HD_AUDIO_LBR",
        0x90 => "PRESENTATION_GRAPHICS",
        0x91 => "INTERACTIVE_GRAPHICS",
        0x92 => "TEXT_SUBTITLE",
        _ => "",
    }
}

fn describe(kind: &str, streams: &[MplsStream]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, stream) in streams.iter().enumerate() {
        out.extend([
            kind.to_string(),
            (i + 1).to_string(),
            coding(stream.attributes.coding_type).to_string(),
            stream.attributes.lang.clone(),
            stream.sub_path_id.map_or(-1, i32::from).to_string(),
        ]);
    }
    out
}

/// The streams of play item `a[1]` of playlist `a[0]`.
fn item_streams(a: &[Value], c: &NativeCtx<'_>) -> Option<MplsStreams> {
    let list = Bdmv::new(&files(c)?).mpls(&format!("{:05}", int_arg(a, 0))).ok()?;
    let item = usize::try_from(int_arg(a, 1)).ok()?;
    list.play_items.into_iter().nth(item).map(|i| i.streams)
}

fn video_size(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let format = item_streams(a, c).and_then(|s| s.video.first().map(|v| v.attributes.format));
    let size = match format {
        Some(1 | 3) => [720, 480],
        Some(2 | 7) => [720, 576],
        Some(5) => [1280, 720],
        Some(4 | 6) => [1920, 1080],
        Some(8) => [3840, 2160],
        _ => return Ok(Some(Value::Ref(JRef::NULL))),
    };
    Ok(Some(Value::Ref(new_int_array(c.machine(), &size)?)))
}

fn streams(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let mut texts = Vec::new();
    if let Some(s) = item_streams(a, c) {
        for (kind, group) in [
            ("V1", &s.video),
            ("A1", &s.audio),
            ("P", &s.pg),
            ("IG", &s.ig),
            ("V2", &s.secondary_video),
            ("A2", &s.secondary_audio),
        ] {
            texts.extend(describe(kind, group));
        }
    }
    let mut strings = Vec::new();
    for text in &texts {
        strings.push(c.new_string(text)?);
    }
    Ok(Some(Value::Ref(new_array(c.machine(), "java/lang/String", &strings)?)))
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    type Body = fn(&[Value], &mut NativeCtx<'_>, &Session) -> Ret;
    let natives: [(&str, &str, Body); 8] = [
        ("numbers", "()[I", numbers),
        ("exists", "(I)Z", exists),
        ("type", "(I)Ljava/lang/String;", title_type),
        ("autostartsPlayList", "(I)Z", autostarts),
        ("playLists", "(I)[I", play_lists),
        ("playItems", "(I)I", play_items),
        ("videoSize", "(II)[I", video_size),
        ("streams", "(II)[Ljava/lang/String;", streams),
    ];
    machine.with_natives(|r| {
        for (name, desc, body) in natives {
            let s = Arc::clone(session);
            r.register(CLASS, name, desc, move |args, ctx| body(args, ctx, &s));
        }
    });
}
