//! The state behind a Java `Graphics` object.

use std::sync::Arc;

use bdj_graphics::font::FaceModel;

use crate::awt2d::clip::ClipShape;
use crate::awt2d::composite::Composite;
use crate::awt2d::geom::Rect;

use super::layer::Layer;
use super::pixels::Pixels;

#[derive(Clone)]
pub struct GState {
    pub target: Arc<Pixels>,
    /// Whether the target is the visible plane.
    pub screen: bool,
    /// The user-space origin in target pixels.
    pub origin: (i32, i32),
    /// The region the context may never leave, in target pixels.
    pub bounds: Rect,
    /// The bounding box of the user clip in target pixels.
    pub clip: Option<Rect>,
    /// The user clip when it is not a rectangle; never reaches outside `limit`.
    pub shape: Option<Arc<ClipShape>>,
    /// The part of `bounds` the context may use when that is not a rectangle.
    pub limit: Option<Arc<ClipShape>>,
    /// The layer drawn into, when a container's children are not part of it.
    pub layer: Option<Arc<Layer>>,
    pub color: i32,
    /// The colour `clearRect` stores.
    pub background: i32,
    pub face: Option<Arc<FaceModel>>,
    pub size: i32,
    pub composite: Composite,
    /// The XOR-mode colour, while that mode is on.
    pub xor: Option<i32>,
}

impl GState {
    /// A context over `bounds` of a target, with the origin at the bounds' corner.
    pub fn new(target: Arc<Pixels>, screen: bool, origin: (i32, i32), bounds: Rect) -> GState {
        GState {
            target,
            screen,
            origin,
            bounds,
            clip: None,
            shape: None,
            limit: None,
            layer: None,
            color: 0xFF00_0000u32 as i32,
            background: 0,
            face: None,
            size: 12,
            composite: Composite::default(),
            xor: None,
        }
    }

    /// The effective clip in target pixels.
    pub fn device_clip(&self) -> Rect {
        self.clip.map_or(self.bounds, |c| c.intersect(self.bounds))
    }

    pub fn to_device(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::xywh(x, y, w, h).translate(self.origin.0, self.origin.1)
    }

    /// A user-space point in target pixels.
    pub fn point(&self, x: i32, y: i32) -> (i32, i32) {
        (x.saturating_add(self.origin.0), y.saturating_add(self.origin.1))
    }

    /// The pixels inside [`device_clip`](Self::device_clip) that may change, unless all may.
    pub fn device_shape(&self) -> Option<&Arc<ClipShape>> {
        self.shape.as_ref().or(self.limit.as_ref())
    }

    /// Whether drawing into a user-space rectangle could show.
    pub fn hits(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let r = self.to_device(x, y, w, h).intersect(self.device_clip());
        !r.is_empty()
            && self.device_shape().is_none_or(|s| !s.intersect(&ClipShape::rect(r)).is_empty())
    }

    /// Replace the clip by a target rectangle, or by nothing.
    pub fn set_clip(&mut self, clip: Option<Rect>) {
        self.clip = clip;
        self.shape = None;
    }

    /// Replace the clip by a user-space polygon.
    pub fn set_clip_polygon(&mut self, points: &[(i32, i32)]) {
        let points: Vec<_> = points.iter().map(|p| self.point(p.0, p.1)).collect();
        let bounds = points.iter().copied().map(|(x, y)| (x, y, x, y));
        let bounds = bounds.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
        self.clip = Some(bounds.map_or(Rect::default(), |b| Rect::new(b.0, b.1, b.2, b.3)));
        let shape = ClipShape::polygon(points, self.bounds);
        let shape = self.limit.as_ref().map(|l| shape.intersect(l)).unwrap_or(shape);
        self.shape = Some(Arc::new(shape));
    }

    /// Narrow the clip to a user-space rectangle.
    pub fn clip_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let r = self.to_device(x, y, w, h);
        self.clip = Some(self.clip.map_or(r, |c| c.intersect(r)));
        if let Some(shape) = &mut self.shape {
            *shape = Arc::new(shape.intersect(&ClipShape::rect(r)));
        }
    }

    /// The state for something drawn inside `area`, a rectangle of the target, that must not
    /// leave the current clip.
    pub fn within(mut self, area: Rect) -> GState {
        self.bounds = self.device_clip().intersect(area);
        self.clip = Some(self.bounds);
        self.limit = self.shape.take().or(self.limit);
        self.origin = (area.x0, area.y0);
        self
    }
}
