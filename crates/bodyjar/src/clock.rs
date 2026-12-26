//! What is on screen now.
//!
//! The reader runs ahead of the screen by whatever the host buffers. Each
//! stretch of the stream with its own timestamps is an epoch; the host's
//! position reports decide which one is showing. Hosts that never report are
//! taken to show what was read last.

use std::collections::VecDeque;

use bdj_player::{PesPacket, Segment, Ticks};

const SECOND: i64 = 90_000;
/// How far reports may stray outside an epoch: audio and video start apart.
const SLACK: i64 = SECOND;
/// Timestamps wobble this much without playback having jumped back.
const JITTER: i64 = SECOND / 10;
/// Reports standing still this long after the last data mean the last picture
/// is up.
const SETTLED: i64 = SECOND / 5;
/// The same for a host that has not reported anything from this epoch.
const SILENT: i64 = SECOND;
/// The last picture's timestamp lies up to a frame before the out time.
const LAST_FRAME: i64 = SECOND / 20;

/// Something to do when its place in the stream comes on screen.
#[derive(Debug)]
pub(crate) enum Cue {
    Menu(PesPacket),
    Subtitle(PesPacket),
    Mark { index: u32, pts: i64 },
}

#[derive(Debug)]
pub(crate) struct Epoch {
    pub item: usize,
    in_time: u32,
    out_time: u32,
    title_time: Ticks,
    /// Clip time where playback enters.
    landing: u32,
    /// Whether decoding started afresh here.
    pub reset: bool,
    pub cues: VecDeque<Cue>,
}

impl Epoch {
    pub fn new(item: usize, segment: &Segment, landing: u32, reset: bool) -> Self {
        Self {
            item,
            in_time: segment.in_time,
            out_time: segment.out_time,
            title_time: segment.title_time,
            landing,
            reset,
            cues: VecDeque::new(),
        }
    }

    pub fn out_pts(&self) -> i64 {
        2 * i64::from(self.out_time)
    }

    fn landing_pts(&self) -> i64 {
        2 * i64::from(self.landing)
    }
}

#[derive(Debug, Default)]
pub(crate) struct ScreenClock {
    /// The front one is on screen.
    epochs: VecDeque<Epoch>,
    host_driven: bool,
    reported: Option<i64>,
    /// When the picture, or the amount of data, last changed.
    progress_at: i64,
    /// The latest PTS read from the last epoch.
    read_to: i64,
    /// The last epoch was read to its end.
    read_out: bool,
    pub paused: bool,
}

impl ScreenClock {
    /// Expect position reports before the first one arrives.
    pub fn expect_reports(&mut self) {
        self.host_driven = true;
    }

    pub fn is_host_driven(&self) -> bool {
        self.host_driven
    }

    /// Reading moved on to a new epoch.
    pub fn begin(&mut self, epoch: Epoch, now: i64) {
        self.read_to = epoch.landing_pts();
        self.read_out = false;
        if self.epochs.is_empty() {
            self.reported = None;
            self.progress_at = now;
        }
        self.epochs.push_back(epoch);
    }

    /// Playback jumped: what was read but not shown never will be.
    pub fn flush(&mut self) {
        self.epochs.clear();
        self.reported = None;
        self.read_out = false;
    }

    /// Whether the screen is behind the epoch being read.
    fn lags(&self) -> bool {
        self.epochs.len() > 1
    }

    /// Whether the current epoch is over without the host saying so.
    pub fn is_behind(&self, now: i64) -> bool {
        self.lags() && (!self.host_driven || self.is_settled(now, SILENT))
    }

    /// Whether everything was read and the picture stands still.
    fn is_settled(&self, now: i64, patience: i64) -> bool {
        self.read_out && !self.paused && now - self.progress_at >= patience
    }

    pub fn current(&self) -> Option<&Epoch> {
        self.epochs.front()
    }

    pub fn current_mut(&mut self) -> Option<&mut Epoch> {
        self.epochs.front_mut()
    }

