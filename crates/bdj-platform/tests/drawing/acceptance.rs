//! One driven scene with text, images and the real compositor, read back from the plane and
//! compared with `tests/frames/acceptance-scene.png`.
//!
//! Expected ink comes from the font metrics and the fixture's layout, and expected image pixels
//! from `gen_acceptance_art.py`, never from the renderer.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_graphics::font::FontDb;
use bdj_graphics::{source_over, Frame};
use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;

#[path = "../common/flatten.rs"]
mod flatten;
use flatten::flatten_over_black;
#[path = "../common/settle.rs"]
mod settle;
use settle::wait_drawn;
#[path = "../common/repaint.rs"]
mod repaint;
use repaint::{check_repaint_cost, repaint_frame};

const XLET: &str = "drawing/AcceptanceMenuXlet";
/// Where the harness puts the images, and the machine's home.
const HOME: &str = "/bd/home";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const W: u32 = 1920;
const H: u32 = 1080;

const SCENE_BG: i32 = 0;
const FOCUS_RING: i32 = 0xFFFF_FF00u32 as i32;
/// As `gui::RING_W`.
const RING_W: i32 = 2;
/// The space the look keeps free around the text.
const INSET: i32 = 2;
/// As `gui::DEFAULT_FONT_SIZE`.
const FONT_SIZE: i32 = 24;

/// AWT key codes.
const VK_DOWN: i32 = 40;
const VK_ENTER: i32 = 10;

/// The labels and rectangles of `AcceptanceMenuXlet.java`.
const TITLE: (&str, (i32, i32, i32, i32)) = ("MENU", (100, 50, 200, 40));
const PLAY: (&str, (i32, i32, i32, i32)) = ("PLAY", (100, 150, 400, 210));
const STOP: (&str, (i32, i32, i32, i32)) = ("STOP", (100, 250, 400, 310));
const EXIT: (&str, (i32, i32, i32, i32)) = ("EXIT", (100, 350, 400, 410));
/// The image is drawn at its own size, so nothing is clipped.
const ART_ORIGIN: (i32, i32) = (600, 300);
const ART_SIZE: i32 = 64;

const BANNER_ORIGIN: (i32, i32) = (900, 300);

const MENU_JPG: &[u8] = include_bytes!("../../../bdj-graphics/tests/images/menu.jpg");
const ART_PNG: &[u8] = include_bytes!("../../../bdj-graphics/tests/images/acceptance-art.png");

const COMMITTED_FRAME: &[u8] = include_bytes!("../../../../tests/frames/acceptance-scene.png");

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "drawing/AcceptanceMenuXlet",
            include_bytes!("classes/drawing/AcceptanceMenuXlet.class").to_vec(),
        ),
        (
            "drawing/AcceptanceMenuXlet$Rep",
            include_bytes!("classes/drawing/AcceptanceMenuXlet$Rep.class").to_vec(),
        ),
        (
            "drawing/AcceptanceMenuXlet$Act",
            include_bytes!("classes/drawing/AcceptanceMenuXlet$Act.class").to_vec(),
        ),
    ]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: HOME.to_string(),
        args: vec![],
        scope: None,
    }
}

fn seed(h: &Harness, path: &str, bytes: &[u8]) {
    h.platform_vfs()
        .disc()
        .write_file(path, bytes)
        .unwrap_or_else(|e| panic!("seed {path}: {e}"));
}

fn seed_assets(h: &mut Harness) {
    h.machine.set_xlet_home(HOME);
    seed(h, &format!("{HOME}/art.png"), ART_PNG);
    seed(h, &format!("{HOME}/menu.jpg"), MENU_JPG);
}

fn has_line(h: &Harness, line: &str) -> bool {
    h.captured().lines().any(|l| l == line)
}

fn wait_line(h: &mut Harness, line: &str, round: u32) {
    assert!(
        h.wait_for(|h| has_line(h, line), WATCHDOG),
        "round {round}: the line {line:?} never arrived; captured:\n{}",
        h.captured()
    );
}

