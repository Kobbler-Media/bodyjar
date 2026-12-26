use std::sync::Arc;

use bdj_platform::bluray::vfs::PlatformVfs;
use bdj_platform::harness::Harness;
use bdj_vm::MemoryVfs;

use crate::driver::{self, call, expect, expect_pixels, launch, BLUE, GREEN, RED};
use crate::support::harness;

const XLET: &str = "awt/ScreenXlet";

fn expect_behind(h: &mut Harness, want: &[(usize, usize, u32)]) {
    let look = |h: &Harness| -> Vec<_> {
        let f = h.background.snapshot();
        want.iter()
            .map(|&(x, y, _)| {
                (x, y, f.as_ref().map_or(0, |f| f.as_slice()[y * f.width() as usize + x] as u32))
            })
            .collect()
    };
    let ok = h.wait_for(|h| look(h) == want, driver::WAIT);
    assert!(ok, "want {want:x?}\n got {:x?}\n{}", look(h), h.captured());
}

#[test]
fn backgrounds_lie_on_their_own_plane() {
    let mut h = harness();
    let disc = MemoryVfs::new();
    let pixels = [[255, 0, 0, 255], [0, 0, 255, 255]].concat();
    disc.insert("/bd/pic.png", bdj_graphics::png::encode_rgba(2, 1, &pixels));
    disc.insert("/bd/bad.png", b"\0\0\x01\xB3 MPEG".to_vec());
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    let app = launch(&mut h, XLET, "background", 2);
    for line in [
        "color org.havi.ui.HPermissionDeniedException",
        "unreserved org.havi.ui.HPermissionDeniedException",
        "color true",
        "load failure 2",
        "load failure 4",
        "null java.lang.NullPointerException",
        "missing java.io.IOException",
        "broken org.havi.ui.HConfigurationException",
        "idle org.havi.ui.HConfigurationException",
    ] {
        expect(&mut h, line);
    }
    let loads = |h: &Harness| h.captured().lines().filter(|l| *l == "loaded 1 2x1").count();
    assert!(h.wait_for(|h| loads(h) == 3, driver::WAIT), "{}", h.captured());
    expect_behind(&mut h, &[(0, 0, GREEN), (1919, 1079, GREEN)]);
    call(&mut h, XLET, "part");
    expect(&mut h, "part shown");
    expect_behind(&mut h, &[(959, 539, GREEN), (960, 540, RED), (1439, 809, BLUE), (1440, 810, GREEN)]);
    call(&mut h, XLET, "whole");
    expect_behind(&mut h, &[(0, 0, RED), (1919, 1079, BLUE)]);
    call(&mut h, XLET, "blue");
    expect(&mut h, "color true");
    expect_behind(&mut h, &[(0, 0, BLUE), (1919, 1079, BLUE)]);
    assert_eq!(driver::pixel(&h, 0, 0), 0, "the graphics plane stays clear");
    h.release_app(app);
    assert!(h.wait_for(|h| h.background.snapshot().is_none(), driver::WAIT));
}

#[test]
fn templates_pick_configurations() {
    let mut h = driver::start(harness(), XLET, "templates");
    for line in [
        "null 1920x1080",
        "sd 720x480",
        "odd none",
        "order 720x480",
        "wide 1920x1080",
        "narrow 720x576",
        "own 1920x1080 1280x720 960x540 720x576 720x480 ",
        "still true",
        "offset java.awt.Dimension[width=0,height=0]",
        "convert java.awt.Point[x=640,y=360]",
        "punch org.dvb.ui.DVBColor[r=1,g=2,b=3]0",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn the_graphics_plane_takes_the_size_of_its_configuration() {
    let mut h = driver::start(harness(), XLET, "graphics");
    expect(&mut h, "hd true");
    assert!(!h.captured().contains("any"), "{}", h.captured());
    expect_pixels(&mut h, &[(1919, 1079, RED)]);
    call(&mut h, XLET, "hd");
    for line in ["set true 1280x720", "scene 1280x720", "toolkit 1280x720", "share 1.0 1.0"] {
        expect(&mut h, line);
    }
    expect(&mut h, "inside 630,340 128x72");
    expect(&mut h, "any true");
    assert!(!h.captured().contains("hd true"), "{}", h.captured());
    expect_pixels(&mut h, &[(1279, 719, RED)]);
    let size = |h: &Harness| h.plane.snapshot().map(|f| (f.width(), f.height()));
    assert_eq!(size(&h), Some((1280, 720)));
    call(&mut h, XLET, "sd");
    expect(&mut h, "scene 720x480");
    expect(&mut h, "hd true");
    expect_pixels(&mut h, &[(719, 479, RED)]);
    assert_eq!(size(&h), Some((720, 480)));
}
