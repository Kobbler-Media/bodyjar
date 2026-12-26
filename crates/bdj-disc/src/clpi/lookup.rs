//! Time and packet lookups over a clip's EP map.

use super::{ClpiClip, EpEntry, StcSequence};

impl ClpiClip {
    /// The latest access point at or before `time` (45 kHz) on clock
    /// `stc_id`, or the start of that clock's packets when there is none.
    pub fn packet_at_or_before(&self, time: u32, stc_id: u8) -> u32 {
        let entries = self.stc_entries(stc_id);
        match entries.partition_point(|e| e.time <= time) {
            0 => self.stc_packets(stc_id).0,
            n => entries[n - 1].packet,
        }
    }

    /// The first access point after `time` on clock `stc_id`, or the end of
    /// that clock's packets when there is none.
    pub fn packet_after(&self, time: u32, stc_id: u8) -> u32 {
        let entries = self.stc_entries(stc_id);
        match entries.get(entries.partition_point(|e| e.time <= time)) {
            Some(entry) => entry.packet,
            None => self.stc_packets(stc_id).1,
        }
    }

    /// The latest access point at or before source packet `packet`.
    pub fn access_point(&self, packet: u32) -> Option<EpEntry> {
        let entries = self.entries();
        let n = entries.partition_point(|e| e.packet <= packet);
        n.checked_sub(1).map(|i| entries[i])
    }

    /// The first access point at or after `packet` where angles may switch.
    pub fn next_angle_change(&self, packet: u32) -> Option<EpEntry> {
        let entries = self.entries();
        let from = entries.partition_point(|e| e.packet < packet);
        entries[from..].iter().find(|e| e.angle_change).copied()
    }

    /// The STC sequence a playlist refers to as `stc_id`.
    pub fn stc_sequence(&self, stc_id: u8) -> Option<&StcSequence> {
        self.sequences.iter().find_map(|atc| {
            let index = stc_id.checked_sub(atc.offset_stc_id)?;
            atc.stc_sequences.get(usize::from(index))
        })
    }

    /// A clip normally indexes only its primary video stream; when it lists
    /// more, the first is the one navigation follows.
    fn entries(&self) -> &[EpEntry] {
        self.ep_maps.first().map_or(&[], |map| &map.entries)
    }

    fn stc_packets(&self, stc_id: u8) -> (u32, u32) {
        let start = self.stc_sequence(stc_id).map_or(0, |s| s.spn_stc_start);
        let end = self
            .sequences
            .iter()
            .flat_map(|atc| &atc.stc_sequences)
            .map(|s| s.spn_stc_start)
            .filter(|&packet| packet > start)
            .min()
            .unwrap_or(self.clip_info.num_source_packets);
        (start, end)
    }

    fn stc_entries(&self, stc_id: u8) -> &[EpEntry] {
        let entries = self.entries();
        let (start, end) = self.stc_packets(stc_id);
        let from = entries.partition_point(|e| e.packet < start);
        let to = entries.partition_point(|e| e.packet < end).max(from);
        &entries[from..to]
    }
}