/// Starts the xlet and waits until it has drawn with the focus on PLAY.
fn start_acceptance(round: u32) -> Harness {
    let mut h = Harness::new(fixture_classes());
    seed_assets(&mut h);
    let nav = Arc::new(Mutex::new(bdj_platform::MockNavigator::new()));
    let _handle = h.open(nav);
    let ctx = h.load_app(&spec());
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, 3, WATCHDOG),
        "round {round}: init did not reach PAUSED"
    );
    h.start_app(ctx);
    assert!(
        h.wait_state(ctx, 0, WATCHDOG),
        "round {round}: start did not reach STARTED"
    );
    wait_line(&mut h, "cache-hit:true", round);
    wait_line(&mut h, "jpg-distinct:true", round);
    wait_line(&mut h, "ready", round);
    wait_line(&mut h, "focus:gained:PLAY", round);
    wait_drawn(&mut h);
    h
}


/// Move the focus from PLAY to STOP and finish drawing. The refresh shows half-drawn frames, so
/// the first one with the border on STOP may still lack its label.
fn drive_to_stop(h: &mut Harness, round: u32) {
    assert!(
        h.inject_key(VK_DOWN),
        "round {round}: VK_DOWN was dropped (no focused target?)"
    );
    wait_line(h, "focus:lost:PLAY", round);
    wait_line(h, "focus:gained:STOP", round);
    wait_drawn(h);
    assert!(ring_on(h, STOP.1 .1), "round {round}: no border on STOP");
}

fn presented_pixels(h: &Harness, round: u32) -> Vec<i32> {
    let frame = h
        .plane
        .snapshot()
        .unwrap_or_else(|| panic!("round {round}: the plane is closed"));
    assert_eq!(frame.width(), W, "round {round}: the scene width");
    assert_eq!(frame.height(), H, "round {round}: the scene height");
    frame.as_slice().to_vec()
}

/// Whether the focus border is drawn on the button at `y`.
fn ring_on(h: &Harness, y: i32) -> bool {
    h.plane
        .with_presented(|v| v.pixels[((y * W as i32) + 100) as usize] != SCENE_BG)
        .unwrap_or(false)
}

/// Where a label's glyphs must be, in inclusive scene coordinates.
#[derive(Clone, Debug)]
struct Ink {
    boxes: Vec<(i32, i32, i32, i32)>,
    /// The union of the boxes, one pixel larger on each side.
    region: (i32, i32, i32, i32),
}

/// Works the boxes out from the font metrics, not from the frame.
fn label_ink(text: &str, rect: (i32, i32, i32, i32)) -> Ink {
    let mut db = FontDb::new();
    let face = db.default_face();
    let baseline = rect.1 + INSET + db.line_px(&face, FONT_SIZE).ascent;
    let mut pen_x = rect.0 + INSET;
    let mut boxes: Vec<(i32, i32, i32, i32)> = Vec::new();
    for ch in text.chars() {
        if let Some(r) = db.glyph(&face, FONT_SIZE, ch) {
            if r.width > 0 && r.height > 0 {
                let x0 = pen_x + r.left;
                let y0 = baseline - r.top;
                boxes.push((
                    x0,
                    y0,
                    x0 + r.width as i32 - 1,
                    y0 + r.height as i32 - 1,
                ));
            }
            pen_x += r.advance;
        }
    }
    assert!(
        !boxes.is_empty(),
        "the authored label {text:?} rasterised no glyphs — the ink \
         check would be vacuous"
    );
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for b in &boxes {
        x0 = x0.min(b.0);
        y0 = y0.min(b.1);
        x1 = x1.max(b.2);
        y1 = y1.max(b.3);
    }
    Ink {
        boxes,
        region: (x0 - 1, y0 - 1, x1 + 1, y1 + 1),
    }
}

fn on_ring(x: i32, y: i32, rect: (i32, i32, i32, i32)) -> bool {
    let (x0, y0, x1, y1) = rect;
    let edge = x < x0 + RING_W || x >= x1 - RING_W || y < y0 + RING_W || y >= y1 - RING_W;
    edge && x >= x0 && x < x1 && y >= y0 && y < y1
}

