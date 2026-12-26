use std::sync::Arc;

use bdj_platform::bluray::vfs::PlatformVfs;
use bdj_platform::harness::Harness;

use crate::driver::{self, expect, expect_pixels, BLUE, GREEN, RED};
use crate::support::harness;

const XLET: &str = "awt/SceneXlet";

fn start_in(mut h: Harness, mode: &str) -> Harness {
    driver::launch(&mut h, XLET, mode, 2);
    h
}

fn start(mode: &str) -> Harness {
    start_in(harness(), mode)
}

fn call(h: &mut Harness, name: &str) {
    driver::call(h, XLET, name);
}

#[test]
fn scene_paints_children_in_order_and_repaints_what_changes_uncover() {
    let mut h = start("boxes");
    expect_pixels(&mut h, &[(12, 12, RED), (40, 40, BLUE), (60, 60, BLUE), (5, 5, 0), (80, 80, 0)]);
    assert!(!h.captured().contains(" false"), "painted off the event thread: {}", h.captured());

    call(&mut h, "swap");
    expect_pixels(&mut h, &[(40, 40, RED), (60, 60, BLUE)]);

    call(&mut h, "nudge");
    expect(&mut h, "paint back 5,5,10,10 true");

    call(&mut h, "moveBack");
    expect_pixels(&mut h, &[(12, 12, 0), (40, 40, BLUE), (120, 120, RED)]);

    call(&mut h, "hideFront");
    expect_pixels(&mut h, &[(40, 40, 0), (60, 60, 0), (120, 120, RED)]);

    call(&mut h, "hideScene");
    expect_pixels(&mut h, &[(120, 120, 0)]);
}

#[test]
fn keys_reach_the_focused_plain_component_as_press_type_release() {
    let mut h = start("keys");
    expect(&mut h, "gained back");
    // VK_ENTER types a newline; an arrow types nothing.
    h.clear_captured();
    assert!(h.inject_key(10));
    expect(&mut h, "back released 10 65535");
    assert_eq!(h.captured(), "back pressed 10 65535\nback typed 0 10\nback released 10 65535\n");

    h.clear_captured();
    assert!(h.inject_key(39));
    expect(&mut h, "back released 39 65535");
    assert_eq!(h.captured(), "back pressed 39 65535\nback typed 0 39\nback released 39 65535\n");

    call(&mut h, "focusFront");
    expect(&mut h, "gained front");
    assert!(h.captured().starts_with("lost back\n"), "{}", h.captured());
    h.clear_captured();
    assert!(h.inject_key(39));
    expect(&mut h, "front released 39 65535");
    assert!(!h.captured().contains("back"), "{}", h.captured());
}

#[test]
fn images_load_from_bytes_and_paths_and_report_completion() {
    let mut h = harness();
    let red = [255u8, 0, 0, 255].repeat(4);
    let disc = bdj_vm::MemoryVfs::new();
    disc.insert("/bd/pic.png", bdj_graphics::png::encode_rgba(2, 2, &red));
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    let mut h = start_in(h, "images");
    for line in [
        "good true false 8",
        "bad true true",
        "size 2x2 -1",
        "cached true",
        "observed true 2x2",
        "drawn true ffff0000",
        "scaled 4",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn disc_fonts_resolve_by_directory_name_and_by_file() {
    let mut h = harness();
    let disc = bdj_vm::MemoryVfs::new();
    let face = include_bytes!("../../../bdj-graphics/fonts/LiberationMono-Regular.ttf");
    disc.insert(
        "/bd/BDMV/AUXDATA/dvb.fontindex",
        b"<fontdirectory><font><name>Menu</name><fontformat>OTF</fontformat>\
          <filename>00001.ttf</filename></font></fontdirectory>"
            .to_vec(),
    );
    disc.insert("/bd/BDMV/AUXDATA/00001.ttf", face.to_vec());
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    h.machine.set_property("bluray.vfs.root".to_string(), "/bd".to_string());
    let mut h = start_in(h, "fonts");
    for line in ["menu Menu true true", "missing true", "file 12", "ink true baseline 49 rise true"] {
        expect(&mut h, line);
    }
}

#[test]
fn event_queue_runs_work_in_order_on_its_own_thread() {
    let mut h = start("queue");
    expect(&mut h, "order 012in false");
    expect(&mut h, "wrapped java.lang.IllegalStateException: x");
}

#[test]
fn drawing_straight_to_the_screen_shows_after_sync() {
    let mut h = start("direct");
    // The Src blit writes the transparent right half too, and the component clips it.
    expect_pixels(&mut h, &[(6, 6, GREEN), (14, 24, GREEN), (20, 10, 0), (26, 26, 0)]);
}

#[test]
fn dropped_images_and_graphics_are_reclaimed() {
    let h = start("garbage");
    let live = || bdj_platform::gui::GuiState::lock(&h.session).live_objects();
    assert!(live().1 < 120, "nothing was reclaimed while allocating: {:?}", live());
}

#[test]
fn layout_managers_place_children() {
    let mut h = start("layout");
    for line in [
        "North 0,0,100,8",
        "South 0,52,100,8",
        "West 0,10,10,40",
        "East 90,10,10,40",
        "Center 12,10,76,40",
        "grid0 0,0,48,28",
        "grid3 52,32,48,28",
        "flow 42,1,10,8",
        "at true true true 4",
    ] {
        expect(&mut h, line);
    }
}
