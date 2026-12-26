use std::sync::{Arc, Mutex};

use bdj_graphics::{
    DirtyRect, PlaneCompositor, PlaneHandles, PlaneObserver, PlaneReadout, PlaneUpdate,
    PlaneView, UpdateKind,
};

const W: u32 = 8;
const H: u32 = 6;

fn rect(x: u32, y: u32, width: u32, height: u32) -> DirtyRect {
    DirtyRect { x, y, width, height }
}

fn present(handles: &PlaneHandles, pixels: &[i32], size: (u32, u32), version: u64, dirty: &[DirtyRect]) {
    let view = PlaneView { pixels, width: size.0, height: size.1, version };
    handles.slot.lock().unwrap().present(&view, dirty);
}

fn opened() -> PlaneHandles {
    let handles = PlaneCompositor::build();
    present(&handles, &[1; (W * H) as usize], (W, H), 1, &[]);
    handles
}

fn snapshot(readout: &PlaneReadout) -> Vec<i32> {
    readout.snapshot().expect("open plane").as_slice().to_vec()
}

#[derive(Debug, PartialEq, Eq)]
struct Event {
    kind: UpdateKind,
    size: (u32, u32),
    dirty: Vec<DirtyRect>,
    version: u64,
    pixels: Option<Vec<i32>>,
}

struct Recorder {
    plane: PlaneReadout,
    events: Mutex<Vec<Event>>,
}

impl Recorder {
    fn install(handles: &PlaneHandles) -> Arc<Recorder> {
        let recorder = Arc::new(Recorder {
            plane: handles.readout.clone(),
            events: Mutex::default(),
        });
        handles.readout.set_observer(Some(recorder.clone()));
        recorder
    }

    fn take(&self) -> Vec<Event> {
        std::mem::take(&mut self.events.lock().unwrap())
    }
}

impl PlaneObserver for Recorder {
    fn plane_update(&self, update: &PlaneUpdate) {
        assert!(self.plane.state_lock_free(), "notified with the state lock held");
        self.events.lock().unwrap().push(Event {
            kind: update.kind,
            size: (update.width, update.height),
            dirty: update.dirty.to_vec(),
            version: update.version,
            pixels: update.with_pixels(<[i32]>::to_vec),
        });
    }
}

#[test]
fn only_dirty_pixels_reach_the_plane() {
    let full = (W * H) as usize;
    let cases: &[(&str, &[DirtyRect], &[DirtyRect])] = &[
        ("one rect", &[rect(2, 1, 3, 2)], &[rect(2, 1, 3, 2)]),
        ("single pixel at the far corner", &[rect(7, 5, 1, 1)], &[rect(7, 5, 1, 1)]),
        (
            "two rects",
            &[rect(0, 0, 1, 1), rect(4, 4, 2, 2)],
            &[rect(0, 0, 1, 1), rect(4, 4, 2, 2)],
        ),
        ("clipped to the plane", &[rect(6, 4, 100, 100)], &[rect(6, 4, 2, 2)]),
        ("huge extent does not overflow", &[rect(1, 1, u32::MAX, u32::MAX)], &[rect(1, 1, 7, 5)]),
        ("off-plane and empty rects dropped", &[rect(8, 0, 1, 1), rect(0, 0, 0, 3)], &[]),
        ("no rects", &[], &[]),
    ];
    for (name, dirty, applied) in cases {
        let handles = opened();
        let recorder = Recorder::install(&handles);
        let before = handles.readout.stats();
        let painted = 0x80C8_6432u32 as i32;
        present(&handles, &vec![painted; full], (W, H), 2, dirty);

        let mut want = vec![1; full];
        for r in *applied {
            for y in r.y..r.y + r.height {
                for x in r.x..r.x + r.width {
                    want[(y * W + x) as usize] = painted;
                }
            }
        }
        assert_eq!(snapshot(&handles.readout), want, "{name}: pixels");
        let bytes: u64 = applied.iter().map(|r| u64::from(r.width * r.height) * 4).sum();
        let stats = handles.readout.stats();
        assert_eq!(stats.bytes_copied - before.bytes_copied, bytes, "{name}: bytes copied");

        let events = recorder.take();
        if applied.is_empty() {
            assert!(events.is_empty(), "{name}: nothing changed, nothing to announce");
            assert_eq!(stats, before, "{name}");
            assert_eq!(handles.readout.presented_version(), Some(1), "{name}");
        } else {
            assert_eq!(stats.presented, before.presented + 1, "{name}");
            assert_eq!(
                events,
                [Event {
                    kind: UpdateKind::Dirty,
                    size: (W, H),
                    dirty: applied.to_vec(),
                    version: 2,
                    pixels: Some(want),
                }],
                "{name}"
            );
        }
    }
}

