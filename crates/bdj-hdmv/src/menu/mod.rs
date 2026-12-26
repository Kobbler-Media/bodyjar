//! The menu controller: which page, buttons and button states are showing, and
//! how time, input and button commands change them.

mod commands;
mod input;
mod render;
mod state;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use bdj_disc::bdmv::HdmvCommand;

use crate::canvas::{Canvas, Rect};
use crate::ig::{
    Button, ColorMatrix, CompositionState, DisplaySet, Effect, Lut, Page, UiModel, NO_BUTTON,
};
use crate::registers::{psr, RegisterFile};
use crate::uo::UoMask;
use render::Layer;
use state::{Activation, ActivationState, BogState};

pub use input::Key;

/// `default_activated` value that means "whichever button is selected".
const SELECTED_BUTTON: u16 = 0xfffe;

/// An enabled button a pointer can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuButton {
    pub id: u16,
    pub rect: Rect,
    pub selected: bool,
    /// The number a remote can type to select it.
    pub number: Option<u16>,
}

#[derive(Debug, Default)]
pub struct Menu {
    canvas: Canvas,
    matrix: Option<ColorMatrix>,
    now: i64,
    active: Option<Active>,
    popup_visible: bool,
    saved: Option<SavedPage>,
    restoring: bool,
    drawn: Vec<Option<Layer>>,
    pending: Option<Arc<[HdmvCommand]>>,
    sounds: Vec<u8>,
}

#[derive(Debug)]
struct Active {
    set: DisplaySet,
    luts: BTreeMap<u8, Arc<Lut>>,
    page: u8,
    selected: u16,
    bogs: Vec<BogState>,
    /// The transition in progress, current step first.
    effects: VecDeque<Effect>,
    effect_since: i64,
    activation: Option<Activation>,
    auto_action_done: bool,
    user_deadline: Option<i64>,
    selection_closed: bool,
}

/// Page state kept across CALL and RESUME; PSR10/11 hold the rest.
#[derive(Debug)]
struct SavedPage {
    page: u8,
    enabled: Vec<u16>,
}

impl Active {
    fn page(&self) -> &Page {
        self.set.composition.page(self.page).expect("the active page exists in its composition")
    }

    fn is_enabled(&self, id: u16) -> bool {
        id != NO_BUTTON && self.bogs.iter().any(|b| b.enabled == id)
    }

    fn enabled_buttons(&self) -> impl DoubleEndedIterator<Item = &Button> {
        self.page().bogs.iter().zip(&self.bogs).filter_map(|(bog, s)| bog.button(s.enabled))
    }

    /// The button to select when the page changes or the selected one goes.
    fn default_selection(&self, current: u16) -> u16 {
        [self.page().default_selected, current]
            .into_iter()
            .find(|&id| self.is_enabled(id))
            .or_else(|| self.enabled_buttons().next().map(|b| b.id))
            .unwrap_or(NO_BUTTON)
    }

    fn activation_step(&self, activation: &Activation, now: i64) -> u64 {
        let c = &self.set.composition;
        state::animation_step(now - activation.since, c.frame_rate, self.page())
    }
}

impl Menu {
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    /// Overrides the matrix derived from the graphics size.
    pub fn set_color_matrix(&mut self, matrix: Option<ColorMatrix>) {
        self.matrix = matrix;
        if let Some(active) = &mut self.active {
            active.luts = luts(&active.set, matrix);
        }
    }

    /// Whether the current composition is a pop-up menu.
    pub fn is_popup(&self) -> bool {
        self.active.as_ref().is_some_and(|a| a.set.composition.ui_model == UiModel::Popup)
    }

    /// Whether the menu is on screen and can take input.
    pub fn is_visible(&self) -> bool {
        self.active.is_some() && (!self.is_popup() || self.popup_visible)
    }

    /// Operations the visible page forbids.
    pub fn uo_mask(&self) -> UoMask {
        self.shown().map(|a| a.page().uo_mask).unwrap_or_default()
    }

    /// Commands of an activated button, to run in the VM. Call only while no
    /// button commands are running; this is also where auto-action buttons fire.
    pub fn take_commands(&mut self) -> Option<Arc<[HdmvCommand]>> {
        self.fire_auto_action();
        self.pending.take()
    }

