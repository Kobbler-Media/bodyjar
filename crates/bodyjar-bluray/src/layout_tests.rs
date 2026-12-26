//! Checks the structures here against the headers, with a C compiler.

use std::mem::{offset_of, size_of};
use std::path::Path;
use std::process::Command;

use crate::{clpi, extensions, types};

macro_rules! layout {
    ($out:ident, $c:literal = $rust:ty { $($field:ident $(as $name:literal)?),* $(,)? }) => {
        $out.push((format!("sizeof({})", $c), size_of::<$rust>()));
        $(
            #[allow(unused_mut, unused_assignments)]
            let mut name = stringify!($field);
            $(name = $name;)?
            $out.push((format!("offsetof({}, {name})", $c), offset_of!($rust, $field)));
        )*
    };
}

fn libbluray() -> Vec<(String, usize)> {
    let mut all = Vec::new();
    layout!(all, "BLURAY_TITLE" = types::Title { name, interactive, accessible, hidden, bdj, id_ref });
    layout!(all, "BLURAY_DISC_INFO" = types::DiscInfo {
        bluray_detected, disc_name, udf_volume_id, disc_id, no_menu_support, first_play_supported,
        top_menu_supported, num_titles, titles, first_play, top_menu, num_hdmv_titles,
        num_bdj_titles, num_unsupported_titles, bdj_detected, bdj_supported, libjvm_detected,
        bdj_handled, bdj_org_id, bdj_disc_id, video_format, frame_rate,
        content_exist_3d as "content_exist_3D", initial_output_mode_preference, provider_data,
        aacs_detected, libaacs_detected, aacs_handled, aacs_error_code, aacs_mkbv,
        bdplus_detected, libbdplus_detected, bdplus_handled, bdplus_gen, bdplus_date,
        initial_dynamic_range_type,
    });
    layout!(all, "BLURAY_STREAM_INFO" = types::StreamInfo {
        coding_type, format, rate, char_code, lang, pid, aspect, subpath_id, dynamic_range_type,
        color_space, cr_flag, hdr_plus_flag,
    });
    layout!(all, "BLURAY_CLIP_INFO" = types::ClipInfo {
        pkt_count, still_mode, still_time, video_stream_count, audio_stream_count, pg_stream_count,
        ig_stream_count, sec_audio_stream_count, sec_video_stream_count, dv_stream_count,
        video_streams, audio_streams, pg_streams, ig_streams, sec_audio_streams, sec_video_streams,
        dv_streams, start_time, in_time, out_time, clip_id,
    });
    layout!(all, "BLURAY_TITLE_CHAPTER" = types::Chapter {
        idx, start, duration, offset, clip_ref, chapter_name,
    });
    layout!(all, "BLURAY_TITLE_MARK" = types::Mark {
        idx, kind as "type", start, duration, offset, clip_ref,
    });
    layout!(all, "BLURAY_TITLE_INFO" = types::TitleInfo {
        idx, playlist, duration, clip_count, angle_count, chapter_count, mark_count, clips,
        chapters, marks, mvc_base_view_r_flag, sdr_conversion_notification_flag,
    });
    layout!(all, "BLURAY_SOUND_EFFECT" = types::SoundEffect { num_channels, num_frames, samples });
    layout!(all, "BD_EVENT" = types::Event { event, param });
    layout!(all, "BD_PG_PALETTE_ENTRY" = types::PaletteEntry {
        y as "Y", cr as "Cr", cb as "Cb", t as "T",
    });
    layout!(all, "BD_PG_RLE_ELEM" = types::Run { len, color });
    layout!(all, "BD_OVERLAY" = types::Overlay {
        pts, plane, cmd, palette_update_flag, x, y, w, h, palette, img,
    });
    layout!(all, "BD_ARGB_OVERLAY" = types::ArgbOverlay {
        pts, plane, cmd, x, y, w, h, stride, argb,
    });
    layout!(all, "BD_ARGB_BUFFER" = types::ArgbBuffer { lock, unlock, buf, width, height, dirty });
    layout!(all, "BD_FILE_H" = types::File { internal, close, seek, tell, eof, read, write });
    layout!(all, "BD_DIRENT" = types::DirEntry { d_name });
    layout!(all, "BD_DIR_H" = types::Dir { internal, close, read });
    layout!(all, "META_THUMBNAIL" = types::MetaThumbnail { path, xres, yres });
    layout!(all, "META_TITLE" = types::MetaTitle { title_number, title_name });
    layout!(all, "META_DL" = types::MetaLibrary {
        language_code, filename, di_name, di_alternative, di_num_sets, di_set_number, toc_count,
        toc_entries, thumb_count, thumbnails,
    });
    layout!(all, "CLPI_STC_SEQ" = clpi::StcSeq {
        pcr_pid, spn_stc_start, presentation_start_time, presentation_end_time,
    });
    layout!(all, "CLPI_ATC_SEQ" = clpi::AtcSeq { spn_atc_start, num_stc_seq, offset_stc_id, stc_seq });
    layout!(all, "CLPI_ATC_DELTA" = clpi::AtcDelta { delta, file_id, file_code });
    layout!(all, "CLPI_CLIP_INFO" = clpi::ClipInfo {
        clip_stream_type, application_type, is_atc_delta, ts_recording_rate, num_source_packets,
        ts_type_info, atc_delta_count, atc_delta, font_info,
    });
    layout!(all, "CLPI_PROG_STREAM" = clpi::ProgStream {
        pid, coding_type, format, rate, aspect, oc_flag, char_code, lang, cr_flag,
        dynamic_range_type, color_space, hdr_plus_flag, isrc,
    });
    layout!(all, "CLPI_PROG" = clpi::Prog {
        spn_program_sequence_start, program_map_pid, num_streams, num_groups, streams,
    });
    layout!(all, "CLPI_EP_COARSE" = clpi::EpCoarse { ref_ep_fine_id, pts_ep, spn_ep });
    layout!(all, "CLPI_EP_FINE" = clpi::EpFine {
        is_angle_change_point, i_end_position_offset, pts_ep, spn_ep,
    });
    layout!(all, "CLPI_EP_MAP_ENTRY" = clpi::EpMapEntry {
        pid, ep_stream_type, num_ep_coarse, num_ep_fine, ep_map_stream_start_addr, coarse, fine,
    });
    layout!(all, "CLPI_CL" = clpi::Clip {
        type_indicator, type_indicator2, sequence_info_start_addr, program_info_start_addr,
        cpi_start_addr, clip_mark_start_addr, ext_data_start_addr, clip, sequence, program, cpi,
        extent_start, program_ss, cpi_ss,
    });
    all.extend(MACROS.map(|(what, value)| (what.to_owned(), value)));
    all
}

