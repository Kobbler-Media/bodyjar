//! Prints full-screen drawing times. Run with:
//! `cargo test --release -p bdj-platform --test awt2d_timing -- --ignored --nocapture`

use std::time::{Duration, Instant};

use bdj_platform::awt2d::blit::{draw_image, ImageDraw};
use bdj_platform::awt2d::composite::Composite;
use bdj_platform::awt2d::geom::Rect;
use bdj_platform::awt2d::raster::Raster;
use bdj_platform::awt2d::shapes::fill_rect;

const SCREEN: Rect = Rect::new(0, 0, 1920, 1080);

fn painted(w: i32, h: i32, pixel: impl Fn(i32, i32) -> u32) -> Raster {
    let mut r = Raster::new(w, h);
    for (i, p) in r.pixels_mut().iter_mut().enumerate() {
        *p = pixel(i as i32 % w, i as i32 / w) as i32;
    }
    r
}

fn report(name: &str, mut run: impl FnMut()) {
    let mut times: Vec<Duration> = (0..30)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .collect();
    times.sort();
    println!(
        "{name}: median {:.2} ms, best {:.2} ms",
        ms(times[15]),
        ms(times[0])
    );
}

fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1e3
}

#[test]
#[ignore = "timing report"]
fn full_screen_times() {
    let opaque = |x: i32, y: i32| 0xFF00_0000 | (x * 7 + y * 13) as u32 & 0xFF_FFFF;
    // Discs on a transparent sheet: one fifth covered, with soft edges.
    let sprite = |x: i32, y: i32| {
        let (dx, dy) = (x % 100 - 50, y % 100 - 50);
        let alpha = ((26 * 26 - dx * dx - dy * dy) * 3).clamp(0, 255) as u32;
        alpha << 24 | 0x40_80C0
    };
    let full = painted(1920, 1080, opaque);
    let sheet = painted(1920, 1080, sprite);
    let quarter = painted(960, 540, opaque);
    let clear = sheet
        .pixels()
        .iter()
        .filter(|&&p| p as u32 >> 24 == 0)
        .count();
    println!(
        "sprite sheet: {}% transparent",
        clear * 100 / sheet.pixels().len()
    );

    let over = Composite::default();
    let copy = ImageDraw::from_corners(0, 0, 1920, 1080, 0, 0, 1920, 1080);
    let enlarge = ImageDraw::from_corners(0, 0, 1920, 1080, 0, 0, 960, 540);
    let smooth = ImageDraw {
        smooth: true,
        ..enlarge
    };
    for (ground, mut dst) in [
        ("opaque", full.clone()),
        ("translucent", painted(1920, 1080, |_, _| 0x8010_2030)),
    ] {
        dst.pixels_mut();
        report(&format!("sprite sheet over {ground}"), || {
            draw_image(&mut dst, SCREEN, &sheet, &copy);
        });
        report(&format!("translucent fill over {ground}"), || {
            fill_rect(&mut dst, SCREEN, SCREEN, 0x4020_3040, over);
        });
    }
    let mut dst = Raster::new(1920, 1080);
    report("opaque copy", || {
        draw_image(&mut dst, SCREEN, &full, &copy);
    });
    report("nearest 960x540 to full", || {
        draw_image(&mut dst, SCREEN, &quarter, &enlarge);
    });
    report("bilinear 960x540 to full", || {
        draw_image(&mut dst, SCREEN, &quarter, &smooth);
    });
}
