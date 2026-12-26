//! How the titles of a disc index resolve to playlists through their BDJO files.

use std::collections::BTreeMap;

use bdj_disc::bdmv::BdjoFile;
use bdj_disc::mpls::MplsPlaylist;
use bdj_platform::playback::disc::DiscStructure;

#[path = "fixture_disc.rs"]
mod fixture_disc;

/// (number, play items, mark count).
type PlsSpec<'a> = &'a [(u32, &'a [(&'a str, u32, u32)], usize)];

fn parse_pls(entries: PlsSpec<'_>) -> BTreeMap<u32, MplsPlaylist> {
    entries
        .iter()
        .map(|(n, items, marks)| {
            (
                *n,
                MplsPlaylist::parse(&fixture_disc::mpls_bytes(items, *marks))
                    .expect("fixture MPLS parses"),
            )
        })
        .collect()
}

fn parse_bdjo(name: &str, playlists: &[&str], all: bool) -> BdjoFile {
    BdjoFile::parse(&fixture_disc::bdjo_bytes_ex(
        name,
        playlists,
        fixture_disc::XLET,
        7,
        all,
        true,
    ))
    .expect("fixture BDJO parses")
}

#[test]
fn title_ordering_and_resolution() {
    // Top menu is title 0, then the index's titles, and first play comes last.
    let index = fixture_disc::disc_index();
    let mut bdjos = BTreeMap::new();
    for (name, pl) in [
        ("00001", vec!["00800"]),
        ("00002", vec!["00250"]),
        ("00003", vec!["00251"]),
        ("00004", vec!["00252"]),
        ("00005", vec!["00253"]),
        ("00006", vec!["00254"]),
    ] {
        bdjos.insert(name.to_string(), parse_bdjo(name, &pl, false));
    }
    let playlists = parse_pls(&[
        (800, &[("00800", 0, 45_000), ("00801", 45_000, 495_000)], 2),
        (250, &[("00250", 0, 1)], 1),
        (251, &[("00251", 0, 1)], 1),
        (252, &[("00252", 0, 1)], 1),
        (253, &[("00253", 0, 1)], 1),
        (254, &[("00254", 0, 1)], 1),
    ]);
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    let titles = disc.title_infos();
    let want: Vec<(i32, Vec<i32>)> = vec![
        (0, vec![800]),
        (1, vec![250]),
        (2, vec![251]),
        (3, vec![252]),
        (4, vec![253]),
        (5, vec![254]),
        (6, vec![800]),
    ];
    let got: Vec<(i32, Vec<i32>)> = titles
        .iter()
        .map(|t| (t.title_number, t.playlists.clone()))
        .collect();
    assert_eq!(
        got, want,
        "the test disc's shape: 0 → 00800, extras 250-254, first play last"
    );
}

#[test]
fn access_to_all_spans_every_playlist_sorted() {
    let index = fixture_disc::disc_index();
    let mut bdjos = BTreeMap::new();
    bdjos.insert("00001".to_string(), parse_bdjo("00001", &[], true));
    bdjos.insert("00002".to_string(), parse_bdjo("00002", &["00250"], false));
    let playlists = parse_pls(&[
        (800, &[("00800", 0, 1)], 0),
        (250, &[("00250", 0, 1)], 0),
        (251, &[("00251", 0, 1)], 0),
    ]);
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    let titles = disc.title_infos();
    assert_eq!(titles[0].playlists, vec![250, 251, 800], "sorted, all of them");
    assert_eq!(titles[6].playlists, vec![250, 251, 800], "first play too");
}

#[test]
fn autostart_without_list_spans_nothing() {
    let index = fixture_disc::disc_index();
    let mut bdjos = BTreeMap::new();
    bdjos.insert("00001".to_string(), parse_bdjo("00001", &[], false));
    let playlists = parse_pls(&[(800, &[("00800", 0, 1)], 0)]);
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    let titles = disc.title_infos();
    assert!(titles[0].playlists.is_empty());
    assert!(titles[6].playlists.is_empty());
}

#[test]
fn hdmv_title_spans_nothing() {
    // An HDMV title is listed, but without playlists.
    let bytes = fixture_disc::mixed_index_bytes();
    let index = bdj_disc::bdmv::IndexFile::parse(&bytes).unwrap();
    let mut bdjos = BTreeMap::new();
    bdjos.insert("00001".to_string(), parse_bdjo("00001", &["00800"], false));
    bdjos.insert("00002".to_string(), parse_bdjo("00002", &["00250"], false));
    let playlists = parse_pls(&[
        (800, &[("00800", 0, 1)], 0),
        (250, &[("00250", 0, 1)], 0),
    ]);
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    let titles = disc.title_infos();
    assert_eq!(titles.len(), 4, "menu + two titles + first play");
    assert_eq!(titles[1].playlists, Vec::<i32>::new(), "HDMV: clean failure");
    assert_eq!(titles[2].playlists, vec![250], "the BD-J title resolves");
}

#[test]
fn missing_bdjo_spans_nothing() {
    // The title is still listed when its BDJO cannot be read.
    let index = fixture_disc::disc_index();
    let bdjos: BTreeMap<String, BdjoFile> = BTreeMap::new();
    let playlists = parse_pls(&[(800, &[("00800", 0, 1)], 0)]);
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    for t in disc.title_infos() {
        assert!(t.playlists.is_empty(), "no BDJO → no playlists");
    }
}

#[test]
fn playlist_geometry_and_zero_contract() {
    let playlists = parse_pls(&[
        (800, &[("00800", 0, 45_000), ("00801", 45_000, 495_000)], 2),
        (250, &[("00250", 0, 1)], 0),
    ]);
    let index = fixture_disc::disc_index();
    let mut bdjos = BTreeMap::new();
    bdjos.insert("00001".to_string(), parse_bdjo("00001", &["00800"], false));
    bdjos.insert("00002".to_string(), parse_bdjo("00002", &["00250"], false));
    let disc = DiscStructure::from_parts(&index, &bdjos, &playlists).unwrap();
    let i800 = disc.playlist_info(800);
    assert_eq!((i800.playlist, i800.clip_count, i800.mark_count), (800, 2, 2));
    let i250 = disc.playlist_info(250);
    assert_eq!((i250.playlist, i250.clip_count, i250.mark_count), (250, 1, 0));
    let unknown = disc.playlist_info(999);
    assert_eq!(
        (unknown.playlist, unknown.clip_count, unknown.mark_count),
        (0, 0, 0)
    );
    let bdjo = disc.bdjo("00001").unwrap();
    assert_eq!(bdjo.name, "00001.bdjo");
    assert_eq!(bdjo.apps[0].aid, 7);
    assert_eq!(bdjo.apps[0].xlet_class, fixture_disc::XLET);
    assert!(disc.bdjo("nope").is_none());
}
