//! A menu with a PNG and a JPEG image: the blitted pixels, the toolkit's image cache, the Java
//! heap, what a repaint costs, and the frame capture. The expected pixels come from the table
//! in `gen.py` that the images were made from, not from the decoder.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_vm::Value;

#[path = "../common/flatten.rs"]
mod flatten;
use flatten::flatten_over_black;
#[path = "../common/settle.rs"]
mod settle;
use settle::wait_drawn;
#[path = "../common/repaint.rs"]
mod repaint;
use repaint::check_repaint_cost;

const XLET: &str = "drawing/ImageMenuXlet";
/// Where the harness puts the images, and the machine's home.
const HOME: &str = "/bd/home";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const W: u32 = 1920;
const H: u32 = 1080;

const MENU_PNG: &[u8] = include_bytes!("../../../bdj-graphics/tests/images/menu.png");
const MENU_JPG: &[u8] = include_bytes!("../../../bdj-graphics/tests/images/menu.jpg");
const HD1080_PNG: &[u8] = include_bytes!("../../../bdj-graphics/tests/images/hd1080.png");

const PIC_X: i32 = 600;
const PIC_Y: i32 = 300;
const BTN_X: i32 = 900;
const BTN_Y: i32 = 300;

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        XLET,
        include_bytes!("classes/drawing/ImageMenuXlet.class").to_vec(),
    )]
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

fn seed_menu(h: &mut Harness) {
    h.machine.set_xlet_home(HOME);
    seed(h, &format!("{HOME}/menu.png"), MENU_PNG);
    seed(h, &format!("{HOME}/menu.jpg"), MENU_JPG);
}

fn start_image_menu(h: &mut Harness) {
    seed_menu(h);
    let nav = Arc::new(Mutex::new(bdj_platform::MockNavigator::new()));
    let _handle = h.open(nav);
    let ctx = h.load_app(&spec());
    h.init_app(ctx);
    assert!(h.wait_state(ctx, 3, WATCHDOG), "init did not reach PAUSED");
    h.start_app(ctx);
    assert!(h.wait_state(ctx, 0, WATCHDOG), "start did not reach STARTED");
    assert!(
        h.wait_for(
            |h| h.captured().lines().any(|l| l == "ready"),
            WATCHDOG
        ),
        "the xlet never reported ready; captured:\n{}",
        h.captured()
    );
}

#[test]
fn image_menu_pin() {
    for round in 0..5 {
        let mut h = Harness::new(fixture_classes());
        start_image_menu(&mut h);

        let out = h.captured();
        assert!(
            out.lines().any(|l| l == "cache-hit:true"),
            "round {round}: the decode cache missed (a second getImage \
             re-decoded); captured:\n{out}"
        );
        assert!(
            out.lines().any(|l| l == "jpg-distinct:true"),
            "round {round}: the cache collapsed distinct paths; captured:\n{out}"
        );

        wait_drawn(&mut h);
        let frame = h.plane.snapshot().expect("the plane is open");
        let buf = frame.as_slice();
        assert_eq!(buf.len(), (W * H) as usize, "round {round}: buffer size");
        let at = |x: i32, y: i32| buf[((y as u32) * W + x as u32) as usize];

        // From the table in `gen.py`: a green core, a red ring and a transparent border.
        assert_eq!(
            at(PIC_X + 5, PIC_Y + 5),
            0xFF00_C800u32 as i32,
            "round {round}: the green core pixel mutated"
        );
        assert_eq!(
            at(PIC_X + 10, PIC_Y + 10),
            0xFF00_C800u32 as i32,
            "round {round}: the green core's far corner mutated"
        );
        assert_eq!(
            at(PIC_X + 2, PIC_Y + 5),
            0xFFC8_0000u32 as i32,
            "round {round}: the red ring pixel mutated"
        );
        assert_eq!(
            at(PIC_X + 11, PIC_Y + 11),
            0xFFC8_0000u32 as i32,
            "round {round}: the red ring's far corner mutated"
        );
        assert_eq!(
            at(PIC_X, PIC_Y),
            0,
            "round {round}: the transparent border did not leave the \
             destination alone (the alpha leg mutated)"
        );
        assert_eq!(
            at(PIC_X + 1, PIC_Y + 1),
            0,
            "round {round}: the border's inner corner mutated"
        );

        // JPEG is lossy, so this only checks which colour dominates.
        let centre = at(BTN_X + 8, BTN_Y + 8);
        let (cr, cg, cb) = (
            (centre >> 16) & 0xFF,
            (centre >> 8) & 0xFF,
            centre & 0xFF,
        );
        assert!(
            cg > 140 && cr < 90 && cb < 90,
            "round {round}: the JPEG blit's centre is not the green core: \
             ({cr},{cg},{cb})"
        );
        // The field is blue with red at even coordinates; (3,3) is blue.
        let field = at(BTN_X + 3, BTN_Y + 3);
        let (fr, _fg, fb) = ((field >> 16) & 0xFF, (field >> 8) & 0xFF, field & 0xFF);
        assert!(
            fb > fr && fb > 90,
            "round {round}: the JPEG blit's field is not the blue cell: ({fr},?,{fb})"
        );

        h.shutdown().expect("shutdown");
    }
}

