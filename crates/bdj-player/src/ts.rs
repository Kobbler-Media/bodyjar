//! Transport-stream packet and PES header fields.

pub(crate) const SOURCE_PACKET: usize = 192;
pub(crate) const TS_PACKET: usize = 188;
const HEADER: usize = SOURCE_PACKET - TS_PACKET;
const NULL_PID: u16 = 0x1FFF;

/// As stored in `.m2ts` files: a 4-byte arrival-time header, then a TS packet.
pub(crate) type SourcePacket = [u8; SOURCE_PACKET];

/// The TS packet inside a source packet.
#[derive(Clone, Copy)]
pub(crate) struct Packet<'a>(&'a [u8]);

impl<'a> Packet<'a> {
    pub fn new(source_packet: &'a SourcePacket) -> Self {
        Self(&source_packet[HEADER..])
    }

    pub fn has_sync(self) -> bool {
        self.0[0] == 0x47
    }

    pub fn pid(self) -> u16 {
        u16::from_be_bytes([self.0[1] & 0x1F, self.0[2]])
    }

    pub fn is_damaged(self) -> bool {
        self.0[1] & 0x80 != 0
    }

    pub fn starts_unit(self) -> bool {
        self.0[1] & 0x40 != 0
    }

    pub fn continuity(self) -> u8 {
        self.0[3] & 0x0F
    }

    pub fn payload(self) -> Option<&'a [u8]> {
        if self.0[3] & 0x10 == 0 {
            return None;
        }
        let start = match self.0[3] & 0x20 {
            0 => 4,
            _ => 5 + usize::from(self.0[4]),
        };
        self.0.get(start..).filter(|p| !p.is_empty())
    }

    /// The 90 kHz base of the program clock reference.
    pub fn pcr(self) -> Option<u64> {
        let has_pcr = self.0[3] & 0x20 != 0 && self.0[4] >= 7 && self.0[5] & 0x10 != 0;
        has_pcr.then(|| {
            let high = u32::from_be_bytes([self.0[6], self.0[7], self.0[8], self.0[9]]);
            u64::from(high) << 1 | u64::from(self.0[10] >> 7)
        })
    }
}

/// Turn a packet into padding, keeping its place in the stream.
pub(crate) fn blank(source_packet: &mut SourcePacket) {
    let [high, low] = NULL_PID.to_be_bytes();
    source_packet[HEADER + 1] |= high;
    source_packet[HEADER + 2] = low;
}

pub(crate) struct PesHeader {
    pub stream_id: u8,
    /// Whole-packet size, when the header states one.
    pub total_len: Option<usize>,
    pub pts: Option<u64>,
    pub dts: Option<u64>,
    pub data_start: usize,
}

impl PesHeader {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let [0, 0, 1, stream_id, len_high, len_low, ..] = *data else {
            return None;
        };
        let len = usize::from(u16::from_be_bytes([len_high, len_low]));
        let mut header = PesHeader {
            stream_id,
            total_len: (len != 0).then_some(6 + len),
            pts: None,
            dts: None,
            data_start: 6,
        };
        // Program maps, padding and private stream 2 have no optional header.
        if !matches!(stream_id, 0xBC | 0xBE | 0xBF | 0xF0..=0xF2 | 0xF8 | 0xFF) {
            let flags = *data.get(7)?;
            header.data_start = 9 + usize::from(*data.get(8)?);
            if flags & 0x80 != 0 {
                header.pts = data.get(9..14).map(timestamp);
            }
            if flags & 0xC0 == 0xC0 {
                header.dts = data.get(14..19).map(timestamp);
            }
        }
        Some(header)
    }
}

fn timestamp(b: &[u8]) -> u64 {
    let b = |i: usize| u64::from(b[i]);
    (b(0) & 0x0E) << 29 | b(1) << 22 | (b(2) & 0xFE) << 14 | b(3) << 7 | b(4) >> 1
}
