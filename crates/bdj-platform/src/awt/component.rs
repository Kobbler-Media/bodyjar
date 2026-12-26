//! `java.awt.Component`: geometry, attributes, painting hooks, focus and event dispatch.
//!
//! All state lives in Java fields, so it goes away with the object.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::geom::Rect;
use crate::gui::{focus, gstate::GState, paint, queue, GuiState};
use crate::havi::video;
use crate::natutil::{fget_bool, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, float, m, nop, pkg, prot, ClassDef, Ret};

use super::{event, font, geom, graphics, image, list, members, toolkit};

pub const COMPONENT: &str = "java/awt/Component";

/// Nesting bound: a malicious hierarchy must not recurse without end.
pub const MAX_DEPTH: usize = 64;

const LISTENERS: &str = "[Ljava/lang/Object;";

macro_rules! listeners {
    ($add:ident, $remove:ident, $field:literal) => {
        fn $add(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
            list::add(c.machine(), recv(a, "addListener")?, $field, ref_arg(a, 1))?;
            Ok(None)
        }
        fn $remove(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
            list::remove(c.machine(), recv(a, "removeListener")?, $field, ref_arg(a, 1))?;
            Ok(None)
        }
    };
}

listeners!(add_key, remove_key, "keyListeners");
listeners!(add_focus, remove_focus, "focusListeners");
listeners!(add_mouse, remove_mouse, "mouseListeners");
listeners!(add_motion, remove_motion, "motionListeners");
listeners!(add_wheel, remove_wheel, "wheelListeners");
listeners!(add_comp, remove_comp, "componentListeners");
listeners!(add_hierarchy, remove_hierarchy, "hierarchyListeners");
listeners!(add_bounds, remove_bounds, "boundsListeners");

