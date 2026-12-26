//! Switching between the camera angles of a multi-angle playlist.

use std::sync::Arc;

use crate::error::{Error, Result};
use crate::event::PlaybackEvent;
use crate::registers::Psr;

use super::{mark_order, open_clip, PlaylistReader};

/// An angle change waiting for the current clip to reach a switching point.
#[derive(Debug, Clone, Copy)]
pub(super) struct AngleChange {
    angle: u8,
    /// Clip time to continue from, or `None` to continue with the next item.
    resume: Option<u32>,
}

impl PlaylistReader {
    /// Zero-based.
    pub fn angle(&self) -> u8 {
        self.timeline.angle
    }

    /// Switch angle now, resuming from the access point at or before the
    /// current time. Decoders must be flushed.
    pub fn set_angle(&mut self, angle: u8) -> Result<()> {
        self.check_angle(angle)?;
        self.angle_change = None;
        self.clip.stop_at(None);
        if angle == self.angle() {
            return Ok(());
        }
        let time = self.segment().access_time(self.clip.position());
        self.load_angle(angle)?;
        self.clip = open_clip(&self.disc, &self.timeline, self.item)?;
        self.seek_to(self.item, self.segment().access_packet(time))?;
        Ok(())
    }

    /// Switch angle at the next point where the disc allows it without
    /// interrupting playback.
    pub fn set_angle_seamlessly(&mut self, angle: u8) -> Result<()> {
        self.check_angle(angle)?;
        let segment = self.segment();
        // Packets already loaded are committed to: taps have seen them.
        let from = self.clip.position() + self.clip.packets().len() as u32;
        let next = segment
            .clip
            .as_ref()
            .and_then(|clip| clip.next_angle_change(from))
            .filter(|entry| entry.packet < segment.end_packet);
        self.clip.stop_at(next.map(|entry| entry.packet));
        self.angle_change = Some(AngleChange {
            angle,
            resume: next.map(|entry| entry.time),
        });
        Ok(())
    }

    pub(super) fn finish_angle_change(&mut self) -> Result<()> {
        let Some(change) = self.angle_change.take() else {
            return Ok(());
        };
        self.load_angle(change.angle)?;
        match change.resume {
            Some(time) => {
                self.flush_taps();
                self.clip = open_clip(&self.disc, &self.timeline, self.item)?;
                self.clip.seek(self.segment().access_packet(time));
                Ok(())
            }
            None => self.finish_item(),
        }
    }

    /// A jump makes the switching point moot: change angle on the way.
    pub(super) fn settle_angle_change(&mut self) -> Result<()> {
        if let Some(change) = self.angle_change.take() {
            self.load_angle(change.angle)?;
            self.clip = open_clip(&self.disc, &self.timeline, self.item)?;
        }
        Ok(())
    }

    fn check_angle(&self, angle: u8) -> Result<()> {
        match angle < self.timeline.angle_count {
            true => Ok(()),
            false => Err(Error::out_of_range("angle", angle)),
        }
    }

    fn load_angle(&mut self, angle: u8) -> Result<()> {
        if angle == self.angle() {
            return Ok(());
        }
        self.timeline = Arc::new(self.disc.timeline(self.timeline.playlist, angle)?);
        // Clip sizes differ between angles, and mark positions with them.
        self.mark_order = mark_order(&self.timeline);
        self.registers.write(Psr::ANGLE, u32::from(angle) + 1);
        self.events.push_back(PlaybackEvent::AngleChanged { angle });
        Ok(())
    }
}
