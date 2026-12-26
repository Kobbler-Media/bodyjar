//! What one frame of a menu that draws for itself may cost, measured in work rather than time.

use bdj_platform::gui::pixels::Content;
use bdj_platform::gui::GuiState;
use bdj_platform::harness::Harness;
use bdj_vm::{JavaFault, VmError};

const FRAMES: u64 = 60;
/// The background refresh may present a frame's drawing operations one by one.
const MOST_OPERATIONS: u64 = 4;

/// Call the fixture's `repaintFrame`, which paints one component and syncs.
pub fn repaint_frame(h: &mut Harness, xlet: &str) {
    match h.machine.invoke_static(xlet, "repaintFrame", "()V", &[]) {
        Ok(_) => {}
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") => {}
        Err(e) => panic!("repaintFrame: {e}"),
    }
}

/// Repainting a component of `width` x `height` copies only its pixels to the plane, never
/// clones a full-screen buffer and leaves next to nothing on the Java heap.
pub fn check_repaint_cost(h: &mut Harness, xlet: &str, (width, height): (u64, u64)) {
    // The first frame fills the caches.
    repaint_frame(h, xlet);
    let buffers = full_screen_buffers(h);
    let (stats, heap) = (h.plane.stats(), h.machine.memory().snapshot().alloc_bytes);
    for _ in 0..FRAMES {
        repaint_frame(h, xlet);
        assert_eq!(full_screen_buffers(h), buffers, "a full-screen buffer was cloned");
    }
    let copied = (h.plane.stats().bytes_copied - stats.bytes_copied) / FRAMES;
    let component = width * height * 4;
    assert!(
        (component..=component * MOST_OPERATIONS).contains(&copied),
        "{copied} bytes copied per frame for a component of {component}"
    );
    let allocated = (h.machine.memory().snapshot().alloc_bytes - heap) / FRAMES;
    assert!(allocated < 4096, "{allocated} bytes allocated per frame");
}

fn full_screen_buffers(h: &Harness) -> (usize, usize) {
    let plane = GuiState::lock(&h.session).plane();
    let drawn = match &*plane.screen().lock() {
        Content::Ready(raster) => raster.pixels().as_ptr() as usize,
        _ => panic!("the screen has no pixels"),
    };
    (drawn, h.plane.with_presented(|v| v.pixels.as_ptr() as usize).expect("the plane is open"))
}
