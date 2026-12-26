//! Keyboard focus and key delivery.

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component as comp;
use crate::awt::event::{self, FOCUS_GAINED, FOCUS_LOST, KEY_TYPED};
use crate::havi::scene::UNFOCUSABLE;
use crate::natutil::fget_bool;
use crate::session::Session;

use super::{paint, queue, GuiState};

/// The application owning the focused scene, or the topmost visible one.
pub fn focus_context(machine: &mut Machine, session: &Session) -> Option<JRef> {
    let owner = GuiState::lock(session).focus;
    if let Some(entry) = owner.and_then(|o| paint::scene_of(machine, session, o)) {
        return entry.context;
    }
    top_scene(machine, session).and_then(|s| s.context)
}

fn top_scene(machine: &mut Machine, session: &Session) -> Option<super::SceneEntry> {
    let scenes = GuiState::lock(session).scenes.clone();
    scenes.into_iter().rev().find(|s| {
        comp::is_visible(machine, s.scene)
            && fget_bool(machine, s.scene, UNFOCUSABLE).unwrap_or(0) == 0
    })
}

/// The component keys go to: the focus owner while it shows, else the first focusable component of
/// the top scene, else that scene. The flag tells whether it already has the focus.
fn key_target(machine: &mut Machine, session: &Session) -> Option<(JRef, bool)> {
    let owner = GuiState::lock(session).focus;
    if let Some(o) = owner {
        if comp::is_showing(machine, session, o) {
            return Some((o, true));
        }
    }
    let scene = top_scene(machine, session)?.scene;
    Some((first_focusable(machine, scene, 0).unwrap_or(scene), false))
}

fn first_focusable(machine: &mut Machine, parent: JRef, depth: usize) -> Option<JRef> {
    if depth > comp::MAX_DEPTH {
        return None;
    }
    for child in comp::children(machine, parent) {
        if !comp::is_visible(machine, child) {
            continue;
        }
        if comp::accepts_focus(machine, child) {
            return Some(child);
        }
        if let Some(found) = first_focusable(machine, child, depth + 1) {
            return Some(found);
        }
    }
    None
}

/// Queue a `KeyEvent` for the focused component; `false` when nothing can take it.
pub fn post_key(
    machine: &mut Machine,
    session: &Session,
    id: i32,
    modifiers: i32,
    code: i32,
) -> Result<bool, JavaFault> {
    let Some((target, focused)) = key_target(machine, session) else {
        return Ok(false);
    };
    // The event thread may have moved the focus on since; asking again would take it back.
    if !focused {
        request_focus(machine, session, target)?;
    }
    let (key_code, key_char) = match id {
        KEY_TYPED => (0, code & 0xFFFF),
        _ => (code, 0xFFFF),
    };
    let when = machine.current_time_millis();
    let event =
        event::new_key_event(machine, target, id, when, modifiers, key_code, key_char)?;
    let context = paint::scene_of(machine, session, target).and_then(|s| s.context);
    queue::post_event(machine, session, context, event)?;
    Ok(true)
}

/// Move the focus to a showing component, queueing the lost/gained events.
pub fn request_focus(
    machine: &mut Machine,
    session: &Session,
    target: JRef,
) -> Result<bool, JavaFault> {
    if !comp::is_showing(machine, session, target) {
        if paint::scene_of(machine, session, target).is_some() {
            want_focus(machine, session, Some(target))?;
        }
        return Ok(false);
    }
    let root = comp::root_of(machine, target);
    if fget_bool(machine, root, UNFOCUSABLE).unwrap_or(0) != 0 {
        return Ok(false);
    }
    want_focus(machine, session, None)?;
    if GuiState::lock(session).focus == Some(target) {
        return Ok(true);
    }
    session.retain_checked(machine, target)?;
    let old = GuiState::lock(session).focus.replace(target);
    if let Some(o) = old {
        post_focus(machine, session, o, FOCUS_LOST, Some(target))?;
    }
    let gained = post_focus(machine, session, target, FOCUS_GAINED, old);
    if let Some(o) = old {
        session.release(o);
    }
    gained?;
    Ok(true)
}

fn want_focus(
    machine: &mut Machine,
    session: &Session,
    target: Option<JRef>,
) -> Result<(), JavaFault> {
    if let Some(t) = target {
        session.retain_checked(machine, t)?;
    }
    let old = std::mem::replace(&mut GuiState::lock(session).wanted_focus, target);
    if let Some(o) = old {
        session.release(o);
    }
    Ok(())
}

/// Honour a focus request made before the component's scene was shown.
pub fn grant_wanted_focus(machine: &mut Machine, session: &Session) -> Result<(), JavaFault> {
    let wanted = GuiState::lock(session).wanted_focus;
    match wanted {
        Some(w) if comp::is_showing(machine, session, w) => {
            request_focus(machine, session, w).map(|_| ())
        }
        _ => Ok(()),
    }
}

/// Drop the focus if it lies on `root` or below it.
pub fn forget_focus(machine: &mut Machine, session: &Session, root: JRef) -> Result<(), JavaFault> {
    let Some(owner) = GuiState::lock(session).focus else {
        return Ok(());
    };
    if !comp::is_within(machine, owner, root) {
        return Ok(());
    }
    GuiState::lock(session).focus = None;
    post_focus(machine, session, owner, FOCUS_LOST, None)?;
    session.release(owner);
    Ok(())
}

fn post_focus(
    machine: &mut Machine,
    session: &Session,
    target: JRef,
    id: i32,
    opposite: Option<JRef>,
) -> Result<(), JavaFault> {
    let event = event::new_focus_event(machine, target, id, opposite)?;
    let context = paint::scene_of(machine, session, target).and_then(|s| s.context);
    queue::post_event(machine, session, context, event).map(|_| ())
}

pub fn has_focus(session: &Session, c: JRef) -> bool {
    GuiState::lock(session).focus == Some(c)
}

pub fn opt_ref(r: Option<JRef>) -> Option<Value> {
    Some(Value::Ref(r.unwrap_or(JRef::NULL)))
}
