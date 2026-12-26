//! The `Navigator` trait must stay free of decoder and pixel types, so that any player can
//! implement it. These tests read its source text.

const TRAIT_SOURCE: &str = include_str!("../../src/navigator.rs");

const FORBIDDEN: &[&str] = &[
    "Decoder",
    "decoder",
    "Codec",
    "codec",
    "pixel",
    "Pixel",
    "sample",
    "Sample",
    "YUV",
    "yuv",
    "PCM",
    "pcm",
    "audio frame",
    "AVFrame",
    "decode(",
];

const FROZEN_METHODS: &[&str] = &[
    "fn select_playlist(",
    "fn select_title(",
    "fn seek(",
    "fn tell_time(",
    "fn select_angle(",
    "fn select_rate(",
    "fn sound_effect(",
    "fn get_uo_mask(",
    "fn set_uo_mask(",
    "fn set_key_interest(",
    "fn read_reg(",
    "fn write_reg(",
    "fn title_infos(",
    "fn playlist_info(",
    "fn bdjo(",
    "fn set_virtual_package(",
    "fn cache_bd_rom_file(",
    "fn list_bd_files(",
];

#[test]
fn trait_carries_no_decode_types() {
    for word in FORBIDDEN {
        assert!(
            !TRAIT_SOURCE.contains(word),
            "the seam must carry no decode types — navigator.rs names {word:?}"
        );
    }
}

#[test]
fn frozen_signatures_stay() {
    for sig in FROZEN_METHODS {
        assert!(
            TRAIT_SOURCE.contains(sig),
            "the frozen signature set lost {sig:?}"
        );
    }
}

#[test]
fn take_emissions_has_a_default() {
    // The default lets navigators without events leave it out.
    assert!(
        TRAIT_SOURCE.contains("fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {"),
        "take_emissions must be on the trait"
    );
    assert!(
        TRAIT_SOURCE.contains("fn take_emissions(&mut self) -> Vec<(BdjEvent, i32)> {\n        Vec::new()\n    }"),
        "take_emissions must be defaulted"
    );
}