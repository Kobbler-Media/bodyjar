//! Joining segments that were split over several PES packets.

use super::IgError;

const FIRST_IN_SEQUENCE: u8 = 0x80;
const LAST_IN_SEQUENCE: u8 = 0x40;

#[derive(Debug, Default)]
pub(crate) struct Joiner {
    open: Option<Fragments>,
}

#[derive(Debug)]
struct Fragments {
    kind: u8,
    pts: i64,
    /// Bytes that identify the segment, repeated in every fragment.
    key: Vec<u8>,
    body: Vec<u8>,
}

impl Joiner {
    /// Returns the complete body and its first PTS once the last fragment is
    /// in. `sequence_at` is where the body holds its sequence descriptor.
    pub fn join(
        &mut self,
        kind: u8,
        body: &[u8],
        pts: i64,
        sequence_at: usize,
    ) -> Result<Option<(Vec<u8>, i64)>, IgError> {
        let (head, data) = body.split_at_checked(sequence_at + 1).ok_or(IgError::Truncated)?;
        let sequence = head[sequence_at];
        if sequence & FIRST_IN_SEQUENCE != 0 {
            let key = head[..sequence_at].to_vec();
            self.open = Some(Fragments { kind, pts, key, body: body.to_vec() });
        } else {
            self.open
                .as_mut()
                .filter(|f| f.kind == kind && f.key == head[..sequence_at])
                .ok_or(IgError::OrphanFragment)?
                .body
                .extend_from_slice(data);
        }
        if sequence & LAST_IN_SEQUENCE == 0 {
            return Ok(None);
        }
        Ok(self.open.take().map(|f| (f.body, f.pts)))
    }
}