/// Every glyph box has ink, and nothing else around the label does except the focus border. `rect`
/// is the component's rectangle when it has the focus.
fn assert_label_ink(buf: &[i32], label: &str, ink: &Ink, rect: Option<(i32, i32, i32, i32)>, what: &str) {
    let at = |x: i32, y: i32| buf[((y as u32) * W + x as u32) as usize];
    let (rx0, ry0, rx1, ry1) = ink.region;
    for (i, b) in ink.boxes.iter().enumerate() {
        let mut inked = false;
        for y in b.1..=b.3 {
            for x in b.0..=b.2 {
                if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
                    continue;
                }
                if at(x, y) != SCENE_BG {
                    inked = true;
                    break;
                }
            }
            if inked {
                break;
            }
        }
        assert!(
            inked,
            "{what}: the glyph {i:?} of {label:?} (authored box \
             {b:?}) carries no ink — a dead glyph leg (an unmapped \
             char or a no-op blit)"
        );
    }
    let mut stray = None;
    for y in ry0.max(0)..=ry1.min(H as i32 - 1) {
        for x in rx0.max(0)..=rx1.min(W as i32 - 1) {
            if at(x, y) == SCENE_BG {
                continue;
            }
            let in_box = ink.boxes.iter().any(|b| x >= b.0 && x <= b.2 && y >= b.1 && y <= b.3);
            if in_box {
                continue;
            }
            let ring_leg = match rect {
                Some(r) => on_ring(x, y, r),
                None => false,
            };
            if ring_leg {
                continue;
            }
            stray = Some((x, y, at(x, y)));
            break;
        }
        if stray.is_some() {
            break;
        }
    }
    assert!(
        stray.is_none(),
        "{what}: a non-background pixel at {stray:?} lies outside \
         every authored glyph box ({:?}) and off the ring — the blit \
         is shifted, doubled, or painting content the fixture never \
         authored",
        ink.boxes
    );
}

/// The art's white centre and the title's ink arrive on the plane as painted.
fn assert_unchanged_colours(buf: &[i32], ink: &Ink, round: u32) {
    let white = buf[(((ART_ORIGIN.1 + 32) * W as i32) + (ART_ORIGIN.0 + 32)) as usize];
    assert_eq!(
        white,
        0xFFFF_FFFFu32 as i32,
        "round {round}: the art's white centre is {white:#010x}, not white"
    );
    // White text over black must stay neutral, and its best covered pixel is at least half covered.
    let at = |x: i32, y: i32| buf[((y as u32) * W + x as u32) as usize];
    let mut best_lum = 0u32;
    let mut best_px = 0u32;
    for b in &ink.boxes {
        for y in b.1.max(0)..=b.3.min(H as i32 - 1) {
            for x in b.0.max(0)..=b.2.min(W as i32 - 1) {
                let p = (source_over(at(x, y), 0xFF00_0000u32 as i32) as u32) & 0x00FF_FFFF;
                let lum = (p >> 16) & 0xFF;
                if lum > best_lum {
                    best_lum = lum;
                    best_px = p;
                }
            }
        }
    }
    assert!(
        best_lum >= 128,
        "round {round}: the title's brightest ink pixel is only \
         {best_lum}/255 — the glyph blend is not reaching the default \
         foreground"
    );
    let (r, g, b) = (
        (best_px >> 16) & 0xFF,
        (best_px >> 8) & 0xFF,
        best_px & 0xFF,
    );
    assert!(
        (r as i32 - g as i32).abs() <= 1 && (g as i32 - b as i32).abs() <= 1,
        "round {round}: the brightest glyph ink is not neutral \
         ({r},{g},{b}) — white ink source-over black must stay neutral \
         (a channel swap or an encode leg reddens)"
    );
}