const MACROS: [(&str, usize); 5] = [
    ("BLURAY_VERSION_CODE(1, 5, 1)", 10501),
    ("BLURAY_VERSION_CODE(0 + 1, 1 + 1, 2 + 1)", 10203),
    ("BLURAY_DCAP_DISPLAY_SIZE(100 + 1)", 101 << 8),
    ("BLURAY_DCAP_DISPLAY_SIZE(4095)", 0xfff00),
    ("BLURAY_DCAP_DISPLAY_SIZE(4096)", 0xfff00),
];

fn ours() -> Vec<(String, usize)> {
    let mut all = Vec::new();
    layout!(all, "BODYJAR_AREA" = extensions::Area { x, y, w, h });
    layout!(all, "BODYJAR_RECT" = extensions::Place { x, y, w, h });
    layout!(all, "BODYJAR_BUTTON" = extensions::Button { id, x, y, w, h, selected });
    all
}

const HEADERS: [&str; 9] = [
    "bluray.h",
    "bluray-version.h",
    "clpi_data.h",
    "filesystem.h",
    "keys.h",
    "log_control.h",
    "meta_data.h",
    "overlay.h",
    "player_settings.h",
];

fn assert_layouts(include: &Path, extra_header: &str, layouts: &[(String, usize)]) {
    let headers = HEADERS.map(|h| format!("#include <libbluray/{h}>\n")).concat();
    let asserts: String =
        layouts.iter().map(|(what, n)| format!("_Static_assert({what} == {n}, \"{what}\");\n")).collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let name = format!("bodyjar-layout-{}-{}.c", std::process::id(), layouts.len());
    let source = std::env::temp_dir().join(name);
    std::fs::write(&source, format!("#include <stddef.h>\n{headers}{extra_header}{asserts}")).unwrap();
    let output = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Werror", "-fsyntax-only", "-I"])
        .arg(include)
        .arg(&source)
        .current_dir(dir)
        .output();
    std::fs::remove_file(&source).unwrap();
    let output = output.expect("needs a C compiler");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn structures_match_our_headers() {
    let include = Path::new(env!("CARGO_MANIFEST_DIR")).join("include");
    let all: Vec<_> = libbluray().into_iter().chain(ours()).collect();
    assert_layouts(&include, "#include <bodyjar.h>\n", &all);
}

#[test]
fn structures_match_an_installed_libbluray() {
    let include = Path::new("/usr/include");
    if include.join("libbluray/clpi_data.h").exists() {
        assert_layouts(include, "", &libbluray());
    }
}
