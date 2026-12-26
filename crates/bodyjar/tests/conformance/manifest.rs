//! `manifest.toml` of the test discs.

use std::path::PathBuf;

use serde::Deserialize;

type Pixel = (String, u32, u32, String);

#[derive(Deserialize)]
struct Manifest {
    disc: Vec<Entry>,
}

#[derive(Deserialize)]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub input: Vec<String>,
    #[serde(default)]
    pub expect_events: Vec<String>,
    #[serde(default)]
    pub expect_xlet: Vec<String>,
    #[serde(default)]
    pub authored_xlet: Vec<String>,
    #[serde(default)]
    pub expect_pixels: Vec<Pixel>,
    #[serde(default)]
    pub authored_pixels: Vec<Pixel>,
    #[serde(default)]
    pub unstable_frames: Vec<String>,
    #[serde(default)]
    pub frame_tolerance: f64,
    #[serde(default)]
    pub own_frames: Vec<String>,
}

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/test-discs")
}

pub fn read() -> Vec<Entry> {
    let text = std::fs::read_to_string(folder().join("manifest.toml")).unwrap();
    toml::from_str::<Manifest>(&text).unwrap().disc
}
