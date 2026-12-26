//! Finding what is under a point.

use bdj_vm::mem::JRef;
use bdj_vm::Machine;

use crate::awt::component as comp;
use crate::awt2d::geom::Rect;
use crate::gui::GuiState;
use crate::session::Session;

/// The topmost visible scene at a point.
fn scene_at(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Option<JRef> {
    let scenes = GuiState::lock(session).scenes().to_vec();
    scenes.into_iter().rev().map(|s| s.scene).find(|s| is_at(machine, *s, at))
}

fn is_at(machine: &mut Machine, c: JRef, (x, y): (i32, i32)) -> bool {
    comp::is_visible(machine, c)
        && comp::visible_bounds(machine, c).1.contains(Rect::xywh(x, y, 1, 1))
}

/// The component at a point and its ancestors up to the scene, innermost first.
pub fn chain(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Vec<JRef> {
    let Some(mut deepest) = scene_at(machine, session, at) else { return Vec::new() };
    let mut out = vec![deepest];
    while out.len() < comp::MAX_DEPTH {
        // The first child is painted last, so it is on top.
        let children = comp::children(machine, deepest);
        let Some(child) = children.into_iter().find(|c| is_at(machine, *c, at)) else { break };
        out.push(child);
        deepest = child;
    }
    out.reverse();
    out
}

/// Every showing component of the scene at a point.
pub fn scene_components(machine: &mut Machine, session: &Session, at: (i32, i32)) -> Vec<JRef> {
    let mut out: Vec<JRef> = scene_at(machine, session, at).into_iter().collect();
    let mut next = 0;
    while next < out.len() {
        for child in comp::children(machine, out[next]) {
            if comp::is_visible(machine, child) && !out.contains(&child) {
                out.push(child);
            }
        }
        next += 1;
    }
    out
}
