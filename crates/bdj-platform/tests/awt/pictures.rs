//! Images made by producers.

use crate::driver::{call, expect_pixels, start, BLUE, GREEN, RED};
use crate::support::harness;

const XLET: &str = "awt/PictureXlet";

#[test]
fn components_repaint_when_an_animated_image_changes() {
    let mut h = start(harness(), XLET, "");
    let still = [(25, 5, BLUE), (35, 5, 0), (45, 5, RED), (75, 35, RED)];
    expect_pixels(&mut h, &[(5, 5, RED), (5, 15, RED)]);
    expect_pixels(&mut h, &still);

    call(&mut h, XLET, "change");
    expect_pixels(&mut h, &[(5, 5, GREEN), (5, 15, RED)]);
    expect_pixels(&mut h, &still);
}
