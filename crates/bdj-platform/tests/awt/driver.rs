//! Runs fixture Xlets and checks what they print and draw.

use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_vm::mem::JRef;
use bdj_vm::Value;

pub const RED: u32 = 0xFFFF_0000;
pub const GREEN: u32 = 0xFF00_FF00;
pub const BLUE: u32 = 0xFF00_00FF;
/// Only turns a hang into a failure.
pub const WAIT: Duration = Duration::from_secs(60);

/// Waits until the Xlet says it is ready. It runs as application 1.`aid`.
pub fn launch(h: &mut Harness, xlet: &str, mode: &str, aid: u32) -> JRef {
    h.clear_captured();
    let mode = h.machine.new_string_obj(mode).expect("mode");
    h.machine
        .invoke_static("awt/Mode", "set", "(Ljava/lang/String;)V", &[Value::Ref(mode)])
        .expect("mode");
    let ctx = h.load_app(&AppSpec {
        oid: 1,
        aid,
        xlet_class: xlet.to_string(),
        home: "/bd/home".to_string(),
        args: Vec::new(),
        scope: None,
    });
    h.init_app(ctx);
    h.start_app(ctx);
    expect(h, "ready");
    let out = h.captured();
    assert!(!out.contains("failed"), "{out}");
    ctx
}

pub fn start(mut h: Harness, xlet: &str, mode: &str) -> Harness {
    launch(&mut h, xlet, mode, 2);
    h
}

pub fn expect(h: &mut Harness, line: &str) {
    assert!(
        h.wait_for(|h| h.captured().lines().any(|l| l == line), WAIT),
        "no {line:?} in:\n{}{:?}",
        h.captured(),
        h.drain_log()
    );
}

pub fn call(h: &mut Harness, xlet: &str, name: &str) {
    h.clear_captured();
    h.machine.invoke_static(xlet, name, "()V", &[]).expect(name);
}

pub fn pixel(h: &Harness, x: usize, y: usize) -> u32 {
    h.gui_sync();
    h.plane.snapshot().map_or(0, |f| f.as_slice()[y * f.width() as usize + x] as u32)
}

pub fn expect_pixels(h: &mut Harness, want: &[(usize, usize, u32)]) {
    let ok = h.wait_for(|h| want.iter().all(|&(x, y, c)| pixel(h, x, y) == c), WAIT);
    let got: Vec<_> = want.iter().map(|&(x, y, _)| (x, y, pixel(h, x, y))).collect();
    assert!(ok, "want {want:x?}\n got {got:x?}\n{}{:?}", h.captured(), h.drain_log());
}
