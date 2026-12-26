use crate::driver::{expect, launch};
use crate::support::harness;

#[test]
fn text_is_aligned_wrapped_and_spaced_as_asked() {
    let mut h = harness();
    launch(&mut h, "awt/TextXlet", "", 2);
    for line in [
        "aligned 00 11 22",
        "wrapped true ",
        "unwrapped 1 wtrue",
        "newlines 3 ",
        "tall htrue",
        "line space 30",
        "insets 20 7",
        "both insets 22 8",
        "letter space 10",
    ] {
        expect(&mut h, line);
    }
}