pub static CLASSES: [ClassDef; 1] = [ClassDef::abstract_class(COMPONENT, "java/lang/Object")
    .implements(&["java/awt/image/ImageObserver", "java/awt/MenuContainer", "java/io/Serializable"])
    .fields(&[
        float("TOP_ALIGNMENT", 0.0),
        float("CENTER_ALIGNMENT", 0.5),
        float("BOTTOM_ALIGNMENT", 1.0),
        float("LEFT_ALIGNMENT", 0.0),
        float("RIGHT_ALIGNMENT", 1.0),
        field("x", "I"),
        field("y", "I"),
        field("width", "I"),
        field("height", "I"),
        field("visible", "Z"),
        field("enabled", "Z"),
        field("focusable", "Z"),
        field("valid", "Z"),
        field("parent", "Ljava/awt/Container;"),
        field("foreground", "Ljava/awt/Color;"),
        field("background", "Ljava/awt/Color;"),
        field("font", "Ljava/awt/Font;"),
        field("name", "Ljava/lang/String;"),
        field("cursor", "Ljava/awt/Cursor;"),
        field("keyListeners", LISTENERS),
        field("focusListeners", LISTENERS),
        field("mouseListeners", LISTENERS),
        field("motionListeners", LISTENERS),
        field("wheelListeners", LISTENERS),
        field("componentListeners", LISTENERS),
        field("hierarchyListeners", LISTENERS),
        field("boundsListeners", LISTENERS),
        field("eventMask", "J"),
        field("locale", "Ljava/util/Locale;"),
        field("preferredSize", "Ljava/awt/Dimension;"),
        field("minimumSize", "Ljava/awt/Dimension;"),
        field("maximumSize", "Ljava/awt/Dimension;"),
        field("ignoreRepaint", "Z"),
        // The sets of keys that move the focus, by direction.
        field("traversalKeys", "[Ljava/lang/Object;"),
        field("traversalKeysOff", "Z"),
    ])
    .delegates(&[&members::component::COMPONENT])
    .methods(&[
        prot("<init>", "()V", init_native),
        m("getX", "()I", |a, c, _| int_field(a, c, "x")),
        m("getY", "()I", |a, c, _| int_field(a, c, "y")),
        m("getWidth", "()I", |a, c, _| int_field(a, c, "width")),
        m("getHeight", "()I", |a, c, _| int_field(a, c, "height")),
        m("getBounds", "()Ljava/awt/Rectangle;", get_bounds),
        m("getBounds", "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;", get_bounds_into),
        m("getSize", "()Ljava/awt/Dimension;", get_size),
        m("size", "()Ljava/awt/Dimension;", get_size),
        m("getSize", "(Ljava/awt/Dimension;)Ljava/awt/Dimension;", get_size_into),
        m("getLocation", "()Ljava/awt/Point;", get_location),
        m("setBounds", "(IIII)V", |a, c, s| {
            let this = recv(a, "Component.setBounds")?;
            set_bounds(c, s, this, int_arg(a, 1), int_arg(a, 2), int_arg(a, 3), int_arg(a, 4))
        }),
        m("setBounds", "(Ljava/awt/Rectangle;)V", |a, c, s| {
            let this = recv(a, "Component.setBounds")?;
            let (x, y, w, h) = geom::read_rect(c.machine(), ref_arg(a, 1))?;
            call_set_bounds(c, s, this, x, y, w, h)
        }),
        m("setLocation", "(II)V", |a, c, s| {
            let this = recv(a, "Component.setLocation")?;
            let g = geometry(c.machine(), this)?;
            call_set_bounds(c, s, this, int_arg(a, 1), int_arg(a, 2), g.w, g.h)
        }),
        m("setLocation", "(Ljava/awt/Point;)V", |a, c, s| {
            let this = recv(a, "Component.setLocation")?;
            let g = geometry(c.machine(), this)?;
            let x = fget_i32(c.machine(), ref_arg(a, 1), "x")?;
            let y = fget_i32(c.machine(), ref_arg(a, 1), "y")?;
            call_set_bounds(c, s, this, x, y, g.w, g.h)
        }),
        m("setSize", "(II)V", |a, c, s| {
            let this = recv(a, "Component.setSize")?;
            let g = geometry(c.machine(), this)?;
            call_set_bounds(c, s, this, g.x, g.y, int_arg(a, 1), int_arg(a, 2))
        }),
        m("setSize", "(Ljava/awt/Dimension;)V", |a, c, s| {
            let this = recv(a, "Component.setSize")?;
            let g = geometry(c.machine(), this)?;
            let w = fget_i32(c.machine(), ref_arg(a, 1), "width")?;
            let h = fget_i32(c.machine(), ref_arg(a, 1), "height")?;
            call_set_bounds(c, s, this, g.x, g.y, w, h)
        }),
        m("contains", "(II)Z", |a, c, _| {
            let g = geometry(c.machine(), recv(a, "Component.contains")?)?;
            let (x, y) = (int_arg(a, 1), int_arg(a, 2));
            Ok(Some(Value::Int((x >= 0 && y >= 0 && x < g.w && y < g.h) as i32)))
        }),
        m("contains", "(Ljava/awt/Point;)Z", |a, c, _| {
            let g = geometry(c.machine(), recv(a, "Component.contains")?)?;
            let x = fget_i32(c.machine(), ref_arg(a, 1), "x")?;
            let y = fget_i32(c.machine(), ref_arg(a, 1), "y")?;
            Ok(Some(Value::Int((x >= 0 && y >= 0 && x < g.w && y < g.h) as i32)))
        }),
        m("isVisible", "()Z", |a, c, _| bool_field(a, c, "visible")),
        m("isShowing", "()Z", |a, c, s| {
            let this = recv(a, "Component.isShowing")?;
            Ok(Some(Value::Int(is_showing(c.machine(), s, this) as i32)))
        }),
        m("isDisplayable", "()Z", |a, c, s| {
            let this = recv(a, "Component.isDisplayable")?;
            Ok(Some(Value::Int(paint::scene_of(c.machine(), s, this).is_some() as i32)))
        }),
        m("setVisible", "(Z)V", |a, c, s| {
            set_visible(c.machine(), s, recv(a, "Component.setVisible")?, int_arg(a, 1) != 0)?;
            Ok(None)
        }),
        m("show", "()V", |a, c, _| {
            queue::call_void(c.machine(), recv(a, "Component.show")?, "setVisible", "(Z)V", &[Value::Int(1)])?;
            Ok(None)
        }),
        m("hide", "()V", |a, c, _| {
            queue::call_void(c.machine(), recv(a, "Component.hide")?, "setVisible", "(Z)V", &[Value::Int(0)])?;
            Ok(None)
        }),
        m("isEnabled", "()Z", |a, c, _| bool_field(a, c, "enabled")),
        m("setEnabled", "(Z)V", |a, c, _| {
            let this = recv(a, "Component.setEnabled")?;
            fset(c.machine(), this, "enabled", "Z", Value::Int(int_arg(a, 1)))?;
            Ok(None)
        }),
        m("isFocusable", "()Z", |a, c, _| bool_field(a, c, "focusable")),
        m("isFocusTraversable", "()Z", |a, c, _| bool_field(a, c, "focusable")),
        m("setFocusable", "(Z)V", |a, c, _| {
            let this = recv(a, "Component.setFocusable")?;
            fset(c.machine(), this, "focusable", "Z", Value::Int(int_arg(a, 1)))?;
            Ok(None)
        }),
        m("requestFocus", "()V", |a, c, s| {
            focus::request_focus(c.machine(), s, recv(a, "Component.requestFocus")?)?;
            Ok(None)
        }),
        m("requestFocusInWindow", "()Z", |a, c, s| {
            let ok = focus::request_focus(c.machine(), s, recv(a, "Component.requestFocus")?)?;
            Ok(Some(Value::Int(ok as i32)))
        }),
        m("hasFocus", "()Z", has_focus),
        m("isFocusOwner", "()Z", has_focus),
        m("getParent", "()Ljava/awt/Container;", |a, c, _| ref_field(a, c, "parent")),
        m("getName", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "name")),
        m("setName", "(Ljava/lang/String;)V", |a, c, _| {
            let this = recv(a, "Component.setName")?;
            fset(c.machine(), this, "name", "Ljava/lang/String;", Value::Ref(ref_arg(a, 1)))?;
            Ok(None)
        }),
        m("getForeground", "()Ljava/awt/Color;", |a, c, _| inherited(a, c, "foreground")),
        m("getBackground", "()Ljava/awt/Color;", |a, c, _| inherited(a, c, "background")),
        m("getFont", "()Ljava/awt/Font;", |a, c, s| {
            let f = font_of(c.machine(), s, recv(a, "Component.getFont")?)?;
            Ok(Some(Value::Ref(f)))
        }),
        m("setCursor", "(Ljava/awt/Cursor;)V", |a, c, _| {
            let this = recv(a, "Component.setCursor")?;
            fset(c.machine(), this, "cursor", "Ljava/awt/Cursor;", Value::Ref(ref_arg(a, 1)))?;
            Ok(None)
        }),
        m("setForeground", "(Ljava/awt/Color;)V", |a, c, s| set_attr(a, c, s, "foreground", "Ljava/awt/Color;")),
        m("setBackground", "(Ljava/awt/Color;)V", |a, c, s| set_attr(a, c, s, "background", "Ljava/awt/Color;")),
        m("setFont", "(Ljava/awt/Font;)V", |a, c, s| set_attr(a, c, s, "font", "Ljava/awt/Font;")),
        m("getFontMetrics", "(Ljava/awt/Font;)Ljava/awt/FontMetrics;", |a, c, _| {
            Ok(Some(Value::Ref(font::metrics_for(c, ref_arg(a, 1))?)))
        }),
        m("getToolkit", "()Ljava/awt/Toolkit;", |_, c, s| {
            Ok(Some(Value::Ref(toolkit::default_toolkit(c.machine(), s)?)))
        }),
        m("getTreeLock", "()Ljava/lang/Object;", |_, c, s| {
            Ok(Some(Value::Ref(toolkit::default_toolkit(c.machine(), s)?)))
        }),
        m("getGraphics", "()Ljava/awt/Graphics;", get_graphics),
        m("createImage", "(II)Ljava/awt/Image;", |a, c, s| {
            Ok(Some(Value::Ref(image::new_buffer(c.machine(), s, int_arg(a, 1), int_arg(a, 2))?)))
        }),
        m("createImage", "(Ljava/awt/image/ImageProducer;)Ljava/awt/Image;", |a, c, _| {
            Ok(Some(Value::Ref(super::producer::image_from(c.machine(), ref_arg(a, 1))?)))
        }),
        m("prepareImage", "(Ljava/awt/Image;Ljava/awt/image/ImageObserver;)Z", |a, c, s| {
            image::prepare(c, s, ref_arg(a, 1), ref_arg(a, 2))
        }),
        m("prepareImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z", |a, c, s| {
            image::prepare(c, s, ref_arg(a, 1), ref_arg(a, 4))
        }),
        m("checkImage", "(Ljava/awt/Image;Ljava/awt/image/ImageObserver;)I", |a, c, s| {
            image::check(c, s, ref_arg(a, 1))
        }),
        m("checkImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)I", |a, c, s| {
            image::check(c, s, ref_arg(a, 1))
        }),
        m("imageUpdate", "(Ljava/awt/Image;IIIII)Z", |a, c, s| {
            let flags = int_arg(a, 2);
            if flags & (image::ALLBITS | image::FRAMEBITS) != 0 {
                repaint_all(c.machine(), s, recv(a, "Component.imageUpdate")?)?;
            }
            Ok(Some(Value::Int((flags & (image::ALLBITS | image::ABORT) == 0) as i32)))
        }),
        m("paint", "(Ljava/awt/Graphics;)V", nop),
        m("update", "(Ljava/awt/Graphics;)V", |a, c, _| call_paint(a, c)),
        m("paintAll", "(Ljava/awt/Graphics;)V", |a, c, _| call_paint(a, c)),
        m("print", "(Ljava/awt/Graphics;)V", |a, c, _| call_paint(a, c)),
        m("printAll", "(Ljava/awt/Graphics;)V", |a, c, _| call_paint(a, c)),
        m("repaint", "()V", |a, c, s| {
            repaint_all(c.machine(), s, recv(a, "Component.repaint")?)?;
            Ok(None)
        }),
        m("repaint", "(J)V", |a, c, s| {
            repaint_all(c.machine(), s, recv(a, "Component.repaint")?)?;
            Ok(None)
        }),
        m("repaint", "(IIII)V", |a, c, s| repaint_part(a, c, s, 1)),
        m("repaint", "(JIIII)V", |a, c, s| repaint_part(a, c, s, 2)),
        m("validate", "()V", |a, c, _| {
            fset(c.machine(), recv(a, "Component.validate")?, "valid", "Z", Value::Int(1))?;
            Ok(None)
        }),
        m("invalidate", "()V", mark_invalid),
        m("doLayout", "()V", nop),
        m("getAlignmentX", "()F", |_, _, _| Ok(Some(Value::Float(0.5)))),
        m("getAlignmentY", "()F", |_, _, _| Ok(Some(Value::Float(0.5)))),
        m("getComponentAt", "(II)Ljava/awt/Component;", component_at),
        m("isLightweight", "()Z", |_, _, _| Ok(Some(Value::Int(1)))),
        m("isOpaque", "()Z", |_, _, _| Ok(Some(Value::Int(0)))),
        m("isDoubleBuffered", "()Z", |_, _, _| Ok(Some(Value::Int(0)))),
        m("addNotify", "()V", nop),
        m("removeNotify", "()V", nop),
        m("addKeyListener", "(Ljava/awt/event/KeyListener;)V", add_key),
        m("removeKeyListener", "(Ljava/awt/event/KeyListener;)V", remove_key),
        m("addFocusListener", "(Ljava/awt/event/FocusListener;)V", add_focus),
        m("removeFocusListener", "(Ljava/awt/event/FocusListener;)V", remove_focus),
        m("addMouseListener", "(Ljava/awt/event/MouseListener;)V", add_mouse),
        m("removeMouseListener", "(Ljava/awt/event/MouseListener;)V", remove_mouse),
        m("addMouseMotionListener", "(Ljava/awt/event/MouseMotionListener;)V", add_motion),
        m("removeMouseMotionListener", "(Ljava/awt/event/MouseMotionListener;)V", remove_motion),
        m("addMouseWheelListener", "(Ljava/awt/event/MouseWheelListener;)V", add_wheel),
        m("removeMouseWheelListener", "(Ljava/awt/event/MouseWheelListener;)V", remove_wheel),
        m("addHierarchyListener", "(Ljava/awt/event/HierarchyListener;)V", |a, c, s| {
            GuiState::lock(s).hierarchy_watched = true;
            add_hierarchy(a, c, s)
        }),
        m("removeHierarchyListener", "(Ljava/awt/event/HierarchyListener;)V", remove_hierarchy),
        m("addHierarchyBoundsListener", "(Ljava/awt/event/HierarchyBoundsListener;)V", |a, c, s| {
            GuiState::lock(s).hierarchy_watched = true;
            add_bounds(a, c, s)
        }),
        m("removeHierarchyBoundsListener", "(Ljava/awt/event/HierarchyBoundsListener;)V", remove_bounds),
        m("addComponentListener", "(Ljava/awt/event/ComponentListener;)V", add_comp),
        m("removeComponentListener", "(Ljava/awt/event/ComponentListener;)V", remove_comp),
        pkg("processHaviEvent", "(Ljava/awt/AWTEvent;)V", process_havi_event),
        pkg("markInvalid", "()V", mark_invalid),
        pkg("hierarchyChanged", "(Ljava/awt/Container;I)V", |a, c, s| {
            let (this, parent) = (recv(a, "hierarchyChanged")?, ref_arg(a, 1));
            hierarchy_changed(c.machine(), s, this, parent, int_arg(a, 2))?;
            Ok(None)
        }),
    ])];