/// Decoded images live outside the Java heap; as `int[]`s they would take 8.3 MB each.
#[test]
fn heap_shape_no_int_array_pin() {
    let mut h = Harness::new(vec![]);
    h.machine.set_xlet_home(HOME);
    const N: usize = 4;
    for i in 0..N {
        seed(&h, &format!("{HOME}/hd{i}.png"), HD1080_PNG);
    }
    let tk = h
        .machine
        .invoke_static("java/awt/Toolkit", "getDefaultToolkit", "()Ljava/awt/Toolkit;", &[])
        .expect("getDefaultToolkit");
    let tk = match tk {
        Some(Value::Ref(r)) => r,
        other => panic!("getDefaultToolkit returned {other:?}"),
    };

    let before = h.machine.memory().snapshot().bytes_in_use;
    let images0 = h.session.gui().lock().unwrap().live_objects().0;
    assert_eq!(images0, 0, "a fresh world decodes nothing");

    for i in 0..N {
        let name = format!("hd{i}.png");
        let s = h.machine.new_string_obj(&name).expect("string");
        let img = h
            .machine
            .call_method(
                tk,
                "getImage",
                "(Ljava/lang/String;)Ljava/awt/Image;",
                &[Value::Ref(s)],
            )
            .unwrap_or_else(|e| panic!("getImage({name}): {e}"));
        match img {
            Value::Ref(r) if !r.is_null() => {}
            other => panic!("getImage({name}) returned {other:?}"),
        }
    }

    let after = h.machine.memory().snapshot().bytes_in_use;
    let images1 = h.session.gui().lock().unwrap().live_objects().0;
    assert_eq!(
        images1, images0 + N,
        "the Rust-side decode map did not grow by {N} (the decode \
         never ran — the pin would be vacuous)"
    );
    let grown = after.saturating_sub(before);
    assert!(
        grown < 1024 * 1024,
        "the VM heap grew by {grown} bytes over {N} 1080p loads — an \
         int[] is creeping onto the VM heap (one is 8.3 MiB; \
         {N} loads would add {:.1} MiB)",
        (N as f64) * (W as f64) * (H as f64) * 4.0 / (1024.0 * 1024.0)
    );
    println!(
        "heap shape: {N} 1080p loads grew the VM heap by {grown} bytes \
         (the bitmaps are Rust-side; {N} int[]s would have been {:.1} MiB)",
        (N as f64) * (W as f64) * (H as f64) * 4.0 / (1024.0 * 1024.0)
    );
}

#[test]
fn repainting_the_picture_costs_only_its_pixels() {
    let mut h = Harness::new(fixture_classes());
    start_image_menu(&mut h);
    wait_drawn(&mut h);
    check_repaint_cost(&mut h, XLET, (16, 16));
    h.shutdown().expect("shutdown");
}

/// Rewrites `tests/frames/image-menu.png`:
///
/// ```text
/// cargo test --release -p bdj-platform --test drawing_image rewrite_the_image_menu_frame -- --ignored --nocapture
/// ```
#[test]
#[ignore]
fn rewrite_the_image_menu_frame() {
    let mut h = Harness::new(fixture_classes());
    start_image_menu(&mut h);
    wait_drawn(&mut h);
    let frame = flatten_over_black(&h.plane.snapshot().expect("the plane is open"));
    let png = bdj_graphics::png::frame_to_png(&frame);
    // Tests run in the package directory.
    let dir = std::path::Path::new("../../tests/frames");
    let path = dir.join("image-menu.png");
    std::fs::write(&path, &png).expect("the frame write");
    println!(
        "captured {} ({} bytes) — fill the manifest row (tests/frames/manifest.md)",
        path.display(),
        png.len()
    );
    h.shutdown().expect("shutdown");
}