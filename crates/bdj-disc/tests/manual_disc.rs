//! Reads the control files of a real disc. The expected numbers belong to one disc.
//!
//! `cargo test -p bdj-disc --test manual_disc -- --ignored --nocapture`

#[path = "../../../tests/disc_image.rs"]
mod disc_image;

use std::sync::Arc;

use bdj_disc::{Bdmv, LocalDiscSource, UdfImage};

const EXPECTED_TITLES: usize = 81;
/// `.bdjo` files in `BDMV/BDJO/`.
const EXPECTED_BDJO_FILES: usize = 38;
/// Distinct BDJO names in the index; one file is never referenced.
const EXPECTED_REFERENCED_BDJOS: usize = 37;
/// Distinct initial classes in the referenced BDJOs.
const EXPECTED_XLETS: usize = 8;

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn title_list() {
    let path = disc_image::disc_image();
    let source = Arc::new(LocalDiscSource::open(&path).expect("open ISO"));
    let udf = UdfImage::open(source).expect("open UDF image");

    println!("== / ==");
    for e in udf.list("/").expect("list /") {
        println!(
            "  {:<16} {:>12} {}",
            e.name,
            e.size,
            if e.is_dir { "<dir>" } else { "" }
        );
    }
    println!("== /BDMV ==");
    for e in udf.list("/BDMV").expect("list /BDMV") {
        println!(
            "  {:<24} {:>12} {}",
            e.name,
            e.size,
            if e.is_dir { "<dir>" } else { "" }
        );
    }

    let bdmv = Bdmv::new(&udf);
    let index = bdmv.index().expect("parse index.bdmv");
    println!(
        "index.bdmv: version {:08x}, index_start {}, {} titles",
        index.version,
        index.index_start,
        index.titles.len()
    );

    assert_eq!(index.version, 0x3032_3030);
    assert_eq!(
        index.titles.len(),
        EXPECTED_TITLES,
        "title count changed on the test disc"
    );

    let set = bdmv.titles().expect("title set");
    println!("first play: {:?}", set.first_play);
    println!("top menu:   {:?}", set.top_menu);
    for t in set.titles.iter().take(10) {
        println!("  title {}: {:?} {:?}", t.number, t.access, t.kind);
    }
    if set.titles.len() > 10 {
        println!("  ... {} more", set.titles.len() - 10);
    }
    assert!(
        set.titles.iter().any(|t| matches!(t.kind, bdj_disc::TitleKind::Bdj { .. })),
        "no BD-J titles on the test disc"
    );

    let mobj = bdmv.movie_object().expect("parse MovieObject.bdmv");
    println!("MovieObject.bdmv: {} objects", mobj.objects.len());
    assert!(!mobj.objects.is_empty());

    let bdjo_dir = udf.list("/BDMV/BDJO").expect("list /BDMV/BDJO");
    println!("BDMV/BDJO/: {} files", bdjo_dir.len());
    assert_eq!(
        bdjo_dir.len(),
        EXPECTED_BDJO_FILES,
        "BDJO file count changed on the test disc"
    );

    let bdjos = bdmv.referenced_bdjos().expect("referenced BDJOs");
    println!("referenced BDJOs: {}", bdjos.len());
    assert_eq!(
        bdjos.len(),
        EXPECTED_REFERENCED_BDJOS,
        "referenced-BDJO count changed on the test disc"
    );

    let mut classes: Vec<&str> = Vec::new();
    let mut autostarts = 0;
    for bdjo in &bdjos {
        println!(
            "BDJO: {} app(s), profile {:?}, playlists {:?}",
            bdjo.apps.len(),
            bdjo.highest_profile(),
            bdjo.accessible_playlists.playlists
        );
        for app in &bdjo.apps {
            println!(
                "  app ctrl {} id {}: org {:08x} class {} base {}",
                app.control_code, app.app_id, app.org_id, app.initial_class, app.base_dir
            );
            classes.push(app.initial_class.as_str());
        }
        if bdjo.autostart_app().is_some() {
            autostarts += 1;
        }
    }

    classes.sort_unstable();
    classes.dedup();
    assert_eq!(classes.len(), EXPECTED_XLETS, "found: {classes:?}");
    assert!(
        autostarts > 0,
        "no referenced BDJO has an autostart app"
    );
    println!(
        "assertions passed: {} titles, {EXPECTED_BDJO_FILES} BDJO files \
         ({EXPECTED_REFERENCED_BDJOS} referenced), xlets {classes:?}, \
         {autostarts} autostart BDJO(s)",
        EXPECTED_TITLES
    );
}
