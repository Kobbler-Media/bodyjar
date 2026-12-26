//! Reassembles the PES packets of one PID from a packet stream.

use crate::ts::{Packet, PesHeader, SourcePacket};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PesPacket {
    pub pid: u16,
    pub stream_id: u8,
    /// Presentation time on the clip's clock, 90 kHz.
    pub pts: Option<u64>,
    pub dts: Option<u64>,
    /// The elementary-stream bytes, without the PES header.
    pub data: Vec<u8>,
}

/// Collects the packets of one PID until each PES packet is complete.
pub struct PesAssembler {
    pid: u16,
    buffer: Vec<u8>,
    collecting: bool,
    continuity: Option<u8>,
}

impl PesAssembler {
    pub fn new(pid: u16) -> Self {
        Self {
            pid,
            buffer: Vec::new(),
            collecting: false,
            continuity: None,
        }
    }

    pub fn pid(&self) -> u16 {
        self.pid
    }

    /// Feed source packets of any PID.
    pub fn push(&mut self, source_packets: &[SourcePacket], sink: &mut dyn FnMut(PesPacket)) {
        for packet in source_packets.iter().map(Packet::new) {
            if packet.pid() == self.pid && packet.has_sync() {
                self.push_packet(packet, sink);
            }
        }
    }

    /// Deliver a packet of unstated length at a point where the stream ends.
    pub fn flush(&mut self, sink: &mut dyn FnMut(PesPacket)) {
        let stated = PesHeader::parse(&self.buffer).is_some_and(|h| h.total_len.is_some());
        if self.collecting && !stated {
            self.emit(sink);
        }
        self.reset();
    }

    /// Drop anything incomplete, for use after a jump in the stream.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.collecting = false;
        self.continuity = None;
    }

    fn push_packet(&mut self, packet: Packet<'_>, sink: &mut dyn FnMut(PesPacket)) {
        let Some(payload) = packet.payload() else {
            return;
        };
        let counter = packet.continuity();
        let previous = self.continuity.replace(counter);
        if previous == Some(counter) {
            return;
        }
        if packet.is_damaged() || previous.is_some_and(|c| (c + 1) & 0x0F != counter) {
            self.reset();
        }
        if packet.starts_unit() {
            self.flush(sink);
            self.collecting = !packet.is_damaged();
        }
        self.continuity = Some(counter);
        if !self.collecting {
            return;
        }
        self.buffer.extend_from_slice(payload);
        let total = PesHeader::parse(&self.buffer).and_then(|h| h.total_len);
        if total.is_some_and(|total| self.buffer.len() >= total) {
            self.buffer.truncate(total.unwrap_or_default());
            self.emit(sink);
        }
    }

    fn emit(&mut self, sink: &mut dyn FnMut(PesPacket)) {
        self.collecting = false;
        if let Some(header) = PesHeader::parse(&self.buffer) {
            if let Some(data) = self.buffer.get(header.data_start..) {
                sink(PesPacket {
                    pid: self.pid,
                    stream_id: header.stream_id,
                    pts: header.pts,
                    dts: header.dts,
                    data: data.to_vec(),
                });
            }
        }
        self.buffer.clear();
    }
}
