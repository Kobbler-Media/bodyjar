use super::Active;
use crate::ig::{Page, NO_BUTTON};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Normal,
    Selected,
    Activated,
}

/// What one button overlap group is showing.
#[derive(Clone, Debug)]
pub(super) struct BogState {
    pub enabled: u16,
    /// The button and look on screen, and when that look began.
    pub shown: Option<(u16, Look)>,
    pub since: i64,
}

#[derive(Clone, Debug)]
pub(super) struct Activation {
    pub button: u16,
    pub since: i64,
    pub state: ActivationState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActivationState {
    /// The activated animation has to finish before the commands run.
    Animating,
    Running,
    /// Commands finished; the activated look stays up for at least one frame.
    Done,
}

impl BogState {
    pub fn new(enabled: u16) -> Self {
        Self { enabled, shown: None, since: 0 }
    }
}

impl Active {
    /// Fits the overlap-group states to the page after a composition update.
    pub(super) fn keep_bogs(&mut self) {
        let old = std::mem::take(&mut self.bogs);
        let mut old = old.into_iter();
        self.bogs = self
            .page()
            .bogs
            .iter()
            .map(|bog| {
                old.next()
                    .filter(|s| s.enabled == NO_BUTTON || bog.button(s.enabled).is_some())
                    .unwrap_or_else(|| BogState::new(bog.default_valid))
            })
            .collect();
    }

    /// Restarts the animation of every button whose look changed.
    pub(super) fn refresh_looks(&mut self, now: i64) {
        for i in 0..self.bogs.len() {
            let id = self.bogs[i].enabled;
            let look = self.look_of(id);
            let state = &mut self.bogs[i];
            if state.shown != Some((id, look)) {
                state.shown = Some((id, look));
                state.since = now;
            }
        }
    }

    fn look_of(&self, id: u16) -> Look {
        let has_activated_look =
            self.page().button(id).is_some_and(|(_, b)| !b.activated.is_none());
        if has_activated_look && self.activation.as_ref().is_some_and(|a| a.button == id) {
            Look::Activated
        } else if self.selected == id {
            Look::Selected
        } else {
            Look::Normal
        }
    }
}

/// Whole animation frames in `elapsed` ticks. The page shows each animation
/// frame for `animation_frame_rate_code + 1` video frames.
pub(super) fn animation_step(elapsed: i64, frame_rate: u8, page: &Page) -> u64 {
    // Quarter ticks, so that the 1000/1001 rates stay whole numbers.
    let video_frame: u64 = match frame_rate {
        1 => 15_015,
        3 => 14_400,
        4 => 12_012,
        6 => 7_200,
        7 => 6_006,
        _ => 15_000,
    };
    let frame = video_frame * (u64::from(page.animation_frame_rate_code) + 1);
    elapsed.max(0) as u64 * 4 / frame
}
