mod common;

use std::sync::Arc;

use bdj_player::{
    AudioCodec, AudioLayout, DefaultStreams, Disc, PlayerRegisters, PlaylistReader, Psr,
    ReaderOptions, RegisterFile, StreamInfo, StreamSelection, Ticks, TitleFilter, VideoCodec,
};
use common::*;

const CLIPS: [&str; 5] = ["00001", "00002", "00003", "00004", "00005"];

fn film(order: [usize; 5]) -> Playlist {
    Playlist::new(order.map(|i| Item::new(CLIPS[i], 0, 1200)).to_vec()).chapters(&[
        (0, 0),
        (1, 0),
        (2, 0),
    ])
}

fn numbers(disc: &Disc, filter: TitleFilter) -> Vec<u32> {
    disc.titles(filter)
        .unwrap()
        .titles
        .iter()
        .map(|t| t.playlist)
        .collect()
}

fn typical_disc() -> DiscBuilder {
    DiscBuilder::default()
        .playlist(1, Playlist::new(vec![Item::new("00009", 0, 30)]))
        .playlist(2, Playlist::new(vec![Item::new("00009", 0, 3000); 40]))
        .playlist(800, film([0, 1, 2, 3, 4]))
        .playlist(801, film([0, 1, 2, 3, 4]))
}

#[test]
fn filters_leave_out_duplicates_loops_and_shorts() {
    let disc = typical_disc()
        .file("/BDMV/PLAYLIST/00900.mpls", b"MPLS0200".to_vec())
        .build();
    let all = TitleFilter::default();
    assert_eq!(numbers(&disc, all), [1, 2, 800, 801]);
    assert_eq!(
        numbers(
            &disc,
            TitleFilter {
                duplicates: true,
                ..all
            }
        ),
        [1, 2, 800]
    );
    assert_eq!(
        numbers(&disc, TitleFilter { loops: true, ..all }),
        [1, 800, 801]
    );
    assert_eq!(
        numbers(
            &disc,
            TitleFilter {
                min_duration: Ticks::from(60 * SECOND),
                ..all
            }
        ),
        [2, 800, 801]
    );

    let titles = disc.titles(all).unwrap();
    assert_eq!((titles.main, titles.main_is_ambiguous), (Some(800), false));
    assert_eq!(
        titles.unreadable.iter().map(|u| u.0).collect::<Vec<_>>(),
        [900]
    );
    assert_eq!((titles.titles[2].chapters, titles.titles[2].items), (3, 5));
}

#[test]
fn shuffled_copies_make_the_main_title_ambiguous() {
    let orders = [[0, 2, 1, 3, 4], [0, 3, 2, 1, 4], [4, 1, 2, 3, 0]];
    let disc = orders
        .into_iter()
        .zip(802..)
        .fold(typical_disc(), |disc, (order, n)| {
            disc.playlist(n, film(order))
        });
    assert!(
        disc.build()
            .titles(TitleFilter::default())
            .unwrap()
            .main_is_ambiguous
    );
}

#[test]
fn a_disc_without_playlists_has_no_main_title() {
    let disc = DiscBuilder::default()
        .file("/BDMV/PLAYLIST/readme.txt", vec![])
        .build();
    assert_eq!(disc.titles(TitleFilter::default()).unwrap().main, None);
}

#[test]
fn a_3d_playlist_names_its_dependent_view() {
    let playlist = Playlist {
        sub_paths: vec![SubPath {
            kind: 8,
            items: vec![("00002", 0, 7)],
        }],
        ..Playlist::new(vec![Item::new("00001", 0, 7)])
    };
    let disc = DiscBuilder::default()
        .clip(Clip::new("00001", 0, 8))
        .playlist(1, playlist);
    let with_file = disc.file("/BDMV/STREAM/SSIF/00001.SSIF", vec![]).build();
    let stereo = with_file.title_info(1, 0).unwrap().stereo.unwrap();
    assert_eq!(
        (stereo.dependent_clips, stereo.interleaved),
        (vec!["00002".to_string()], true)
    );
}

