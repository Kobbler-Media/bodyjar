//! Reading the stream, with what happens in it.

use std::time::Duration;

use bdj_player::{ReadOutcome, Still};

use super::{Core, TitleKind};
use crate::error::{Error, Result};
use crate::event::Event;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Data(usize),
    /// Something happened; there may be more to read.
    Event,
    /// Nothing to read until something else happens.
    Waiting,
}

impl Core {
    /// Reads up to the next event, which it leaves in the queue.
    pub fn step(&mut self, buf: &mut [u8]) -> Result<Step> {
        if self.closed {
            return Err(Error::Closed);
        }
        if self.kind == TitleKind::Bdj && (self.reader.is_none() || self.prepared) {
            self.tell(Event::Idle { prepared: self.reader.is_some() });
            return Ok(Step::Waiting);
        }
        let reader = self.reader.as_mut().ok_or(Error::NothingPlaying)?;
        let step = match reader.read(buf) {
            Ok(ReadOutcome::Data(n)) => Step::Data(n),
            Ok(ReadOutcome::Event(event)) => {
                self.on_reader_event(event);
                Step::Event
            }
            Ok(ReadOutcome::Still(still)) => self.hold(still)?,
            Ok(ReadOutcome::End) => {
                self.end();
                Step::Waiting
            }
            Err(bdj_player::Error::Encrypted) => {
                self.tell(Event::Encrypted);
                return Err(bdj_player::Error::Encrypted.into());
            }
            Err(e) => return Err(e.into()),
        };
        if let Some(pts) = self.reader.as_ref().and_then(|r| r.latest_pts()) {
            self.clock.read_to(pts as i64);
        }
        self.collect_graphics();
        self.publish_writes();
        self.tick();
        Ok(step)
    }

    fn hold(&mut self, still: Still) -> Result<Step> {
        self.clock.read_out(self.now());
        let seconds = match still {
            Still::For(time) if !self.announced && time > Duration::ZERO => {
                // Nobody would hear that this is a still.
                self.jump(|r| r.skip_still().map(drop))?;
                return Ok(Step::Event);
            }
            Still::For(time) => time.as_secs() as u32,
            Still::Forever | Still::None => 0,
        };
        self.tell(Event::StillTime(seconds));
        Ok(Step::Waiting)
    }

    /// Moves on from a timed still. The disc's own menus end the others.
    pub fn skip_still(&mut self) -> Result<bool> {
        let Some(reader) = &mut self.reader else { return Ok(false) };
        if !matches!(reader.read(&mut []), Ok(ReadOutcome::Still(Still::For(_)))) {
            return Ok(false);
        }
        reader.skip_still()?;
        self.settle_reader();
        Ok(true)
    }

    fn end(&mut self) {
        self.tell(Event::EndOfTitle);
        if std::mem::replace(&mut self.ended, true) {
            return;
        }
        self.clock.read_out(self.now());
        if self.kind == TitleKind::Hdmv {
            if let Some(hdmv) = &mut self.hdmv {
                hdmv.on_playlist_end();
            }
            self.run_hdmv();
        }
    }
}
