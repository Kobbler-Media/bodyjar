//! Repainting the component tree into the plane.

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component as comp;
use crate::awt::graphics;
use crate::awt2d::geom::Rect;
use crate::session::Session;

use super::gstate::GState;
use super::pixels::Content;
use super::{queue, GuiState, SceneEntry};

pub fn scene_of(machine: &mut Machine, session: &Session, c: JRef) -> Option<SceneEntry> {
    let root = comp::root_of(machine, c);
    GuiState::lock(session).scenes.iter().find(|s| s.scene == root).copied()
}

pub fn repaint(
    machine: &mut Machine,
    session: &Session,
    c: JRef,
    area: Rect,
) -> Result<(), JavaFault> {
    if !comp::is_showing(machine, session, c) {
        return Ok(());
    }
    let (origin, visible) = comp::visible_bounds(machine, c);
    let area = area.translate(origin.0, origin.1).intersect(visible);
    queue_paint(machine, session, c, area, true)
}

/// Queue painting of a component that just became visible. The area is not cleared: the
/// application may already be drawing into it directly.
pub fn expose(machine: &mut Machine, session: &Session, c: JRef) -> Result<(), JavaFault> {
    if !comp::is_showing(machine, session, c) {
        return Ok(());
    }
    let (_, visible) = comp::visible_bounds(machine, c);
    queue_paint(machine, session, c, visible, false)
}

/// Erase the area a component of `parent`'s scene stops covering and queue painting of
/// what lies below.
pub fn uncover(
    machine: &mut Machine,
    session: &Session,
    parent: JRef,
    area: Rect,
) -> Result<(), JavaFault> {
    erase(session, area);
    queue_paint(machine, session, parent, area, false)
}

fn queue_paint(
    machine: &mut Machine,
    session: &Session,
    c: JRef,
    area: Rect,
    clear: bool,
) -> Result<(), JavaFault> {
    if area.is_empty() {
        return Ok(());
    }
    let context = scene_of(machine, session, c).and_then(|s| s.context);
    let queued = {
        let mut g = GuiState::lock(session);
        if clear {
            g.damage.add(area);
        } else {
            g.exposed.add(area);
        }
        std::mem::replace(&mut g.paint_queued, true)
    };
    if queued {
        return Ok(());
    }
    queue::post_paint(machine, session, context)
}

/// Repaint the damaged region: clear it, then paint every visible scene over it.
pub fn paint_damage(machine: &mut Machine, session: &Session) -> Result<(), JavaFault> {
    let (damage, exposed, scenes, plane) = {
        let mut g = GuiState::lock(session);
        g.paint_queued = false;
        (g.damage.take(), g.exposed.take(), g.scenes.clone(), g.plane())
    };
    let areas = damage.into_iter().map(|r| (r, true)).chain(exposed.into_iter().map(|r| (r, false)));
    for (area, clear) in areas {
        let area = area.intersect(plane.bounds());
        if area.is_empty() {
            continue;
        }
        if clear {
            erase(session, area);
        }
        for s in &scenes {
            if comp::is_visible(machine, s.scene) {
                if let Err(e) = paint_component(machine, session, s.scene, area) {
                    session.log("error", "awt", &format!("paint failed: {e}"));
                }
            }
        }
    }
    plane.present();
    Ok(())
}

/// Call `paint(Graphics)` on a component for the part of it inside `area` (plane pixels).
pub fn paint_component(
    machine: &mut Machine,
    session: &Session,
    c: JRef,
    area: Rect,
) -> Result<(), JavaFault> {
    let (origin, visible) = comp::visible_bounds(machine, c);
    let clip = visible.intersect(area);
    if clip.is_empty() {
        return Ok(());
    }
    let screen = std::sync::Arc::clone(GuiState::lock(session).plane().screen());
    let mut state = GState::new(screen, true, origin, clip);
    state.clip = Some(clip);
    let g = graphics::new_for_component(machine, session, state, c)?;
    let result =
        queue::call_void(machine, c, "paint", "(Ljava/awt/Graphics;)V", &[Value::Ref(g)]);
    graphics::dispose_object(machine, session, g)?;
    result
}

/// Erase a region of the plane without repainting.
pub fn erase(session: &Session, area: Rect) {
    let plane = GuiState::lock(session).plane();
    let area = area.intersect(plane.bounds());
    if let Content::Ready(r) = &mut *plane.screen().lock() {
        crate::awt2d::shapes::clear_rect(r, area, area, 0);
    }
    plane.touch(area);
}