#[test]
fn acceptance_scene_pin() {
    let (title_ink, play_ink, stop_ink, exit_ink) = (
        label_ink(TITLE.0, TITLE.1),
        label_ink(PLAY.0, PLAY.1),
        label_ink(STOP.0, STOP.1),
        label_ink(EXIT.0, EXIT.1),
    );
    for round in 0..5u32 {
        let mut h = start_acceptance(round);
        drive_to_stop(&mut h, round);
        repaint_frame(&mut h, XLET);
        let buf = presented_pixels(&h, round);
        assert_eq!(buf.len(), (W * H) as usize, "round {round}: buffer size");
        let at = |x: i32, y: i32| buf[((y as u32) * W + x as u32) as usize];

        assert_eq!(
            at(STOP.1.0, STOP.1.1),
            FOCUS_RING,
            "round {round}: the ring's top-left corner is not on STOP"
        );
        assert_eq!(
            at(PLAY.1.0, PLAY.1.1),
            SCENE_BG,
            "round {round}: the ring lingered on PLAY"
        );
        assert_eq!(
            at(EXIT.1.0, EXIT.1.1),
            SCENE_BG,
            "round {round}: the ring appeared on EXIT (never focused)"
        );

        assert_label_ink(
            &buf,
            TITLE.0,
            &title_ink,
            None,
            &format!("round {round}: the title"),
        );
        assert_label_ink(
            &buf,
            PLAY.0,
            &play_ink,
            None,
            &format!("round {round}: PLAY's label"),
        );
        assert_label_ink(
            &buf,
            STOP.0,
            &stop_ink,
            Some(STOP.1),
            &format!("round {round}: STOP's label"),
        );
        assert_label_ink(
            &buf,
            EXIT.0,
            &exit_ink,
            None,
            &format!("round {round}: EXIT's label"),
        );

        // The expected pixels are listed in `gen_acceptance_art.py`.
        assert_eq!(
            at(ART_ORIGIN.0, ART_ORIGIN.1),
            SCENE_BG,
            "round {round}: the art's transparent corner did not leave \
             the destination untouched (a dropped alpha leg)"
        );
        assert_eq!(
            at(ART_ORIGIN.0 + 63, ART_ORIGIN.1),
            SCENE_BG,
            "round {round}: the art's transparent top-right corner \
             painted"
        );
        assert_eq!(
            at(
                ART_ORIGIN.0 + ART_SIZE - 1,
                ART_ORIGIN.1 + ART_SIZE - 1
            ),
            SCENE_BG,
            "round {round}: the art's far transparent corner painted"
        );
        assert_eq!(
            at(ART_ORIGIN.0 + 5, ART_ORIGIN.1 + 5),
            0xFFC8_0000u32 as i32,
            "round {round}: the art's red ring pixel mutated"
        );
        assert_eq!(
            at(ART_ORIGIN.0 + 25, ART_ORIGIN.1 + 25),
            0xFF00_C800u32 as i32,
            "round {round}: the art's green core pixel mutated"
        );
        assert_eq!(
            at(ART_ORIGIN.0 + 50, ART_ORIGIN.1 + 50),
            0xFF00_00C8u32 as i32,
            "round {round}: the art's blue field pixel mutated"
        );
        // JPEG is lossy, so this only checks which colour dominates.
        let banner = at(BANNER_ORIGIN.0 + 3, BANNER_ORIGIN.1 + 3);
        let (br, bg, bb) = (
            (banner >> 16) & 0xFF,
            (banner >> 8) & 0xFF,
            banner & 0xFF,
        );
        assert_ne!(
            banner,
            (0xFF00_0000u32 as i32) | 7,
            "round {round}: the graphic button painted the pattern \
             stand-in — the JPEG never blitted"
        );
        assert!(
            bb > br && bb > 90,
            "round {round}: the JPEG blit's field is not the blue \
             cell: ({br},{bg},{bb})"
        );

        for &(x, y) in &[
            (500i32, 500i32),
            (1200, 800),
            (ART_ORIGIN.0 + 100, ART_ORIGIN.1 + 50),
        ] {
            assert_eq!(
                at(x, y),
                SCENE_BG,
                "round {round}: an empty scene pixel at ({x},{y}) is \
                 not the background"
            );
        }

        assert_unchanged_colours(&buf, &title_ink, round);

        assert!(
            h.inject_key(VK_ENTER),
            "round {round}: VK_ENTER was dropped"
        );
        wait_line(&mut h, "action:STOP", round);
        h.shutdown().expect("shutdown");
    }
}

/// Drive the scene and return what the plane shows over a black screen.
fn capture(round: u32) -> Frame {
    let mut h = start_acceptance(round);
    drive_to_stop(&mut h, round);
    repaint_frame(&mut h, XLET);
    let frame = flatten_over_black(&h.plane.snapshot().expect("the plane is open"));
    h.shutdown().expect("shutdown");
    frame
}

