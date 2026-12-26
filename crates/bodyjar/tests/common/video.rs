//! Pictures by their timestamps, shown at the speed of the clock.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const VIDEO_PID: u16 = 0x1011;
/// What a player keeps ready, in 90 kHz.
const BUFFER: i64 = 45_000;

struct Stretch {
    /// Timestamps read but not yet shown.
    pictures: VecDeque<i64>,
    /// When the first picture came up, and its timestamp.
    started: Option<(Instant, i64)>,
    first_data: Option<Instant>,
}

pub struct Video {
    delay: Duration,
    stretches: VecDeque<Stretch>,
    showing: Option<i64>,
    /// Stopped by the user, or starved by the network.
    pub frozen: Option<Instant>,
}

impl Video {
    pub fn new(delay: Duration) -> Self {
        Self { delay, stretches: VecDeque::new(), showing: None, frozen: None }
    }

    /// New timestamps follow what is buffered.
    pub fn begin(&mut self) {
        self.stretches.push_back(Stretch {
            pictures: VecDeque::new(),
            started: None,
            first_data: None,
        });
    }

    pub fn flush(&mut self) {
        self.stretches.clear();
        self.showing = None;
        self.begin();
    }

    pub fn feed(&mut self, data: &[u8]) {
        if self.stretches.is_empty() {
            self.begin();
        }
        let Some(stretch) = self.stretches.back_mut() else { return };
        stretch.first_data.get_or_insert_with(Instant::now);
        let pictures = &mut stretch.pictures;
        pictures.extend(data.as_chunks().0.iter().filter_map(video_pts));
        pictures.make_contiguous().sort_unstable();
    }

    pub fn wants_data(&self) -> bool {
        let Some(last) = self.stretches.back() else { return true };
        let ends = last.pictures.front().zip(last.pictures.back());
        self.stretches.len() < 3 && ends.is_none_or(|(first, last)| last - first < BUFFER)
    }

    pub fn is_drained(&self) -> bool {
        self.stretches.iter().all(|s| s.pictures.is_empty())
    }

    pub fn freeze(&mut self) {
        self.frozen = Some(Instant::now());
    }

    pub fn thaw(&mut self) {
        let Some(since) = self.frozen.take() else { return };
        for (started, _) in self.stretches.iter_mut().filter_map(|s| s.started.as_mut()) {
            *started += since.elapsed();
        }
    }

    /// The timestamp of the picture that is up at `now`.
    pub fn on_screen(&mut self, now: Instant) -> Option<i64> {
        if self.frozen.is_some() {
            return self.showing;
        }
        // The next stretch starts when the last picture of this one has been up for a frame.
        while self.stretches.len() > 1 && self.stretches[0].pictures.is_empty() {
            self.stretches.pop_front();
        }
        let Some(stretch) = self.stretches.front_mut() else { return self.showing };
        if stretch.started.is_none() && stretch.first_data.is_some_and(|at| now >= at + self.delay) {
            stretch.started = stretch.pictures.front().map(|&pts| (now, pts));
        }
        if let Some((started, base)) = stretch.started {
            let shown = base + (now - started).as_micros() as i64 * 9 / 100;
            while stretch.pictures.front().is_some_and(|pts| *pts <= shown) {
                self.showing = stretch.pictures.pop_front();
            }
        }
        self.showing
    }
}

/// The timestamp of a picture that starts in this source packet.
fn video_pts(packet: &[u8; 192]) -> Option<i64> {
    let ts = &packet[4..];
    let pid = u16::from_be_bytes([ts[1] & 0x1f, ts[2]]);
    if pid != VIDEO_PID || ts[1] & 0x40 == 0 {
        return None;
    }
    let adaptation = if ts[3] & 0x20 != 0 { 1 + usize::from(ts[4]) } else { 0 };
    let pes = ts.get(4 + adaptation..)?;
    if !pes.starts_with(&[0, 0, 1]) || pes.get(7)? & 0x80 == 0 {
        return None;
    }
    let [a, b, c, d, e] = pes.get(9..14)?.first_chunk().copied()?.map(i64::from);
    Some((a >> 1 & 7) << 30 | b << 22 | (c >> 1) << 15 | d << 7 | e >> 1)
}