    pub fn take_sounds(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sounds)
    }

    /// Drops the composition, as when its playlist closes.
    pub fn reset(&mut self) {
        self.active = None;
        self.popup_visible = false;
        self.pending = None;
        self.restoring = false;
    }

    /// Remembers the enabled buttons for a later [`Self::restore_next`].
    pub fn save_page(&mut self) {
        self.saved = self.active.as_ref().map(|a| SavedPage {
            page: a.page,
            enabled: a.bogs.iter().map(|b| b.enabled).collect(),
        });
    }

    pub fn forget_saved_page(&mut self) {
        self.saved = None;
    }

    /// The next composition reopens the saved page instead of page 0.
    pub fn restore_next(&mut self) {
        self.restoring = true;
    }

    /// Shows a display set that is due. An update keeps the current page and
    /// selection; a new epoch starts over at page 0.
    pub fn present(&mut self, set: DisplaySet, regs: &mut RegisterFile) {
        let composition = &set.composition;
        self.canvas.resize(composition.width.into(), composition.height.into());
        let Some(first) = composition.page(0).or(composition.pages.first()) else {
            self.active = None;
            return;
        };
        let first = first.id;
        let luts = luts(&set, self.matrix);

        let previous = self.active.take().filter(|a| {
            composition.state != CompositionState::EpochStart
                && composition.page(a.page).is_some()
        });
        if let Some(previous) = previous {
            let mut active = Active { set, luts, ..previous };
            active.keep_bogs();
            self.active = Some(active);
            self.repair_selection(regs);
            return;
        }

        self.active = Some(Active {
            set,
            luts,
            page: first,
            selected: NO_BUTTON,
            bogs: Vec::new(),
            effects: VecDeque::new(),
            effect_since: self.now,
            activation: None,
            auto_action_done: false,
            user_deadline: None,
            selection_closed: false,
        });
        if !(std::mem::take(&mut self.restoring) && self.reopen_saved_page(regs)) {
            self.open_page(first, true, regs);
        }
    }

    fn reopen_saved_page(&mut self, regs: &mut RegisterFile) -> bool {
        let (Some(saved), Some(active)) = (self.saved.take(), &mut self.active) else {
            return false;
        };
        if active.set.composition.page(saved.page).is_none() {
            return false;
        }
        active.page = saved.page;
        active.bogs = saved.enabled.into_iter().map(BogState::new).collect();
        active.keep_bogs();
        let button = regs.psr_read(psr::SELECTED_BUTTON) as u16;
        let button = if active.is_enabled(button) { button } else { active.default_selection(button) };
        regs.psr_write(psr::MENU_PAGE, saved.page.into());
        self.select(button, regs);
        self.restart_user_timeout();
        true
    }

    /// Advances animations, transitions and timeouts. `now` is a free-running
    /// clock; `pts` is the playback position, when known.
    pub fn tick(&mut self, now: i64, pts: Option<i64>, regs: &mut RegisterFile) {
        self.now = now;
        self.advance_effects();
        self.advance_activation();
        self.check_user_timeout(regs);
        if let Some(pts) = pts {
            self.check_stream_timeouts(pts, regs);
        }
    }

    fn advance_effects(&mut self) {
        let now = self.now;
        let Some(active) = &mut self.active else { return };
        let mut ended = false;
        while let Some(effect) = active.effects.front() {
            let end = active.effect_since + i64::from(effect.duration);
            if now < end {
                break;
            }
            active.effects.pop_front();
            active.effect_since = end;
            ended = true;
        }
        if ended {
            self.restart_user_timeout();
        }
    }

    fn advance_activation(&mut self) {
        let Some(active) = &self.active else { return };
        let Some(activation) = &active.activation else { return };
        let step = active.activation_step(activation, self.now);
        let frames = active.page().button(activation.button).map_or(0, |(_, b)| b.activated.count());
        if step < u64::from(frames) {
            return;
        }
        match activation.state {
            ActivationState::Animating => self.release_commands(),
            ActivationState::Running => {}
            ActivationState::Done => self.active_mut().activation = None,
        }
    }

    fn check_user_timeout(&mut self, regs: &mut RegisterFile) {
        let now = self.now;
        let expired = self.shown().and_then(|a| a.user_deadline).is_some_and(|d| now > d);
        if !expired {
            return;
        }
        if self.is_popup() {
            self.hide_popup();
        } else {
            self.open_page(0, true, regs);
        }
    }

    fn check_stream_timeouts(&mut self, pts: i64, regs: &mut RegisterFile) {
        let Some(active) = &mut self.active else { return };
        let composition = &active.set.composition;
        if composition.composition_timeout.is_some_and(|t| pts >= t) {
            self.reset();
            return;
        }
        if active.selection_closed || composition.selection_timeout.is_none_or(|t| pts < t) {
            return;
        }
        active.selection_closed = true;
        let button = match active.page().default_activated {
            SELECTED_BUTTON => active.selected,
            id => id,
        };
        if active.is_enabled(button) && self.is_visible() {
            if self.active_mut().selected != button {
                self.select(button, regs);
            }
            self.activate(button, false);
        }
    }

    fn shown(&self) -> Option<&Active> {
        self.active.as_ref().filter(|_| self.is_visible())
    }

    fn active_mut(&mut self) -> &mut Active {
        self.active.as_mut().expect("callers checked that a composition is active")
    }

    /// Switches to a page with its default buttons. Unknown pages are ignored.
    fn open_page(&mut self, id: u8, skip_out_effects: bool, regs: &mut RegisterFile) {
        let now = self.now;
        let Some(active) = &mut self.active else { return };
        let Some(page) = active.set.composition.page(id) else { return };
        let mut effects = VecDeque::new();
        if !skip_out_effects {
            effects.extend(active.page().out_effects.iter().cloned());
        }
        effects.extend(page.in_effects.iter().cloned());
        active.bogs = page.bogs.iter().map(|b| BogState::new(b.default_valid)).collect();
        active.page = id;
        active.effects = effects;
        active.effect_since = now;
        regs.psr_write(psr::MENU_PAGE, id.into());
        let button = active.default_selection(regs.psr_read(psr::SELECTED_BUTTON) as u16);
        self.pending = None;
        self.select(button, regs);
        self.restart_user_timeout();
    }

    /// Selects a button (or none), which also re-arms its auto action.
    fn select(&mut self, id: u16, regs: &mut RegisterFile) {
        let active = self.active_mut();
        active.selected = id;
        active.activation = None;
        active.auto_action_done = false;
        regs.psr_write(psr::SELECTED_BUTTON, id.into());
    }

    fn repair_selection(&mut self, regs: &mut RegisterFile) {
        let active = self.active_mut();
        if !active.is_enabled(active.selected) {
            let button = active.default_selection(active.selected);
            self.select(button, regs);
        }
    }

    fn activate(&mut self, id: u16, with_sound: bool) {
        let now = self.now;
        let active = self.active_mut();
        let Some((_, button)) = active.page().button(id) else { return };
        let (frames, sound) = (button.activated.count(), button.activated_sound);
        active.activation =
            Some(Activation { button: id, since: now, state: ActivationState::Animating });
        if with_sound {
            self.sounds.push(sound);
        }
        if frames <= 1 {
            self.release_commands();
        }
    }

    /// The activated animation is over (or there is none): queue the commands.
    fn release_commands(&mut self) {
        let active = self.active_mut();
        let Some(id) = active.activation.as_ref().map(|a| a.button) else { return };
        let commands = active.page().button(id).map(|(_, b)| b.commands.clone());
        let has_commands = commands.as_ref().is_some_and(|c| !c.is_empty());
        if let Some(activation) = &mut active.activation {
            activation.state =
                if has_commands { ActivationState::Running } else { ActivationState::Done };
        }
        if has_commands {
            self.pending = commands;
        }
    }

    fn fire_auto_action(&mut self) {
        let Some(active) = self.shown() else { return };
        if active.auto_action_done || !active.effects.is_empty() || self.pending.is_some() {
            return;
        }
        let id = active.selected;
        let fires = active.is_enabled(id)
            && active.page().button(id).is_some_and(|(_, button)| button.auto_action);
        if fires {
            self.active_mut().auto_action_done = true;
            self.activate(id, false);
        }
    }

    fn hide_popup(&mut self) {
        self.popup_visible = false;
        self.pending = None;
        if let Some(active) = &mut self.active {
            active.effects.clear();
            active.activation = None;
        }
    }

    fn restart_user_timeout(&mut self) {
        let now = self.now;
        let Some(active) = &mut self.active else { return };
        let composition = &active.set.composition;
        let applies = composition.ui_model == UiModel::Popup || active.page != 0;
        active.user_deadline = (applies && composition.user_timeout > 0)
            .then(|| now + i64::from(composition.user_timeout));
    }
}

fn luts(set: &DisplaySet, matrix: Option<ColorMatrix>) -> BTreeMap<u8, Arc<Lut>> {
    let matrix = matrix.unwrap_or(ColorMatrix::for_height(set.composition.height));
    set.palettes.iter().map(|(&id, p)| (id, Arc::new(p.lut(matrix)))).collect()
}
