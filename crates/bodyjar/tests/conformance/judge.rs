//! Compares what was seen with the manifest and the recorded pictures.

use std::path::{Path, PathBuf};

use crate::common::screen::{Picture, HEIGHT, WIDTH};
use crate::manifest::{folder, Entry};
use crate::session::Seen;

/// How far colours may be off, from conversion between colour spaces.
const NEAR: u8 = 3;

pub fn problems(entry: &Entry, seen: &Seen) -> Vec<String> {
    let mut problems = Vec::new();
    if !seen.completed {
        problems.push(format!("the script stopped: {}", seen.trace.last().unwrap()));
    }
    let missing = |what, wanted: &[String], got: &[String]| {
        let lines = out_of_order(wanted, got);
        lines.into_iter().map(move |l| format!("{what} missing or out of order: {l}")).collect::<Vec<_>>()
    };
    problems.extend(missing("event", &entry.expect_events, &seen.trace));
    problems.extend(missing("xlet line", &entry.expect_xlet, &seen.xlet));
    problems.extend(missing("xlet line", &entry.authored_xlet, &seen.xlet));

    let authored = |name: &str| entry.authored_pixels.iter().any(|p| p.0 == name);
    let recorded = entry.expect_pixels.iter().filter(|p| !authored(&p.0));
    for (name, x, y, colour) in recorded.chain(&entry.authored_pixels) {
        let wanted = u32::from_str_radix(colour, 16).unwrap().to_be_bytes();
        let at = 4 * (y * WIDTH + x) as usize;
        let found = seen.frames.get(name).and_then(|p| p[at..at + 4].first_chunk().copied());
        if !found.is_some_and(|found| near(found, wanted)) {
            problems.push(format!("picture {name} at {x},{y}: {found:02x?} instead of {wanted:02x?}"));
        }
    }
    for (name, picture) in &seen.frames {
        let own = entry.own_frames.contains(name);
        // libbluray's picture is not the right one where the manifest has its own.
        if !own && (entry.unstable_frames.contains(name) || authored(name)) {
            continue;
        }
        let (kept, tolerance) = if own { ("own", 0.0) } else { ("expected", entry.frame_tolerance) };
        let share = recorded_picture(kept, &entry.id, name).map_or(1.0, |r| difference(picture, &r));
        if share > tolerance {
            let shown = save(&entry.id, name, picture);
            problems.push(format!("picture {name}: {:.3}% of it differs, see {}", share * 100.0, shown.display()));
        }
    }
    problems
}

fn out_of_order(wanted: &[String], got: &[String]) -> Vec<String> {
    let mut rest = got.iter();
    wanted.iter().filter(|line| !rest.any(|l| l == *line)).cloned().collect()
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= NEAR)
}

fn difference(a: &Picture, b: &Picture) -> f64 {
    let pixels = a.as_chunks().0.iter().zip(b.as_chunks().0);
    pixels.filter(|(a, b)| !near(**a, **b)).count() as f64 / f64::from(WIDTH * HEIGHT)
}

fn recorded_picture(kept: &str, id: &str, name: &str) -> Option<Picture> {
    let path = folder().join(format!("{kept}/{id}/{name}.png"));
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut picture = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut picture).unwrap();
    Some(picture)
}

fn save(id: &str, name: &str, picture: &Picture) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("conformance").join(id);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{name}.png"));
    let file = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(picture).unwrap();
    path
}
