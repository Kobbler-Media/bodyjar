//! HAVi widgets, which know themselves where they are and how to take the focus.

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine};

use crate::awt::component as comp;
use crate::awt2d::geom::Rect;
use crate::gui::{focus, GuiState};
use crate::session::Session;

use super::hit;

const NAVIGABLE: &str = "org/havi/ui/HNavigable";

/// What a tap on a menu of widgets hit.
pub enum Hit {
    Widget(JRef, Rect),
    /// None, but there are widgets.
    Beside,
    /// The menu is not made of widgets.
    NoWidgets,
}

pub fn at(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Hit {
    let under = hit::chain(machine, session, at);
    if let Some((c, rect)) = under.into_iter().find_map(|c| Some((c, selectable(machine, session, c)?))) {
        return Hit::Widget(c, rect);
    }
    // One alone may as well be a hidden helper that catches the keys.
    if all(machine, session, at).len() > 1 { Hit::Beside } else { Hit::NoWidgets }
}

/// The selectable widgets of the scene at a point.
pub fn all(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Vec<Rect> {
    let components = hit::scene_components(machine, session, at);
    components.into_iter().filter_map(|c| selectable(machine, session, c)).collect()
}

/// Where a component is, if it is a widget that can take the focus. One that covers most of the
/// plane paints a menu of its own.
fn selectable(machine: &mut Machine, session: &Session, c: JRef) -> Option<Rect> {
    let class = machine.runtime_class(c).ok()?;
    let navigable = machine.load_class(NAVIGABLE).ok()?;
    if !machine.is_subtype(&class, &navigable) || !comp::accepts_focus(machine, c) {
        return None;
    }
    let rect = comp::visible_bounds(machine, c).1;
    let plane = GuiState::lock(session).plane().bounds();
    let area = |r: Rect| i64::from(r.width()) * i64::from(r.height());
    (!rect.is_empty() && area(rect) * 2 < area(plane)).then_some(rect)
}

/// Move the focus to the widget at a point; `false` when there is none.
pub fn hover(machine: &mut Machine, session: &Session, point: (i32, i32)) -> Result<bool, JavaFault> {
    match at(machine, session, point) {
        Hit::Widget(c, _) => focus::request_focus(machine, session, c),
        _ => Ok(false),
    }
}
