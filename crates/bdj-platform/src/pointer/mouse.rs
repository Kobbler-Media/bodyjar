//! AWT mouse events, for applications that listen for them.
//!
//! libbluray hands every event to the focused component, in plane coordinates, and applications
//! rely on it. The component under the point gets the event too, as on a desktop.

use bdj_vm::mem::JRef;
use bdj_vm::{resolve, JavaFault, Machine};

use crate::awt::event::{
    new_mouse_event, MOUSE_CLICKED, MOUSE_DRAGGED, MOUSE_ENTERED, MOUSE_EXITED, MOUSE_MOVED,
    MOUSE_PRESSED, MOUSE_RELEASED,
};
use crate::awt::{component as comp, list};
use crate::gui::{paint, queue, GuiState};
use crate::session::Session;

use super::hit;

#[derive(Default)]
pub struct Mouse {
    at: (i32, i32),
    held: bool,
    /// The component that was told the mouse entered it.
    pub(crate) over: Option<JRef>,
    /// The component the button went down on.
    pub(crate) grabbed: Option<JRef>,
}

/// Whether anything would hear of a mouse event at a point.
pub fn is_heard(machine: &mut Machine, session: &Session, at: (i32, i32)) -> bool {
    target(machine, session, at).is_some() || listening_owner(machine, session).is_some()
}

/// The innermost component at a point that listens.
pub fn target(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Option<JRef> {
    hit::chain(machine, session, at).into_iter().find(|c| listens(machine, *c))
}

fn listening_owner(machine: &mut Machine, session: &Session) -> Option<JRef> {
    let owner = GuiState::lock(session).focus()?;
    (comp::is_showing(machine, session, owner) && listens(machine, owner)).then_some(owner)
}

/// Whether a component has mouse listeners or handles mouse events itself.
pub fn listens(machine: &mut Machine, c: JRef) -> bool {
    ["mouseListeners", "motionListeners"].iter().any(|f| !list::items(machine, c, f).is_empty())
        || ["processMouseEvent", "processMouseMotionEvent"].iter().any(|name| overrides(machine, c, name))
}

fn overrides(machine: &mut Machine, c: JRef, name: &str) -> bool {
    let Ok(mut class) = machine.runtime_class(c) else { return false };
    loop {
        if ["java/", "org/havi/", "org/bluray/"].iter().any(|p| class.name.starts_with(p)) {
            return false;
        }
        if resolve::find_declared_method(&class, name, "(Ljava/awt/event/MouseEvent;)V").is_some() {
            return true;
        }
        let Some(parent) = class.super_name.clone() else { return false };
        match machine.load_class_in(class.scope, &parent) {
            Ok(entry) => class = entry,
            Err(_) => return false,
        }
    }
}

pub fn moved(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Result<bool, JavaFault> {
    let held = {
        let mut gui = GuiState::lock(session);
        gui.mouse.at = at;
        gui.mouse.held
    };
    let under = target(machine, session, at);
    let entered = enter(machine, session, under)?;
    let grabbed = GuiState::lock(session).mouse.grabbed;
    let (id, to) = if held { (MOUSE_DRAGGED, grabbed.or(under)) } else { (MOUSE_MOVED, under) };
    Ok(deliver(machine, session, id, to)? || entered)
}

fn enter(machine: &mut Machine, session: &Session, to: Option<JRef>) -> Result<bool, JavaFault> {
    let from = GuiState::lock(session).mouse.over;
    if from == to {
        return Ok(false);
    }
    hold(machine, session, to, |mouse| &mut mouse.over)?;
    if let Some(from) = from {
        // It may have been removed since.
        if comp::is_showing(machine, session, from) {
            post(machine, session, MOUSE_EXITED, from, true)?;
        }
    }
    if let Some(to) = to {
        post(machine, session, MOUSE_ENTERED, to, true)?;
    }
    Ok(true)
}

fn hold(
    machine: &mut Machine,
    session: &Session,
    new: Option<JRef>,
    slot: fn(&mut Mouse) -> &mut Option<JRef>,
) -> Result<(), JavaFault> {
    if let Some(c) = new {
        session.retain_checked(machine, c)?;
    }
    let old = std::mem::replace(slot(&mut GuiState::lock(session).mouse), new);
    if let Some(c) = old {
        session.release(c);
    }
    Ok(())
}

/// The button goes down where the mouse is.
pub fn pressed(machine: &mut Machine, session: &Session) -> Result<bool, JavaFault> {
    let at = {
        let mut gui = GuiState::lock(session);
        gui.mouse.held = true;
        gui.mouse.at
    };
    let under = target(machine, session, at);
    hold(machine, session, under, |mouse| &mut mouse.grabbed)?;
    deliver(machine, session, MOUSE_PRESSED, under)
}

/// The button goes up. The application still sees it as held in this event.
pub fn released(machine: &mut Machine, session: &Session) -> Result<bool, JavaFault> {
    let to = GuiState::lock(session).mouse.grabbed;
    let heard = deliver(machine, session, MOUSE_RELEASED, to);
    GuiState::lock(session).mouse.held = false;
    hold(machine, session, None, |mouse| &mut mouse.grabbed)?;
    heard
}

/// A click where the mouse is.
pub fn clicked(machine: &mut Machine, session: &Session) -> Result<bool, JavaFault> {
    let at = GuiState::lock(session).mouse.at;
    let under = target(machine, session, at);
    deliver(machine, session, MOUSE_CLICKED, under)
}

/// The key code players send for mouse buttons: pressed, typed for a click, and released.
pub fn activate(machine: &mut Machine, session: &Session, [down, click, up]: [bool; 3]) -> bool {
    type Step = fn(&mut Machine, &Session) -> Result<bool, JavaFault>;
    let steps: [(bool, Step); 3] = [(down, pressed), (click, clicked), (up, released)];
    let mut heard = false;
    for (_, step) in steps.into_iter().filter(|s| s.0) {
        match step(machine, session) {
            Ok(h) => heard |= h,
            Err(e) => session.log("error", "pointer", &format!("mouse event failed: {e}")),
        }
    }
    heard
}

fn deliver(
    machine: &mut Machine,
    session: &Session,
    id: i32,
    under: Option<JRef>,
) -> Result<bool, JavaFault> {
    let owner = listening_owner(machine, session);
    if let Some(owner) = owner {
        post(machine, session, id, owner, false)?;
    }
    if let Some(c) = under.filter(|c| Some(*c) != owner) {
        post(machine, session, id, c, true)?;
    }
    Ok(owner.is_some() || under.is_some())
}

fn post(
    machine: &mut Machine,
    session: &Session,
    id: i32,
    c: JRef,
    is_local: bool,
) -> Result<(), JavaFault> {
    let (at, held) = {
        let gui = GuiState::lock(session);
        (gui.mouse.at, gui.mouse.held)
    };
    let origin = if is_local { comp::visible_bounds(machine, c).0 } else { (0, 0) };
    let when = machine.current_time_millis();
    let event = new_mouse_event(machine, c, id, when, held, (at.0 - origin.0, at.1 - origin.1), at)?;
    let context = paint::scene_of(machine, session, c).and_then(|s| s.context);
    queue::post_event(machine, session, context, event).map(|_| ())
}