    /// The epoch being read.
    pub fn reading_mut(&mut self) -> Option<&mut Epoch> {
        self.epochs.back_mut()
    }

    /// Drops cues of a playlist that is over but still on screen.
    pub fn forget_cues(&mut self) {
        for epoch in &mut self.epochs {
            epoch.cues.clear();
        }
    }

    pub fn leave_current(&mut self) {
        self.epochs.pop_front();
        self.reported = None;
    }

    pub fn read_to(&mut self, pts: i64) {
        self.read_to = self.read_to.max(pts);
    }

    pub fn read_out(&mut self, now: i64) {
        if !self.read_out {
            self.read_out = true;
            self.progress_at = now;
        }
    }

    /// Takes the PTS on screen. Returns how many epochs it leaves behind;
    /// after leaving those, report it again.
    pub fn report(&mut self, pts: i64, now: i64) -> usize {
        self.host_driven = true;
        let fits = |i: usize| self.fits(i, pts);
        let jumped_back = self.reported.is_some_and(|last| pts + JITTER < last);
        let later = (1..self.epochs.len()).find(|&i| fits(i));
        match later {
            Some(ahead) if jumped_back || !fits(0) || pts >= self.epochs[0].out_pts() => {
                return ahead;
            }
            _ if self.epochs.is_empty() || !fits(0) => return 0,
            _ => {}
        }
        if self.reported.replace(pts) != Some(pts) {
            self.progress_at = now;
        }
        0
    }

    fn fits(&self, i: usize, pts: i64) -> bool {
        let epoch = &self.epochs[i];
        // Beyond what was read, a report can only be left from before a jump.
        let end = if i + 1 == self.epochs.len() { self.read_to } else { epoch.out_pts() };
        (epoch.landing_pts() - SLACK..=end + SLACK).contains(&pts)
    }

    /// The PTS on screen, on the current epoch's own clock.
    pub fn pts(&self, now: i64) -> Option<i64> {
        let epoch = self.epochs.front()?;
        let out = epoch.out_pts();
        let patience = if self.reported.is_some() { SETTLED } else { SILENT };
        if self.read_out && !self.lags() && (!self.host_driven || self.is_settled(now, patience)) {
            return Some(out);
        }
        let shown = if self.host_driven { self.reported } else { Some(self.read_to) };
        Some(shown.unwrap_or(epoch.landing_pts()).min(out))
    }

    /// Whether everything that was read has been shown.
    pub fn is_done(&self, now: i64) -> bool {
        let Some(epoch) = self.epochs.front() else { return true };
        let shown = self.pts(now).unwrap_or(0);
        self.read_out && !self.lags() && shown + LAST_FRAME >= epoch.out_pts()
    }