#[test]
fn opening_takes_the_whole_plane_whatever_the_dirty_list_says() {
    let handles = PlaneCompositor::build();
    let recorder = Recorder::install(&handles);
    let open = |size: (u32, u32), version, fill: i32| {
        let pixels = vec![fill; (size.0 * size.1) as usize];
        present(&handles, &pixels, size, version, &[rect(0, 0, 1, 1)]);
        assert_eq!(
            recorder.take().pop(),
            Some(Event {
                kind: UpdateKind::Open,
                size,
                dirty: vec![rect(0, 0, size.0, size.1)],
                version,
                pixels: Some(pixels),
            })
        );
    };
    let close = || handles.slot.lock().unwrap().close();

    close();
    assert!(recorder.take().is_empty(), "closing a closed plane is silent");
    open((W, H), 1, 7);
    close();
    assert_eq!(
        recorder.take(),
        [Event { kind: UpdateKind::Closed, size: (W, H), dirty: vec![], version: 1, pixels: None }]
    );
    assert_eq!(handles.readout.presented_version(), None);
    assert!(handles.readout.snapshot().is_none());
    assert!(handles.readout.with_presented(|_| ()).is_none());
    open((W, H), 2, 8);
    open((3, 2), 3, 9);

    let stats = handles.readout.stats();
    assert_eq!((stats.opened, stats.presented, stats.closed), (3, 0, 1));
    assert_eq!(stats.bytes_copied, u64::from(2 * W * H + 6) * 4);
}

#[test]
fn views_without_a_matching_buffer_are_ignored() {
    let handles = PlaneCompositor::build();
    for (len, size) in [(0, (0, 0)), (0, (0, 4)), (3, (2, 2)), (5, (2, 2))] {
        present(&handles, &vec![0; len], size, 1, &[]);
        assert_eq!(handles.readout.presented_version(), None, "{len} pixels for {size:?}");
    }
}

#[test]
fn copy_region_fills_exactly_the_requested_rows() {
    let handles = PlaneCompositor::build();
    let pixels: Vec<i32> = (0..(W * H) as i32).collect();
    present(&handles, &pixels, (W, H), 1, &[]);
    let copy = |r, len, stride| {
        let mut dst = vec![-1; len];
        let ok = handles.readout.copy_region(r, &mut dst, stride);
        (ok, dst)
    };

    assert_eq!(copy(rect(2, 1, 2, 2), 4, 2), (true, vec![10, 11, 18, 19]));
    assert_eq!(copy(rect(2, 1, 2, 2), 5, 3), (true, vec![10, 11, -1, 18, 19]));
    assert_eq!(copy(rect(0, 0, W, H), 48, 8), (true, pixels.clone()));
    for (name, r, len, stride) in [
        ("outside the plane", rect(7, 0, 2, 1), 2, 2),
        ("empty", rect(0, 0, 0, 1), 1, 1),
        ("stride shorter than a row", rect(0, 0, 2, 2), 4, 1),
        ("destination too short", rect(0, 0, 2, 2), 3, 2),
        ("overflowing stride", rect(0, 0, 2, 2), 4, usize::MAX),
    ] {
        assert_eq!(copy(r, len, stride), (false, vec![-1; len]), "{name}");
    }

    handles.slot.lock().unwrap().close();
    assert_eq!(copy(rect(0, 0, 1, 1), 1, 1), (false, vec![-1]), "closed");
}

#[test]
fn union_covers_both_rects() {
    for (a, b, want) in [
        (rect(1, 1, 1, 1), rect(4, 3, 2, 2), rect(1, 1, 5, 4)),
        (rect(0, 0, 8, 6), rect(2, 2, 1, 1), rect(0, 0, 8, 6)),
        (rect(0, 0, 0, 0), rect(2, 2, 1, 1), rect(2, 2, 1, 1)),
    ] {
        assert_eq!(a.union(b), want);
        assert_eq!(b.union(a), want);
    }
}