#[derive(Clone, Copy)]
pub struct Geometry {
    /// Parent-relative x.
    pub x: i32,
    /// Parent-relative y.
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn geometry(machine: &mut Machine, c: JRef) -> Result<Geometry, JavaFault> {
    Ok(Geometry {
        x: fget_i32(machine, c, "x")?,
        y: fget_i32(machine, c, "y")?,
        w: fget_i32(machine, c, "width")?,
        h: fget_i32(machine, c, "height")?,
    })
}

/// The default constructor's field values.
pub fn init(machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
    for f in ["visible", "enabled", "focusable"] {
        fset(machine, this, f, "Z", Value::Int(1))?;
    }
    Ok(())
}

fn init_native(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    init(c.machine(), recv(a, "Component.<init>")?)?;
    Ok(None)
}

pub fn int_field(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    Ok(Some(Value::Int(fget_i32(c.machine(), recv(a, name)?, name)?)))
}

pub fn bool_field(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    Ok(Some(Value::Int(fget_bool(c.machine(), recv(a, name)?, name)?)))
}

pub fn ref_field(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    Ok(Some(Value::Ref(fget_ref(c.machine(), recv(a, name)?, name)?)))
}

pub fn parent(machine: &mut Machine, c: JRef) -> Option<JRef> {
    fget_ref(machine, c, "parent").ok().filter(|p| !p.is_null())
}

/// The component itself and its ancestors, innermost first.
pub fn ancestry(machine: &mut Machine, c: JRef) -> Vec<JRef> {
    let mut out = vec![c];
    while let Some(p) = parent(machine, out[out.len() - 1]) {
        if out.len() > MAX_DEPTH {
            break;
        }
        out.push(p);
    }
    out
}

pub fn root_of(machine: &mut Machine, c: JRef) -> JRef {
    ancestry(machine, c).pop().unwrap_or(c)
}

/// Whether `c` is `root` or below it.
pub fn is_within(machine: &mut Machine, c: JRef, root: JRef) -> bool {
    ancestry(machine, c).contains(&root)
}

/// The children, front to back; empty for a non-container.
pub fn children(machine: &mut Machine, c: JRef) -> Vec<JRef> {
    list::items(machine, c, "children")
}

pub fn is_visible(machine: &mut Machine, c: JRef) -> bool {
    fget_bool(machine, c, "visible").unwrap_or(0) != 0
}

/// Whether the component and its ancestors are visible in a live scene.
pub fn is_showing(machine: &mut Machine, session: &Session, c: JRef) -> bool {
    ancestry(machine, c).into_iter().all(|a| is_visible(machine, a))
        && paint::scene_of(machine, session, c).is_some()
}

pub fn accepts_focus(machine: &mut Machine, c: JRef) -> bool {
    fget_bool(machine, c, "enabled").unwrap_or(0) != 0
        && matches!(machine.call_method(c, "isFocusTraversable", "()Z", &[]), Ok(Value::Int(1)))
        && list::items(machine, c, "children").is_empty()
}

/// The component's origin on the plane and the part its ancestors leave visible.
pub fn visible_bounds(machine: &mut Machine, c: JRef) -> ((i32, i32), Rect) {
    let mut origin = (0i32, 0i32);
    let mut clip = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    for a in ancestry(machine, c).into_iter().rev() {
        let Ok(g) = geometry(machine, a) else { continue };
        origin = (origin.0.saturating_add(g.x), origin.1.saturating_add(g.y));
        clip = clip.intersect(Rect::xywh(origin.0, origin.1, g.w, g.h));
    }
    (origin, clip)
}

fn get_bounds(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let g = geometry(c.machine(), recv(a, "Component.getBounds")?)?;
    Ok(Some(Value::Ref(geom::new_rectangle(c.machine(), g.x, g.y, g.w, g.h)?)))
}

fn get_bounds_into(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let target = ref_arg(a, 1);
    if target.is_null() {
        return get_bounds(a, c, s);
    }
    let g = geometry(c.machine(), recv(a, "Component.getBounds")?)?;
    geom::write_rect(c.machine(), target, g.x, g.y, g.w, g.h)?;
    Ok(Some(Value::Ref(target)))
}

fn get_size(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let g = geometry(c.machine(), recv(a, "Component.getSize")?)?;
    Ok(Some(Value::Ref(geom::new_dimension(c.machine(), g.w, g.h)?)))
}

fn get_size_into(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let target = ref_arg(a, 1);
    if target.is_null() {
        return get_size(a, c, s);
    }
    let g = geometry(c.machine(), recv(a, "Component.getSize")?)?;
    fset(c.machine(), target, "width", "I", Value::Int(g.w))?;
    fset(c.machine(), target, "height", "I", Value::Int(g.h))?;
    Ok(Some(Value::Ref(target)))
}

fn get_location(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let g = geometry(c.machine(), recv(a, "Component.getLocation")?)?;
    Ok(Some(Value::Ref(geom::new_point(c.machine(), g.x, g.y)?)))
}

fn call_set_bounds(
    c: &mut NativeCtx<'_>,
    _: &Session,
    this: JRef,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Ret {
    let args = [x, y, w, h].map(Value::Int);
    queue::call_void(c.machine(), this, "setBounds", "(IIII)V", &args)?;
    Ok(None)
}

fn set_bounds(
    c: &mut NativeCtx<'_>,
    s: &Session,
    this: JRef,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Ret {
    let machine = c.machine();
    let old = geometry(machine, this)?;
    if (old.x, old.y, old.w, old.h) == (x, y, w, h) {
        return Ok(None);
    }
    let showing = is_showing(machine, s, this);
    let before = visible_bounds(machine, this).1;
    for (name, v) in [("x", x), ("y", y), ("width", w), ("height", h)] {
        fset(machine, this, name, "I", Value::Int(v))?;
    }
    if (old.w, old.h) != (w, h) {
        queue::call_void(machine, this, "invalidate", "()V", &[])?;
    }
    if showing {
        paint::uncover(machine, s, this, before)?;
        repaint_all(machine, s, this)?;
    }
    let above = parent(machine, this).unwrap_or(JRef::NULL);
    if (old.w, old.h) != (w, h) {
        event::post_component_event(machine, s, this, event::COMPONENT_RESIZED)?;
        hierarchy_changed(machine, s, this, above, event::ANCESTOR_RESIZED)?;
    }
    if (old.x, old.y) != (x, y) {
        event::post_component_event(machine, s, this, event::COMPONENT_MOVED)?;
        hierarchy_changed(machine, s, this, above, event::ANCESTOR_MOVED)?;
        video::moved(machine, s, this)?;
    }
    Ok(None)
}

/// Change the visibility flag and update the plane.
pub fn set_visible(
    machine: &mut Machine,
    s: &Session,
    this: JRef,
    visible: bool,
) -> Result<(), JavaFault> {
    if is_visible(machine, this) == visible {
        return Ok(());
    }
    if visible {
        fset(machine, this, "visible", "Z", Value::Int(1))?;
        paint::expose(machine, s, this)?;
        focus::grant_wanted_focus(machine, s)?;
        event::post_component_event(machine, s, this, event::COMPONENT_SHOWN)?;
        return if is_showing(machine, s, this) { showing_changed(machine, s, this) } else { Ok(()) };
    }
    let showing = is_showing(machine, s, this);
    let area = visible_bounds(machine, this).1;
    focus::forget_focus(machine, s, this)?;
    fset(machine, this, "visible", "Z", Value::Int(0))?;
    event::post_component_event(machine, s, this, event::COMPONENT_HIDDEN)?;
    if showing {
        paint::uncover(machine, s, this, area)?;
        showing_changed(machine, s, this)?;
    }
    Ok(())
}

fn showing_changed(machine: &mut Machine, s: &Session, this: JRef) -> Result<(), JavaFault> {
    let above = parent(machine, this).unwrap_or(JRef::NULL);
    hierarchy_changed(machine, s, this, above, event::SHOWING_CHANGED)
}

/// Mark a component and its ancestors as needing layout.
pub fn invalidate(machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
    for a in ancestry(machine, this) {
        fset(machine, a, "valid", "Z", Value::Int(0))?;
    }
    Ok(())
}

fn mark_invalid(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    invalidate(c.machine(), recv(a, "Component.invalidate")?)?;
    Ok(None)
}

fn has_focus(a: &[Value], _: &mut NativeCtx<'_>, s: &Session) -> Ret {
    Ok(Some(Value::Int(focus::has_focus(s, recv(a, "Component.hasFocus")?) as i32)))
}

fn inherited(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    let this = recv(a, name)?;
    Ok(Some(Value::Ref(inherited_attr(c.machine(), this, name)?)))
}

/// An attribute of the component or its nearest ancestor that sets it.
pub fn inherited_attr(machine: &mut Machine, c: JRef, name: &str) -> Result<JRef, JavaFault> {
    for a in ancestry(machine, c) {
        let v = fget_ref(machine, a, name)?;
        if !v.is_null() {
            return Ok(v);
        }
    }
    Ok(JRef::NULL)
}

/// The component's font, falling back to the default.
pub fn font_of(machine: &mut Machine, s: &Session, c: JRef) -> Result<JRef, JavaFault> {
    let f = inherited_attr(machine, c, "font")?;
    if f.is_null() { font::default_font(machine, s) } else { Ok(f) }
}

fn set_attr(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, name: &str, desc: &str) -> Ret {
    let this = recv(a, name)?;
    fset(c.machine(), this, name, desc, Value::Ref(ref_arg(a, 1)))?;
    repaint_all(c.machine(), s, this)?;
    Ok(None)
}

fn get_graphics(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "Component.getGraphics")?;
    let machine = c.machine();
    if paint::scene_of(machine, s, this).is_none() {
        return Ok(Some(Value::Ref(JRef::NULL)));
    }
    let (origin, visible) = visible_bounds(machine, this);
    let plane = GuiState::lock(s).plane();
    let bounds = visible.intersect(plane.bounds());
    let state = GState::new(plane.screen().clone(), true, origin, bounds);
    Ok(Some(Value::Ref(graphics::new_for_component(machine, s, state, this)?)))
}

fn call_paint(a: &[Value], c: &mut NativeCtx<'_>) -> Ret {
    let this = recv(a, "Component.update")?;
    queue::call_void(c.machine(), this, "paint", "(Ljava/awt/Graphics;)V", &a[1..])?;
    Ok(None)
}

pub fn repaint_all(machine: &mut Machine, s: &Session, this: JRef) -> Result<(), JavaFault> {
    let g = geometry(machine, this)?;
    paint::repaint(machine, s, this, Rect::new(0, 0, g.w, g.h))
}

fn repaint_part(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, first: usize) -> Ret {
    let this = recv(a, "Component.repaint")?;
    let area = Rect::xywh(
        int_arg(a, first),
        int_arg(a, first + 1),
        int_arg(a, first + 2),
        int_arg(a, first + 3),
    );
    paint::repaint(c.machine(), s, this, area)?;
    Ok(None)
}

fn component_at(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "Component.getComponentAt")?;
    let (x, y) = (int_arg(a, 1), int_arg(a, 2));
    let machine = c.machine();
    let own = geometry(machine, this)?;
    if !Rect::new(0, 0, own.w, own.h).contains(Rect::xywh(x, y, 1, 1)) {
        return Ok(Some(Value::Ref(JRef::NULL)));
    }
    for child in children(machine, this) {
        let g = geometry(machine, child)?;
        let hit = Rect::xywh(g.x, g.y, g.w, g.h).contains(Rect::xywh(x, y, 1, 1));
        if hit && is_visible(machine, child) {
            return Ok(Some(Value::Ref(child)));
        }
    }
    Ok(Some(Value::Ref(this)))
}

/// Deliver a HAVi event if the component is of the kind that takes it.
fn process_havi_event(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "processHaviEvent")?, ref_arg(a, 1));
    let id = fget_i32(c.machine(), e, "id")?;
    if let Some((interface, name, desc)) = crate::havi::event::processor(id) {
        if c.value_assignable(&Value::Ref(this), interface)? {
            queue::call_void(c.machine(), this, name, desc, &a[1..])?;
        }
    }
    Ok(None)
}

/// Tell hierarchy listeners on and below a component; `change` is a set of
/// `HierarchyEvent` flags, or the id of an ancestor event.
fn hierarchy_changed(
    machine: &mut Machine,
    s: &Session,
    changed: JRef,
    parent: JRef,
    change: i32,
) -> Result<(), JavaFault> {
    if !GuiState::lock(s).hierarchy_watched {
        return Ok(());
    }
    let args = [Value::Ref(changed), Value::Ref(parent), Value::Int(change)];
    machine
        .invoke_static("java/awt/Hierarchy", "changed", "(Ljava/awt/Component;Ljava/awt/Container;I)V", &args)
        .map(|_| ())
        .map_err(crate::natutil::jf)
}
