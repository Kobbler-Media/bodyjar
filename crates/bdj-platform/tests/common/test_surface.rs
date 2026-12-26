use bdj_graphics::{DirtyRect, PlaneView};
use bdj_platform::Surface;

/// One call on the surface; a close is all zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceEvent {
    pub w: u32,
    pub h: u32,
    /// Inclusive corners.
    pub dirty: Option<(u32, u32, u32, u32)>,
    pub plane_open: bool,
    pub pixels: bool,
}

/// Records the calls and keeps the last buffer.
#[derive(Default)]
pub struct TestSurface {
    pub events: Vec<SurfaceEvent>,
    open: bool,
    last: Option<Vec<i32>>,
}

impl TestSurface {
    pub fn pixels(&self) -> Option<Vec<i32>> {
        self.last.clone()
    }
}

impl Surface for TestSurface {
    fn present(&mut self, view: &PlaneView<'_>, dirty: &[DirtyRect]) {
        self.events.push(SurfaceEvent {
            w: view.width,
            h: view.height,
            dirty: dirty
                .iter()
                .map(|r| (r.x, r.y, r.x + r.width - 1, r.y + r.height - 1))
                .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
            plane_open: !std::mem::replace(&mut self.open, true),
            pixels: true,
        });
        self.last = Some(view.pixels.to_vec());
    }

    fn close(&mut self) {
        self.open = false;
        self.events.push(SurfaceEvent { w: 0, h: 0, dirty: None, plane_open: false, pixels: false });
    }
}
