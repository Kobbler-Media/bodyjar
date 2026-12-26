//! `Container`, `Window` and `Frame`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::geom::Rect;
use crate::gui::gstate::GState;
use crate::gui::layer::Layer;
use crate::gui::{focus, paint, queue, GuiState};
use crate::havi::matte;
use crate::natutil::{fget_i32, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, field, int, m, nop, pkg, ClassDef, Ret};

use super::component::{self, children, ref_field, COMPONENT};
use super::{graphics, list, members};

pub const CONTAINER: &str = "java/awt/Container";
const LAYOUT: &str = "Ljava/awt/LayoutManager;";

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::interface("java/awt/MenuContainer").methods(&[abst("getFont", "()Ljava/awt/Font;")]),
    ClassDef::class(CONTAINER, COMPONENT)
        .fields(&[
            field("children", "[Ljava/lang/Object;"),
            field("layoutMgr", LAYOUT),
            field("containerListeners", "[Ljava/lang/Object;"),
            field("focusCycleRoot", "Z"),
        ])
        .delegates(&[&members::container::CONTAINER])
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                component::init(c.machine(), recv(a, "Container.<init>")?)?;
                Ok(None)
            }),
            m("getComponentCount", "()I", |a, c, _| {
                let n = children(c.machine(), recv(a, "Container.getComponentCount")?).len();
                Ok(Some(Value::Int(n as i32)))
            }),
            m("getComponent", "(I)Ljava/awt/Component;", |a, c, _| {
                let this = recv(a, "Container.getComponent")?;
                Ok(Some(Value::Ref(child_at(c.machine(), this, int_arg(a, 1))?)))
            }),
            m("getComponents", "()[Ljava/awt/Component;", |a, c, _| {
                let kids = children(c.machine(), recv(a, "Container.getComponents")?);
                Ok(Some(Value::Ref(list::new_array(c.machine(), COMPONENT, &kids)?)))
            }),
            m("isAncestorOf", "(Ljava/awt/Component;)Z", |a, c, _| {
                let (this, other) = (recv(a, "Container.isAncestorOf")?, ref_arg(a, 1));
                let below = !other.is_null()
                    && other != this
                    && component::is_within(c.machine(), other, this);
                Ok(Some(Value::Int(below as i32)))
            }),
            m("getLayout", "()Ljava/awt/LayoutManager;", |a, c, _| ref_field(a, c, "layoutMgr")),
            m("setLayout", "(Ljava/awt/LayoutManager;)V", |a, c, _| {
                let this = recv(a, "Container.setLayout")?;
                fset(c.machine(), this, "layoutMgr", LAYOUT, Value::Ref(ref_arg(a, 1)))?;
                queue::call_void(c.machine(), this, "invalidate", "()V", &[])?;
                Ok(None)
            }),
            pkg("insertChild", "(Ljava/awt/Component;I)V", |a, c, _| {
                let (this, child) = (recv(a, "insertChild")?, ref_arg(a, 1));
                let mut kids = children(c.machine(), this);
                let at = usize::try_from(int_arg(a, 2)).unwrap_or(kids.len()).min(kids.len());
                kids.insert(at, child);
                list::set(c.machine(), this, "children", &kids)?;
                fset(c.machine(), child, "parent", "Ljava/awt/Container;", Value::Ref(this))?;
                Ok(None)
            }),
            pkg("takeChild", "(Ljava/awt/Component;)V", |a, c, s| {
                take_child(c.machine(), s, recv(a, "takeChild")?, ref_arg(a, 1))?;
                Ok(None)
            }),
            pkg("exposeChild", "(Ljava/awt/Component;)V", |a, c, s| {
                paint::expose(c.machine(), s, ref_arg(a, 1))?;
                Ok(None)
            }),
            m("setComponentZOrder", "(Ljava/awt/Component;I)V", crate::havi::order::set_index),
            m("paint", "(Ljava/awt/Graphics;)V", paint_children),
            m("paintComponents", "(Ljava/awt/Graphics;)V", paint_children),
            m("printComponents", "(Ljava/awt/Graphics;)V", paint_children),
            m("addContainerListener", "(Ljava/awt/event/ContainerListener;)V", |a, c, _| {
                list::add(c.machine(), recv(a, "addContainerListener")?, "containerListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m("removeContainerListener", "(Ljava/awt/event/ContainerListener;)V", |a, c, _| {
                list::remove(c.machine(), recv(a, "removeContainerListener")?, "containerListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
        ]),
    ClassDef::class("java/awt/Window", CONTAINER)
        .fields(&[
            field("windowListeners", "[Ljava/lang/Object;"),
            field("windowFocusListeners", "[Ljava/lang/Object;"),
            field("stateListeners", "[Ljava/lang/Object;"),
            field("owner", "Ljava/awt/Window;"),
            field("owned", "[Ljava/lang/Object;"),
            field("unfocusable", "Z"),
        ])
        .delegates(&[&members::window::WINDOW])
        .methods(&[
            m("<init>", "()V", init_window),
            pkg("setUp", "()V", init_window),
            m("addWindowListener", "(Ljava/awt/event/WindowListener;)V", |a, c, _| {
                list::add(c.machine(), recv(a, "addWindowListener")?, "windowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m("removeWindowListener", "(Ljava/awt/event/WindowListener;)V", |a, c, _| {
                list::remove(c.machine(), recv(a, "removeWindowListener")?, "windowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m("toFront", "()V", nop),
            m("toBack", "()V", nop),
            m("pack", "()V", nop),
            m("dispose", "()V", nop),
        ]),
    ClassDef::class("java/awt/Frame", "java/awt/Window")
        .fields(&[
            int("CROSSHAIR_CURSOR", 1),
            int("DEFAULT_CURSOR", 0),
            int("E_RESIZE_CURSOR", 11),
            int("HAND_CURSOR", 12),
            int("ICONIFIED", 1),
            int("MAXIMIZED_BOTH", 6),
            int("MAXIMIZED_HORIZ", 2),
            int("MAXIMIZED_VERT", 4),
            int("MOVE_CURSOR", 13),
            int("NE_RESIZE_CURSOR", 7),
            int("NORMAL", 0),
            int("NW_RESIZE_CURSOR", 6),
            int("N_RESIZE_CURSOR", 8),
            int("SE_RESIZE_CURSOR", 5),
            int("SW_RESIZE_CURSOR", 4),
            int("S_RESIZE_CURSOR", 9),
            int("TEXT_CURSOR", 2),
            int("WAIT_CURSOR", 3),
            int("W_RESIZE_CURSOR", 10),
            field("title", "Ljava/lang/String;"),
            field("icon", "Ljava/awt/Image;"),
            field("fixedSize", "Z"),
            field("undecorated", "Z"),
            field("state", "I"),
            field("maximizedBounds", "Ljava/awt/Rectangle;"),
        ])
        .delegates(&[&members::window::FRAME])
        .methods(&[m("<init>", "()V", init_window)]),
];

fn init_window(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "Window.<init>")?;
    component::init(c.machine(), this)?;
    fset(c.machine(), this, "visible", "Z", Value::Int(0))?;
    Ok(None)
}

fn child_at(machine: &mut Machine, this: JRef, i: i32) -> Result<JRef, JavaFault> {
    let kids = children(machine, this);
    usize::try_from(i)
        .ok()
        .and_then(|n| kids.get(n).copied())
        .ok_or(JavaFault::ArrayIndexOutOfBounds { index: i, length: kids.len() as i32 })
}

/// Take a child out of a container and off the plane.
fn take_child(
    machine: &mut Machine,
    s: &Session,
    this: JRef,
    child: JRef,
) -> Result<(), JavaFault> {
    let mut kids = children(machine, this);
    kids.retain(|k| *k != child);
    let showing = component::is_showing(machine, s, child);
    let area = component::visible_bounds(machine, child).1;
    focus::forget_focus(machine, s, child)?;
    list::set(machine, this, "children", &kids)?;
    fset(machine, child, "parent", "Ljava/awt/Container;", Value::Ref(JRef::NULL))?;
    if showing {
        paint::uncover(machine, s, this, area)?;
    }
    Ok(())
}

/// Paint the visible children, back to front, each in its own coordinate space.
pub fn paint_children(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g) = (recv(a, "Container.paint")?, ref_arg(a, 1));
    if g.is_null() {
        return Ok(None);
    }
    let id = fget_i32(c.machine(), g, "id")?;
    let Some(mut state) = GuiState::lock(s).graphics(id).cloned() else { return Ok(None) };
    if let Some(layer) = state.layer.take() {
        layer.flush(s);
        state = layer.lower(state);
    }
    for child in children(c.machine(), this).into_iter().rev() {
        if !component::is_visible(c.machine(), child) {
            continue;
        }
        let own = component::geometry(c.machine(), child)?;
        let area: Rect = state.to_device(own.x, own.y, own.w, own.h);
        let state = state.clone().within(area);
        if state.bounds.is_empty() {
            continue;
        }
        match matte::mask_of(c, s, child)? {
            None => paint_child(c.machine(), s, child, state)?,
            Some(mask) => {
                let layer = Layer::open(state, mask);
                let apart = matte::spares_children(c, child)?;
                let painted = paint_child(c.machine(), s, child, layer.state(apart));
                layer.flush(s);
                painted?;
            }
        }
    }
    Ok(None)
}

fn paint_child(
    machine: &mut Machine,
    s: &Session,
    child: JRef,
    state: GState,
) -> Result<(), JavaFault> {
    let g = graphics::new_for_component(machine, s, state, child)?;
    let painted = queue::call_void(machine, child, "paint", "(Ljava/awt/Graphics;)V", &[Value::Ref(g)]);
    graphics::dispose_object(machine, s, g)?;
    painted
}