    /// Time since the start of the playlist.
    pub fn title_time(&self, now: i64) -> Option<Ticks> {
        let epoch = self.epochs.front()?;
        let clip_time = Ticks((self.pts(now)?.max(0) / 2) as u64);
        Some(epoch.title_time + (clip_time - Ticks::from(epoch.in_time)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn epoch(item: usize, seconds: std::ops::Range<u32>) -> Epoch {
        let (in_time, out_time) = (seconds.start * 45_000, seconds.end * 45_000);
        let title_time = Ticks(item as u64 * 1_000_000);
        Epoch { item, in_time, out_time, title_time, landing: in_time, reset: true, cues: VecDeque::new() }
    }

    fn at(seconds: f64) -> i64 {
        (seconds * SECOND as f64) as i64
    }

    fn item_after(clock: &mut ScreenClock, pts: f64, now: f64) -> usize {
        for _ in 0..clock.report(at(pts), at(now)) {
            clock.leave_current();
        }
        clock.report(at(pts), at(now));
        clock.current().unwrap().item
    }

    #[test]
    fn without_reports_the_reader_is_the_clock() {
        let mut clock = ScreenClock::default();
        clock.begin(epoch(0, 10..20), 0);
        assert_eq!(clock.pts(0), Some(at(10.0)));
        clock.read_to(at(12.5));
        assert_eq!(clock.pts(0), Some(at(12.5)));
        assert_eq!(clock.title_time(0), Some(Ticks(112_500)));
        clock.read_out(0);
        assert!(clock.is_done(0));
    }

    #[test]
    fn nothing_moves_until_the_host_shows_something() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        clock.begin(epoch(0, 10..20), 0);
        clock.read_to(at(15.0));
        assert_eq!(clock.pts(at(60.0)), Some(at(10.0)), "video starts late");
        clock.report(at(11.0), at(60.0));
        assert_eq!(clock.pts(at(90.0)), Some(at(11.0)), "and then stalls");
    }

    #[test]
    fn reports_move_through_items_even_when_their_clocks_overlap() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        clock.begin(epoch(0, 0..10), 0);
        clock.read_to(at(10.0));
        clock.begin(epoch(1, 0..10), 0);
        clock.read_to(at(2.0));
        assert_eq!(item_after(&mut clock, 0.5, 1.0), 0);
        assert_eq!(item_after(&mut clock, 9.9, 2.0), 0);
        assert_eq!(item_after(&mut clock, 9.87, 2.1), 0, "a B-frame's worth of jitter");
        assert_eq!(item_after(&mut clock, 0.1, 3.0), 1);
        assert_eq!(clock.pts(at(3.0)), Some(at(0.1)));
        assert_eq!(clock.title_time(at(3.0)), Some(Ticks(1_004_500)));
    }

    #[test]
    fn reports_from_before_a_jump_are_ignored() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        for (landing, stale) in [(10, 60.0), (60, 10.0)] {
            clock.flush();
            let mut target = epoch(0, 0..100);
            target.landing = landing * 45_000;
            clock.begin(target, 0);
            clock.report(at(stale), 0);
            assert_eq!(clock.pts(0), Some(at(landing.into())), "{stale} after a jump to {landing}");
        }
    }

    #[test]
    fn an_item_ends_where_the_next_one_starts() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        clock.begin(epoch(0, 0..10), 0);
        clock.read_to(at(10.0));
        clock.begin(epoch(1, 10..11), 0);
        assert_eq!(item_after(&mut clock, 9.99, 1.0), 0);
        assert_eq!(item_after(&mut clock, 10.0, 1.1), 1, "with no time between them");
    }

    #[test]
    fn a_picture_that_stays_up_in_an_earlier_item_ends_the_later_ones_too() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        for item in 0..3 {
            clock.begin(epoch(item, 0..10), 0);
        }
        clock.report(at(5.0), at(5.0));
        assert!(!clock.is_behind(at(60.0)), "there is more to read");
        clock.read_out(at(5.0));
        assert!(!clock.is_behind(at(5.9)));
        clock.paused = true;
        assert!(!clock.is_behind(at(7.0)));
        clock.paused = false;
        while clock.is_behind(at(7.0)) {
            clock.leave_current();
        }
        assert_eq!(clock.current().unwrap().item, 2);
        assert!(clock.is_done(at(7.0)));
    }

    #[test]
    fn the_end_comes_when_the_last_picture_stays_up() {
        let mut clock = ScreenClock::default();
        clock.expect_reports();
        clock.begin(epoch(0, 0..10), 0);
        clock.read_to(at(9.96));
        clock.report(at(8.0), at(8.0));
        clock.read_out(at(8.0));
        assert!(!clock.is_done(at(8.1)));
        clock.report(at(9.9), at(9.9));
        assert!(!clock.is_done(at(9.95)));
        clock.paused = true;
        assert!(!clock.is_done(at(11.0)), "a paused picture is not the last one");
        clock.paused = false;
        assert!(clock.is_done(at(11.0)));
        assert_eq!(clock.pts(at(11.0)), Some(at(10.0)));
    }
}