/// Two worlds, so that nothing one leaves behind can reach the other's frame.
#[test]
fn committed_frame_reproduces() {
    let committed = bdj_graphics::image::decode(COMMITTED_FRAME).expect("the committed PNG");
    assert_eq!((committed.width(), committed.height()), (W, H));
    for world in 0..2 {
        let frame = capture(world);
        let differs = frame.as_slice().iter().zip(committed.pixels()).position(|(a, b)| a != b);
        let at = differs.map(|i| {
            let shown = [frame.as_slice()[i], committed.pixels()[i]].map(|p| format!("{p:08x}"));
            (i as u32 % W, i as u32 / W, shown)
        });
        assert_eq!(at, None, "world {world}: first difference, ours then the committed frame's");
    }
}

/// Rewrites `tests/frames/acceptance-scene.png`; the manifest needs its new sha256.
///
/// ```text
/// cargo test --release -p bdj-platform --test drawing_acceptance rewrite_the_acceptance_frame -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn rewrite_the_acceptance_frame() {
    let png = bdj_graphics::png::frame_to_png(&capture(0));
    let dir = std::path::Path::new("../../tests/frames");
    let path = dir.join("acceptance-scene.png");
    std::fs::write(&path, &png).expect("the frame write");
    println!("captured {} ({} bytes)", path.display(), png.len());
}


#[test]
fn repainting_the_art_costs_only_its_pixels() {
    let mut h = start_acceptance(0);
    drive_to_stop(&mut h, 0);
    check_repaint_cost(&mut h, XLET, (64, 64));
    h.shutdown().expect("shutdown");
}

/// Sustained repainting neither allocates nor retains on the Java heap, keeps presenting, and
/// never moves the presented plane.
#[test]
fn render_loop_endurance_pin() {
    const N: usize = 200;
    let mut h = start_acceptance(0);
    drive_to_stop(&mut h, 0);
    // Past the first frames, which fill the caches.
    for _ in 0..20 {
        repaint_frame(&mut h, XLET);
    }
    let base = h.machine.memory().snapshot();
    let presented0 = h.plane.stats().presented;
    let plane_address = |h: &Harness| {
        h.plane.with_presented(|v| v.pixels.as_ptr() as usize).expect("the plane is open")
    };
    let address = plane_address(&h);
    for _ in 0..N {
        repaint_frame(&mut h, XLET);
        assert_eq!(plane_address(&h), address, "the presented plane was reallocated");
    }
    let after = h.machine.memory().snapshot();
    let presented_after = h.plane.stats().presented;

    assert!(
        presented_after >= presented0 + N as u64,
        "the plane presented {} times over a {N}-frame loop \
         (expected >= {N}) — the loop stalled",
        presented_after.saturating_sub(presented0)
    );

    let alloc_bytes = after.alloc_bytes.saturating_sub(base.alloc_bytes);
    let alloc_objects = after.alloc_objects.saturating_sub(base.alloc_objects);
    let bound = 4 * 1024 * 1024u64;
    assert!(
        alloc_bytes < bound,
        "the render loop allocated {alloc_bytes} bytes on the VM heap \
         over {N} full-frame repaints (bound {bound}) — the paint path \
         is crossing to the VM heap (one 1080p int[] is 8.3 MiB)"
    );
    assert!(
        alloc_objects < 8192,
        "the render loop allocated {alloc_objects} VM objects over \
         {N} repaints (bound 8192) — something per-frame is landing \
         on the Java heap"
    );

    let grown = after.bytes_in_use.saturating_sub(base.bytes_in_use);
    assert!(
        grown < bound,
        "the VM heap's in-use bytes grew by {grown} over {N} repaints \
         (bound {bound}) — the render loop is retaining"
    );
    // The live figures are from the last collection, so they mean something only if one ran in
    // between.
    if after.gc_count > base.gc_count {
        assert!(
            after.live_bytes <= base.live_bytes + bound,
            "the live set grew from {} to {} bytes over the loop — \
             the render loop retains",
            base.live_bytes,
            after.live_bytes
        );
        assert!(
            after.live_objects <= base.live_objects + 8192,
            "the live object count grew from {} to {} over the loop",
            base.live_objects,
            after.live_objects
        );
    }

    h.shutdown().expect("shutdown");
}