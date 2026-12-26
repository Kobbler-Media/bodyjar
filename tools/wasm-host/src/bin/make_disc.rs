//! Writes a synthetic disc for `run_form_c_proof`: playlist 800, with one item and no marks.
//!
//! Usage: `make-disc <out.iso>`

#[path = "../../../../crates/bdj-platform/tests/conformance/disc_factory.rs"]
mod disc_factory;

#[path = "../../../../crates/bdj-platform/tests/playback/fixture_disc.rs"]
mod fixture_disc;

use disc_factory::movie_object_bytes;

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: make-disc <out.iso>");

    let index = fixture_disc::index_bytes("00001", "00001", &["00002"]);
    let bdjo = fixture_disc::bdjo_bytes("00001", &["00800"], "playback/MetadataXlet", 42);
    let mpls = fixture_disc::mpls_bytes(&[("00800", 0, 60_000)], 0);
    let image = disc_factory::build_image(&[
        ("BDMV/index.bdmv", index),
        ("BDMV/MovieObject.bdmv", movie_object_bytes()),
        ("BDMV/BDJO/00001.bdjo", bdjo),
        ("BDMV/PLAYLIST/00800.mpls", mpls),
    ]);

    // Fail here rather than in the browser.
    let opened = conformance_open(&image);
    match opened {
        Ok(()) => println!("made {out} ({} bytes; UDF walk ok)", image.len()),
        Err(e) => {
            eprintln!("the minted image does not walk: {e}");
            std::process::exit(1);
        }
    }
    std::fs::write(&out, &image).expect("write the image");
}

fn conformance_open(image: &[u8]) -> bdj_disc::Result<()> {
    let udf = bdj_disc::UdfImage::open(std::sync::Arc::new(
        bdj_disc::MemorySource::new(image.to_vec()),
    ))?;
    let bdmv = bdj_disc::Bdmv::new(&udf);
    let _structure = bdj_platform::playback::disc::DiscStructure::from_bdmv(&bdmv)?;
    let _index = bdmv.index()?;
    Ok(())
}