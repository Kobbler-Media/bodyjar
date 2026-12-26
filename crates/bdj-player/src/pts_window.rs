//! Trims a clip's streams to a play item's in and out times. Clips are entered and left at
//! random-access points, so packets of access units outside the play item are blanked in place.
//! Byte
//! positions stay valid and decoders never see them.

use crate::ts::{blank, Packet, PesHeader, SourcePacket};

/// One continuous second at 90 kHz; a larger PCR step is a clock change.
const MAX_PCR_STEP: u64 = 90_000;

pub(crate) struct PtsWindow {
    streams: Vec<Stream>,
    in_pts: u64,
    out_pts: u64,
    pcr_pid: u16,
    last_pcr: Option<u64>,
    past_out: bool,
    clock_pid: Option<u16>,
    latest: Option<u64>,
}

struct Stream {
    pid: u16,
    open: bool,
}

impl Stream {
    /// Graphics take effect at their PTS, so one due exactly at the out time
    /// would never be seen; audio and video units there still belong.
    fn is_graphics(&self) -> bool {
        matches!(self.pid, 0x1200..=0x121F | 0x1400..=0x141F)
    }
}

impl PtsWindow {
    /// `pids` are the streams to trim; the first is the one that reports time.
    /// Times are 90 kHz.
    pub fn new(
        pids: impl IntoIterator<Item = u16>,
        in_pts: u64,
        out_pts: u64,
        pcr_pid: u16,
    ) -> Self {
        let streams: Vec<_> = pids
            .into_iter()
            .map(|pid| Stream { pid, open: false })
            .collect();
        Self {
            clock_pid: streams.first().map(|s| s.pid),
            streams,
            in_pts,
            out_pts,
            pcr_pid,
            last_pcr: None,
            past_out: false,
            latest: None,
        }
    }

    /// Forget stream state after a jump within the clip.
    pub fn reset(&mut self) {
        for stream in &mut self.streams {
            stream.open = false;
        }
        self.last_pcr = None;
        self.past_out = false;
        self.latest = None;
    }

    /// Whether the clock has run past the out time, so that nothing left in
    /// the clip can be presented.
    pub fn past_out(&self) -> bool {
        self.past_out
    }

    /// The highest in-window PTS of the primary stream so far.
    pub fn latest_pts(&self) -> Option<u64> {
        self.latest
    }

    pub fn apply(&mut self, source_packet: &mut SourcePacket) {
        let packet = Packet::new(source_packet);
        let pid = packet.pid();
        if pid == self.pcr_pid {
            self.watch_clock(packet);
        }
        let Some(stream) = self.streams.iter_mut().find(|s| s.pid == pid) else {
            return;
        };
        if packet.starts_unit() && !packet.is_damaged() {
            let header = packet.payload().and_then(PesHeader::parse);
            if let Some(pts) = header.and_then(|h| h.pts) {
                let before_out = pts < self.out_pts || pts == self.out_pts && !stream.is_graphics();
                // Graphics may legally reach back before the in time once
                // their stream has begun, so only opening checks it.
                stream.open = before_out && (stream.open || pts >= self.in_pts);
                if stream.open && self.clock_pid == Some(pid) {
                    self.latest = self.latest.max(Some(pts));
                }
            }
        }
        if !stream.open {
            blank(source_packet);
        }
    }

    fn watch_clock(&mut self, packet: Packet<'_>) {
        let Some(pcr) = packet.pcr() else {
            return;
        };
        if let Some(last) = self.last_pcr {
            self.past_out |=
                last <= self.out_pts && pcr > self.out_pts && pcr - last <= MAX_PCR_STEP;
        }
        self.last_pcr = Some(pcr);
    }
}