#[test]
fn streams_are_described_in_words() {
    let mut item = Item::new("00001", 0, 7);
    item.subtitles = vec!["fra"];
    let disc = DiscBuilder::default()
        .clip(Clip::new("00001", 0, 8))
        .playlist(1, Playlist::new(vec![item]))
        .build();
    let streams = disc.title_info(1, 0).unwrap().clips[0].streams.clone();
    let video = StreamInfo::from(&streams.video[0].attributes);
    let expected = (VideoCodec::H264, 1920, 1080, (24_000, 1001));
    assert!(
        matches!(video, StreamInfo::Video { codec, width, height, frame_rate, .. }
        if (codec, width, height, frame_rate) == expected)
    );
    assert_eq!(streams.video[0].attributes.aspect, 3);
    assert_eq!(
        StreamInfo::from(&streams.audio[0].attributes),
        StreamInfo::Audio {
            codec: AudioCodec::Ac3,
            layout: AudioLayout::Multichannel,
            sample_rate: 48_000,
            lang: "eng".into()
        }
    );
    assert_eq!(
        StreamInfo::from(&streams.pg[0].attributes),
        StreamInfo::Subtitles { lang: "fra".into() }
    );
}

fn code(lang: &str) -> u32 {
    lang.bytes().fold(0, |c, b| c << 8 | u32::from(b))
}

fn with_languages(audio: &str, subtitles: &str) -> Arc<RegisterFile> {
    let registers = Arc::new(RegisterFile::default());
    registers.write(Psr::AUDIO_LANGUAGE, code(audio));
    registers.write(Psr::SUBTITLE_LANGUAGE, code(subtitles));
    registers
}

fn open_multilingual(
    registers: Arc<RegisterFile>,
    default_streams: DefaultStreams,
) -> PlaylistReader {
    let mut item = Item::new("00001", 0, 7);
    item.audio = vec!["eng", "fra"];
    item.subtitles = vec!["eng", "fra", "deu"];
    let disc = DiscBuilder::default()
        .clip(Clip::new("00001", 0, 8))
        .playlist(1, Playlist::new(vec![item]))
        .build();
    PlaylistReader::open(
        &disc,
        1,
        ReaderOptions {
            registers,
            default_streams,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn default_streams_follow_the_language_settings() {
    for (audio, subtitles, expected) in [
        ("fra", "deu", (Some(1), Some(2))),
        ("fra", "fra", (Some(1), None)),
        ("jpn", "fra", (Some(0), Some(1))),
        ("eng", "jpn", (Some(0), None)),
    ] {
        let reader =
            open_multilingual(with_languages(audio, subtitles), DefaultStreams::ByLanguage);
        let selection = reader.selection();
        assert_eq!(
            (selection.audio, selection.subtitle),
            expected,
            "{audio} with {subtitles} subtitles"
        );
    }
}

#[test]
fn a_menus_choice_is_kept_while_it_exists() {
    for (audio, subtitle, expected) in [
        (2, 0x8000_0003, (Some(1), Some(2))),
        (3, 0x8000_0004, (Some(0), None)),
    ] {
        let registers = with_languages("eng", "eng");
        registers.write(Psr::AUDIO_STREAM, audio);
        registers.write(Psr::SUBTITLE_STREAM, subtitle);
        let selection = open_multilingual(registers, DefaultStreams::Keep).selection();
        assert_eq!((selection.audio, selection.subtitle), expected);
    }
}

#[test]
fn selections_from_either_side_reach_the_host() {
    let registers = with_languages("eng", "eng");
    let mut reader = open_multilingual(registers.clone(), DefaultStreams::ByLanguage);
    reader.select_audio(1).unwrap();
    reader.select_subtitle(Some(0)).unwrap();
    assert_eq!(
        (
            registers.read(Psr::AUDIO_STREAM),
            registers.read(Psr::SUBTITLE_STREAM)
        ),
        (2, 0x8FFF_0001)
    );
    assert_eq!(reader.selected_audio().unwrap().pid, AUDIO + 1);
    assert_eq!(reader.selected_subtitle().unwrap().pid, SUBTITLE);
    assert!(reader.select_audio(2).is_err() && reader.select_subtitle(Some(3)).is_err());
    reader.select_subtitle(None).unwrap();
    assert_eq!(reader.selected_subtitle(), None);

    while !matches!(
        reader.read(&mut [0; 192]).unwrap(),
        bdj_player::ReadOutcome::Data(_)
    ) {}
    registers.write(Psr::AUDIO_STREAM, 1);
    let expected = StreamSelection {
        audio: Some(0),
        ..reader.selection()
    };
    let event = reader.read(&mut [0; 192]).unwrap();
    assert_eq!(
        event,
        bdj_player::ReadOutcome::Event(bdj_player::PlaybackEvent::StreamsSelected(expected))
    );
}

#[test]
fn a_disc_without_playlists_has_no_titles() {
    let disc = DiscBuilder::default()
        .file("/BDMV/index.bdmv", b"INDX0200".to_vec())
        .build();
    assert_eq!(disc.playlists().unwrap(), Vec::<u32>::new());
    assert_eq!(numbers(&disc, TitleFilter::default()), Vec::<u32>::new());
}
