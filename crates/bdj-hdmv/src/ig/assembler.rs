//! Segment framing, fragment joining and display-set assembly.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::fragments::Joiner;
use super::reader::Reader;
use super::{Composition, CompositionState, IgError, IgObject, Palette};

const PALETTE: u8 = 0x14;
const OBJECT: u8 = 0x15;
const INTERACTIVE_COMPOSITION: u8 = 0x18;
const END: u8 = 0x80;

/// Everything needed to show one interactive composition.
#[derive(Clone, Debug)]
pub struct DisplaySet {
    /// PTS of the composition segment.
    pub pts: i64,
    pub composition: Composition,
    pub palettes: BTreeMap<u8, Palette>,
    pub objects: BTreeMap<u16, Arc<IgObject>>,
}

#[derive(Debug, Default)]
pub struct Decoded {
    pub sets: Vec<DisplaySet>,
    /// Segments that were skipped.
    pub errors: Vec<IgError>,
}

/// Turns the PES payloads of one IG stream into display sets.
#[derive(Debug, Default)]
pub struct Assembler {
    current: Option<(i64, Composition)>,
    palettes: BTreeMap<u8, Palette>,
    objects: BTreeMap<u16, Arc<IgObject>>,
    joiner: Joiner,
}

/// Splits a PES payload into `(type, body)` segments.
pub(crate) fn segments(payload: &[u8]) -> impl Iterator<Item = Result<(u8, &[u8]), IgError>> {
    let mut rest = payload;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut r = Reader::new(rest);
        let segment = r.u8().and_then(|kind| {
            let len = r.u16()?;
            Ok((kind, r.take(len.into())?))
        });
        rest = if segment.is_ok() { r.rest() } else { &[] };
        Some(segment)
    })
}

impl Assembler {
    /// Feeds one PES payload: normally one segment, though several are fine.
    pub fn push(&mut self, payload: &[u8], pts: i64) -> Decoded {
        let mut out = Decoded::default();
        for segment in segments(payload) {
            match segment.and_then(|(kind, body)| self.segment(kind, body, pts)) {
                Ok(Some(set)) => out.sets.push(set),
                Ok(None) => {}
                Err(e) => out.errors.push(e),
            }
        }
        out
    }

    fn segment(&mut self, kind: u8, body: &[u8], pts: i64) -> Result<Option<DisplaySet>, IgError> {
        match kind {
            PALETTE => self.palette(body)?,
            OBJECT => {
                if let Some((body, _)) = self.joiner.join(kind, body, pts, IgObject::SEQUENCE_AT)? {
                    self.object(&body)?;
                }
            }
            INTERACTIVE_COMPOSITION => {
                if let Some((body, pts)) = self.joiner.join(kind, body, pts, Composition::SEQUENCE_AT)? {
                    self.composition(&body, pts)?;
                }
            }
            END => return Ok(self.finish()),
            other => return Err(IgError::UnknownSegment(other)),
        }
        Ok(None)
    }

    fn composition(&mut self, body: &[u8], pts: i64) -> Result<(), IgError> {
        self.current = None;
        let composition = Composition::parse(body)?;
        if composition.state == CompositionState::EpochStart {
            self.palettes.clear();
            self.objects.clear();
        }
        self.current = Some((pts, composition));
        Ok(())
    }

    /// Segments without a composition belong to a display set joined midway,
    /// which cannot be shown.
    fn palette(&mut self, body: &[u8]) -> Result<(), IgError> {
        let Some((_, composition)) = &self.current else { return Ok(()) };
        let id = *body.first().ok_or(IgError::Truncated)?;
        let is_update = composition.state == CompositionState::Normal;
        let base = self.palettes.get(&id).filter(|_| is_update);
        let palette = Palette::parse(body, base)?;
        self.palettes.insert(id, palette);
        Ok(())
    }

    fn object(&mut self, body: &[u8]) -> Result<(), IgError> {
        if self.current.is_none() {
            return Ok(());
        }
        let object = IgObject::parse(body)?;
        // Keeping the old allocation for a repeat lets the renderer see that
        // nothing changed.
        if self.objects.get(&object.id).is_none_or(|old| **old != object) {
            self.objects.insert(object.id, Arc::new(object));
        }
        Ok(())
    }

    fn finish(&mut self) -> Option<DisplaySet> {
        let (pts, composition) = self.current.take()?;
        Some(DisplaySet {
            pts,
            composition,
            palettes: self.palettes.clone(),
            objects: self.objects.clone(),
        })
    }
}
