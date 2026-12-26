//! Which image an animation shows at each tick.

/// Loop from the first image to the last.
pub const REPEATING: i32 = 1;
/// Run forwards, then backwards.
pub const ALTERNATING: i32 = 2;
/// Stop on the last image.
pub const ONCE: i32 = 3;

/// The play position of an image sequence.
#[derive(Clone, Debug)]
pub struct Sequence {
    holds: Vec<u32>,
    mode: i32,
    position: usize,
    backwards: bool,
    // Ticks the current image has been up.
    held: u32,
}

impl Sequence {
    /// A sequence of `count` images; `repeats[i]` is how many extra ticks image `i` stays up.
    pub fn new(count: usize, repeats: &[i32], mode: i32) -> Sequence {
        let hold = |i: usize| repeats.get(i).map_or(1, |r: &i32| (*r).max(0) as u32 + 1);
        Sequence { holds: (0..count.max(1)).map(hold).collect(), mode, position: 0, backwards: false, held: 0 }
    }

    pub fn position(&self) -> usize {
        self.position
    }

    pub fn mode(&self) -> i32 {
        self.mode
    }

    /// Change the play mode, going on from the current image.
    pub fn set_mode(&mut self, mode: i32) {
        self.mode = mode;
        self.backwards = false;
    }

    /// Jump to an image; false when there is no such image.
    pub fn set_position(&mut self, position: i32) -> bool {
        match usize::try_from(position) {
            Ok(p) if p < self.holds.len() => {
                self.position = p;
                self.held = 0;
                true
            }
            _ => false,
        }
    }

    /// Get ready to play; a finished one-shot sequence starts over.
    pub fn rewind_if_finished(&mut self) {
        if self.mode == ONCE && self.position + 1 == self.holds.len() {
            self.position = 0;
        }
        self.held = 0;
    }

    /// Let ticks pass. Once a one-shot sequence has shown its last image, the error is how
    /// many ticks were left over.
    pub fn advance(&mut self, ticks: u64) -> Result<(), u64> {
        for passed in 1..=ticks {
            self.held += 1;
            if self.held < self.holds[self.position] {
                continue;
            }
            if !self.step() {
                return Err(ticks - passed);
            }
            self.held = 0;
        }
        Ok(())
    }

    fn step(&mut self) -> bool {
        let last = self.holds.len() - 1;
        match self.mode {
            ONCE if self.position == last => return false,
            ALTERNATING if last > 0 => {
                if self.position == last {
                    self.backwards = true;
                } else if self.position == 0 {
                    self.backwards = false;
                }
                if self.backwards {
                    self.position -= 1;
                } else {
                    self.position += 1;
                }
            }
            _ => self.position = if self.position == last { 0 } else { self.position + 1 },
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(mut s: Sequence, ticks: usize) -> String {
        let mut out = String::new();
        for _ in 0..ticks {
            out.push_str(&s.position().to_string());
            if s.advance(1).is_err() {
                out.push('!');
                break;
            }
        }
        out
    }

    #[test]
    fn plays_each_mode_and_holds_repeated_images() {
        for (count, repeats, mode, want) in [
            (3, &[][..], REPEATING, "0120120"),
            (3, &[], ALTERNATING, "0121012"),
            (3, &[], ONCE, "012!"),
            (3, &[1, 0, 2], REPEATING, "0012220"),
            (3, &[1, 0, 2], ONCE, "001222!"),
            (1, &[], ALTERNATING, "0000000"),
            (2, &[], ALTERNATING, "0101010"),
        ] {
            assert_eq!(play(Sequence::new(count, repeats, mode), 7), want, "{count} {repeats:?} {mode}");
        }
    }

    #[test]
    fn late_ticks_never_skip_the_end_of_a_one_shot() {
        let mut s = Sequence::new(3, &[], ONCE);
        assert_eq!(s.advance(50), Err(47));
        assert_eq!(s.position(), 2);
        s.rewind_if_finished();
        assert_eq!(s.position(), 0);
    }

    #[test]
    fn positions_outside_the_sequence_are_refused() {
        let mut s = Sequence::new(3, &[], REPEATING);
        assert!(s.set_position(2) && !s.set_position(3) && !s.set_position(-1));
        assert_eq!(s.position(), 2);
    }
}
