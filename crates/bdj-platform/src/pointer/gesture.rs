//! From finger movements to what they mean.

use super::steer::Key;
use super::Kind;

type Point = (i32, i32);

/// How far a finger may wander and still tap, in plane pixels.
const SLOP: i32 = 40;
/// How far it goes per step of a list.
const STEP: i32 = 120;
/// How close to the left edge a back swipe starts.
const MARGIN: i32 = 40;
/// How long a finger rests for a long press, in milliseconds.
const LONG: u64 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Tap(Point),
    Popup,
    Back,
    /// Move the highlight.
    Scroll(Key),
}

#[derive(Clone, Copy, Debug, Default)]
enum State {
    #[default]
    Idle,
    /// A finger is down and may still tap.
    Down { from: Point, since: u64 },
    /// It moves along an axis; the point is where the last step was taken.
    Swipe { from: Point, vertical: bool, steps: u32 },
    /// The gesture is over, the finger still down.
    Spent,
}

#[derive(Debug, Default)]
pub struct Gestures {
    state: State,
}

impl Gestures {
    /// Takes an event with its time in milliseconds.
    pub fn feed(&mut self, kind: Kind, at: Point, now: u64) -> Vec<Act> {
        match kind {
            Kind::Down => self.state = State::Down { from: at, since: now },
            Kind::Move => return self.drag(at),
            Kind::Up => return self.lift(at),
            Kind::Cancel => self.state = State::Idle,
            Kind::SecondDown => {
                if let State::Down { .. } = std::mem::replace(&mut self.state, State::Spent) {
                    return vec![Act::Popup];
                }
            }
            Kind::Tap => return vec![Act::Tap(at)],
            Kind::Popup => return vec![Act::Popup],
            Kind::Back => return vec![Act::Back],
        }
        Vec::new()
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.state, State::Idle)
    }

    /// When a resting finger becomes a long press.
    pub fn due(&self) -> Option<u64> {
        match self.state {
            State::Down { since, .. } => Some(since + LONG),
            _ => None,
        }
    }

    /// The long press, if a finger has rested long enough by `now`.
    pub fn tick(&mut self, now: u64) -> Option<Act> {
        self.due().filter(|due| now >= *due)?;
        self.state = State::Spent;
        Some(Act::Popup)
    }

    fn drag(&mut self, at: Point) -> Vec<Act> {
        if let State::Down { from, .. } = self.state {
            let (dx, dy) = (at.0 - from.0, at.1 - from.1);
            if dx.abs().max(dy.abs()) <= SLOP {
                return Vec::new();
            }
            let vertical = dy.abs() > dx.abs();
            if !vertical && dx > 0 && from.0 < MARGIN {
                self.state = State::Spent;
                return vec![Act::Back];
            }
            self.state = State::Swipe { from, vertical, steps: 0 };
        }
        let mut acts = Vec::new();
        while let State::Swipe { from, vertical, steps } = self.state {
            let moved = if vertical { at.1 - from.1 } else { at.0 - from.0 };
            if moved.abs() < STEP {
                break;
            }
            acts.push(Act::Scroll(against(moved, vertical)));
            let by = STEP * moved.signum();
            let from = if vertical { (from.0, from.1 + by) } else { (from.0 + by, from.1) };
            self.state = State::Swipe { from, vertical, steps: steps + 1 };
        }
        acts
    }

    fn lift(&mut self, at: Point) -> Vec<Act> {
        let mut acts = self.drag(at);
        match std::mem::take(&mut self.state) {
            State::Down { from, .. } => acts.push(Act::Tap(from)),
            // A short flick is one step.
            State::Swipe { from, vertical, steps: 0 } => {
                let moved = if vertical { at.1 - from.1 } else { at.0 - from.0 };
                if moved.abs() > SLOP {
                    acts.push(Act::Scroll(against(moved, vertical)));
                }
            }
            _ => {}
        }
        acts
    }
}

/// The content follows the finger, so the highlight goes the other way.
fn against(moved: i32, vertical: bool) -> Key {
    match (vertical, moved < 0) {
        (true, true) => Key::Down,
        (true, false) => Key::Up,
        (false, true) => Key::Right,
        (false, false) => Key::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gestures_become_acts() {
        use Kind::*;
        let (up, down) = (Act::Scroll(Key::Up), Act::Scroll(Key::Down));
        let (left, right) = (Act::Scroll(Key::Left), Act::Scroll(Key::Right));
        type Case<'a> = (&'a str, &'a [(Kind, Point)], &'a [Act]);
        let cases: &[Case] = &[
            ("tap", &[(Down, (500, 500)), (Move, (510, 505)), (Up, (512, 506))], &[Act::Tap((500, 500))]),
            ("ready-made", &[(Tap, (5, 6)), (Popup, (0, 0)), (Back, (0, 0))], &[Act::Tap((5, 6)), Act::Popup, Act::Back]),
            ("two fingers", &[(Down, (500, 500)), (SecondDown, (700, 500)), (Up, (500, 500))], &[Act::Popup]),
            ("flick up", &[(Down, (500, 500)), (Up, (505, 420))], &[down]),
            ("drag down", &[(Down, (500, 300)), (Move, (500, 430)), (Move, (500, 560)), (Up, (500, 565))], &[up, up]),
            ("there and back", &[(Down, (500, 300)), (Move, (370, 300)), (Move, (510, 300)), (Up, (510, 300))], &[right, left]),
            ("fast", &[(Down, (500, 800)), (Up, (500, 430))], &[down, down, down]),
            ("back", &[(Down, (10, 500)), (Move, (90, 510)), (Move, (400, 510)), (Up, (400, 510))], &[Act::Back]),
            ("cancelled", &[(Down, (500, 500)), (Cancel, (0, 0)), (Up, (500, 500))], &[]),
            ("hover", &[(Move, (1, 1)), (Move, (900, 1))], &[]),
        ];
        for (name, events, want) in cases {
            let mut gestures = Gestures::default();
            let got: Vec<Act> = events.iter().flat_map(|(k, at)| gestures.feed(*k, *at, 0)).collect();
            assert_eq!(got, *want, "{name}");
        }
    }

    #[test]
    fn a_long_press_opens_the_popup_menu_once() {
        let mut gestures = Gestures::default();
        gestures.feed(Kind::Down, (500, 500), 1000);
        assert_eq!(gestures.due(), Some(1500));
        assert_eq!(gestures.tick(1499), None);
        assert_eq!(gestures.tick(1500), Some(Act::Popup));
        assert_eq!(gestures.tick(2500), None);
        assert!(gestures.feed(Kind::Up, (500, 500), 2600).is_empty());
    }
}
