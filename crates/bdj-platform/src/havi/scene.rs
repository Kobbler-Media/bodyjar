use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::{self, geometry, int_field, ref_field};
use crate::awt::{event, geom, list};
use crate::gui::{self, focus, paint, queue, GuiState};
use crate::natutil::{alloc, fget_bool, fget_i32, fget_ref, fset, int_arg, recv, ref_arg, set_source};
use crate::session::Session;
use crate::table::{field, int, m, prot, zero, ClassDef, Ret};

use super::{factory, order};

pub const SCENE: &str = "org/havi/ui/HScene";
/// Set while `setActive(false)` keeps the focus out.
pub const UNFOCUSABLE: &str = "unfocusable";
const WINDOW_DEACTIVATED: i32 = 206;
const WINDOW_EVENT: &str = "(Ljava/awt/event/WindowEvent;)V";
const IMAGE: &str = "Ljava/awt/Image;";
const FILL: i32 = 1;

pub static CLASSES: [ClassDef; 1] = [
    ClassDef::class(SCENE, "java/awt/Container")
        .implements(&["org/havi/ui/HComponentOrdering"])
        .fields(&[
            int("NO_BACKGROUND_FILL", 0),
            int("BACKGROUND_FILL", FILL),
            int("IMAGE_NONE", 0),
            int("IMAGE_STRETCH", 1),
            int("IMAGE_CENTER", 2),
            int("IMAGE_TILE", 3),
            field("backgroundMode", "I"),
            field("image", IMAGE),
            field("imageMode", "I"),
            field(UNFOCUSABLE, "Z"),
            field("shortcutsOff", "Z"),
            field("shortcutKeys", "[I"),
            field("shortcutActions", "[Ljava/lang/Object;"),
            field("keyEvents", "Lorg/havi/ui/event/HEventGroup;"),
            field("windowListeners", "[Ljava/lang/Object;"),
        ])
        .with(&[&order::ORDERING])
        .methods(&[
            prot("<init>", "()V", |a, c, _| {
                init(c.machine(), recv(a, "HScene.<init>")?)?;
                Ok(None)
            }),
            m("paint", "(Ljava/awt/Graphics;)V", paint_scene),
            m("isDoubleBuffered", "()Z", zero),
            m("isOpaque", "()Z", |a, c, _| {
                let filled = fget_i32(c.machine(), recv(a, "HScene.isOpaque")?, "backgroundMode")? == FILL;
                Ok(Some(Value::Int(filled as i32)))
            }),
            m("isFocusTraversable", "()Z", zero),
            m("getComponentZOrder", "(Ljava/awt/Component;)I", |a, c, _| {
                let kids = component::children(c.machine(), recv(a, "getComponentZOrder")?);
                let i = kids.iter().position(|k| *k == ref_arg(a, 1)).map_or(-1, |i| i as i32);
                Ok(Some(Value::Int(i)))
            }),
            m("setComponentZOrder", "(Ljava/awt/Component;I)V", order::set_index),
            m("setVisible", "(Z)V", |a, c, s| {
                component::set_visible(c.machine(), s, recv(a, "HScene.setVisible")?, int_arg(a, 1) != 0)?;
                Ok(None)
            }),
            m("show", "()V", |a, c, s| {
                let this = recv(a, "HScene.show")?;
                gui::raise_scene(s, this);
                queue::call_void(c.machine(), this, "setVisible", "(Z)V", &[Value::Int(1)])?;
                component::repaint_all(c.machine(), s, this)?;
                Ok(None)
            }),
            m("setActive", "(Z)V", set_active),
            m("dispose", "()V", |a, c, s| {
                dispose(c.machine(), s, recv(a, "HScene.dispose")?)?;
                Ok(None)
            }),
            m("getFocusOwner", "()Ljava/awt/Component;", |a, c, s| {
                let this = recv(a, "HScene.getFocusOwner")?;
                let owner = GuiState::lock(s).focus();
                Ok(focus::opt_ref(owner.filter(|o| component::is_within(c.machine(), *o, this))))
            }),
            m("getBackgroundMode", "()I", |a, c, _| int_field(a, c, "backgroundMode")),
            m("setBackgroundMode", "(I)V", |a, c, s| set_mode(a, c, s, "backgroundMode", 1)),
            m("getBackgroundImage", "()Ljava/awt/Image;", |a, c, _| ref_field(a, c, "image")),
            m("setBackgroundImage", "(Ljava/awt/Image;)V", |a, c, s| {
                let this = recv(a, "HScene.setBackgroundImage")?;
                fset(c.machine(), this, "image", IMAGE, Value::Ref(ref_arg(a, 1)))?;
                component::repaint_all(c.machine(), s, this)?;
                Ok(None)
            }),
            m("getRenderMode", "()I", |a, c, _| int_field(a, c, "imageMode")),
            m("setRenderMode", "(I)Z", |a, c, s| {
                let known = (0..=3).contains(&int_arg(a, 1));
                if known {
                    set_mode(a, c, s, "imageMode", 3)?;
                }
                Ok(Some(Value::Int(known as i32)))
            }),
            m("addShortcut", "(ILorg/havi/ui/HActionable;)Z", add_shortcut),
            m("removeShortcut", "(I)V", |a, c, _| {
                let this = recv(a, "HScene.removeShortcut")?;
                let mut all = shortcuts(c.machine(), this)?;
                all.retain(|s| s.0 != int_arg(a, 1));
                store_shortcuts(c.machine(), this, &all)?;
                Ok(None)
            }),
            m("getShortcutComponent", "(I)Lorg/havi/ui/HActionable;", |a, c, _| {
                let all = shortcuts(c.machine(), recv(a, "HScene.getShortcutComponent")?)?;
                Ok(focus::opt_ref(all.iter().find(|s| s.0 == int_arg(a, 1)).map(|s| s.1)))
            }),
            m("getShortcutKeycode", "(Lorg/havi/ui/HActionable;)I", |a, c, _| {
                let all = shortcuts(c.machine(), recv(a, "HScene.getShortcutKeycode")?)?;
                let key = all.iter().find(|s| s.1 == ref_arg(a, 1)).map_or(0, |s| s.0);
                Ok(Some(Value::Int(key)))
            }),
            m("getAllShortcutKeycodes", "()[I", |a, c, _| {
                let all = shortcuts(c.machine(), recv(a, "HScene.getAllShortcutKeycodes")?)?;
                let keys: Vec<i32> = all.iter().map(|s| s.0).collect();
                Ok(Some(Value::Ref(list::new_int_array(c.machine(), &keys)?)))
            }),
            m("enableShortcuts", "(Z)V", |a, c, _| {
                let off = Value::Int((int_arg(a, 1) == 0) as i32);
                fset(c.machine(), recv(a, "HScene.enableShortcuts")?, "shortcutsOff", "Z", off)?;
                Ok(None)
            }),
            m("isEnableShortcuts", "()Z", |a, c, _| {
                let off = fget_bool(c.machine(), recv(a, "HScene.isEnableShortcuts")?, "shortcutsOff")?;
                Ok(Some(Value::Int((off == 0) as i32)))
            }),
            m("setKeyEvents", "(Lorg/havi/ui/event/HEventGroup;)V", |a, c, _| {
                let this = recv(a, "HScene.setKeyEvents")?;
                fset(c.machine(), this, "keyEvents", "Lorg/havi/ui/event/HEventGroup;", Value::Ref(ref_arg(a, 1)))?;
                Ok(None)
            }),
            m("getKeyEvents", "()Lorg/havi/ui/event/HEventGroup;", |a, c, _| ref_field(a, c, "keyEvents")),
            m("addWindowListener", "(Ljava/awt/event/WindowListener;)V", |a, c, _| {
                list::add(c.machine(), recv(a, "addWindowListener")?, "windowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m("removeWindowListener", "(Ljava/awt/event/WindowListener;)V", |a, c, _| {
                list::remove(c.machine(), recv(a, "removeWindowListener")?, "windowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            prot("processWindowEvent", "(Ljava/awt/event/WindowEvent;)V", |a, c, _| {
                event::fire(a, c, "windowListeners", event::WINDOW)
            }),
            m("getPixelCoordinatesHScreenRectangle", "(Ljava/awt/Rectangle;)Lorg/havi/ui/HScreenRectangle;", |a, c, s| {
                let own = geometry(c.machine(), recv(a, "getPixelCoordinatesHScreenRectangle")?)?;
                let (x, y, w, h) = geom::read_rect(c.machine(), ref_arg(a, 1))?;
                let at = [x.saturating_add(own.x), y.saturating_add(own.y), w, h];
                Ok(Some(Value::Ref(super::shapes::screen_rect(c.machine(), s, at)?)))
            }),
            m("getSceneTemplate", "()Lorg/havi/ui/HSceneTemplate;", |a, c, s| {
                let this = recv(a, "HScene.getSceneTemplate")?;
                Ok(Some(Value::Ref(factory::template_of(c, s, this)?)))
            }),
        ]),
];

pub fn init(machine: &mut Machine, this: JRef) -> Result<(), JavaFault> {
    component::init(machine, this)?;
    fset(machine, this, "visible", "Z", Value::Int(0))
}

/// Remove a scene, everything in it and everything it left on the plane.
pub fn dispose(machine: &mut Machine, s: &Session, scene: JRef) -> Result<(), JavaFault> {
    if !gui::is_scene(s, scene) {
        return Ok(());
    }
    let area = component::visible_bounds(machine, scene).1;
    component::set_visible(machine, s, scene, false)?;
    for child in component::children(machine, scene) {
        fset(machine, child, "parent", "Ljava/awt/Container;", Value::Ref(JRef::NULL))?;
    }
    list::set(machine, scene, "children", &[])?;
    fset(machine, scene, "image", IMAGE, Value::Ref(JRef::NULL))?;
    // An application may have drawn without ever showing its scene.
    paint::erase(s, area);
    gui::remove_scene(s, scene);
    Ok(())
}

fn set_active(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, on) = (recv(a, "HScene.setActive")?, int_arg(a, 1) != 0);
    let machine = c.machine();
    fset(machine, this, UNFOCUSABLE, "Z", Value::Int(!on as i32))?;
    let owner = GuiState::lock(s).focus();
    if on || !owner.is_some_and(|o| component::is_within(machine, o, this)) {
        return Ok(None);
    }
    focus::forget_focus(machine, s, this)?;
    let e = alloc(machine, "java/awt/event/WindowEvent")?;
    set_source(machine, e, this)?;
    fset(machine, e, "id", "I", Value::Int(WINDOW_DEACTIVATED))?;
    queue::call_void(machine, this, "processWindowEvent", WINDOW_EVENT, &[Value::Ref(e)])?;
    Ok(None)
}

fn set_mode(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, name: &str, max: i32) -> Ret {
    let mode = int_arg(a, 1);
    if !(0..=max).contains(&mode) {
        return Err(JavaFault::IllegalArgumentException { what: format!("{name} {mode}") });
    }
    let this = recv(a, name)?;
    fset(c.machine(), this, name, "I", Value::Int(mode))?;
    component::repaint_all(c.machine(), s, this)?;
    Ok(None)
}

fn paint_scene(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g) = (recv(a, "HScene.paint")?, ref_arg(a, 1));
    let machine = c.machine();
    let own = geometry(machine, this)?;
    if fget_i32(machine, this, "backgroundMode")? == FILL {
        let bg = component::inherited_attr(machine, this, "background")?;
        queue::call_void(machine, g, "setColor", "(Ljava/awt/Color;)V", &[Value::Ref(bg)])?;
        let args = [0, 0, own.w, own.h].map(Value::Int);
        queue::call_void(machine, g, "fillRect", "(IIII)V", &args)?;
    }
    let img = fget_ref(machine, this, "image")?;
    let mode = fget_i32(machine, this, "imageMode")?;
    if !img.is_null() && mode != 0 {
        paint_background(c, s, g, img, mode, own)?;
    }
    order::paint_super(a, c, s)?;
    Ok(None)
}

fn paint_background(
    c: &mut NativeCtx<'_>,
    s: &Session,
    g: JRef,
    img: JRef,
    mode: i32,
    own: component::Geometry,
) -> Result<(), JavaFault> {
    let Some(r) = crate::awt::image::drawable(c, s, img)? else { return Ok(()) };
    let none = Value::Ref(JRef::NULL);
    let mut at = |x: i32, y: i32, w: i32, h: i32| {
        let args =
            [Value::Ref(img), Value::Int(x), Value::Int(y), Value::Int(w), Value::Int(h), none.clone()];
        let desc = "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z";
        c.call_method(g, "drawImage", desc, &args).map(|_| ())
    };
    match mode {
        1 => at(0, 0, own.w, own.h),
        2 => at((own.w - r.width) / 2, (own.h - r.height) / 2, r.width, r.height),
        _ => {
            for y in (0..own.h).step_by(r.height.max(1) as usize) {
                for x in (0..own.w).step_by(r.width.max(1) as usize) {
                    at(x, y, r.width, r.height)?;
                }
            }
            Ok(())
        }
    }
}

/// The scene's shortcuts as `(key code, component)`.
pub fn shortcuts(machine: &mut Machine, scene: JRef) -> Result<Vec<(i32, JRef)>, JavaFault> {
    let actions = list::items(machine, scene, "shortcutActions");
    if actions.is_empty() {
        return Ok(Vec::new());
    }
    let keys = fget_ref(machine, scene, "shortcutKeys")?;
    let keys = list::read_ints(machine, keys, 0, actions.len() as i32)?;
    Ok(keys.into_iter().zip(actions).collect())
}

fn store_shortcuts(
    machine: &mut Machine,
    scene: JRef,
    all: &[(i32, JRef)],
) -> Result<(), JavaFault> {
    let keys: Vec<i32> = all.iter().map(|s| s.0).collect();
    let actions: Vec<JRef> = all.iter().map(|s| s.1).collect();
    let keys = list::new_int_array(machine, &keys)?;
    fset(machine, scene, "shortcutKeys", "[I", Value::Ref(keys))?;
    list::set(machine, scene, "shortcutActions", &actions)
}

fn add_shortcut(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, key, act) = (recv(a, "HScene.addShortcut")?, int_arg(a, 1), ref_arg(a, 2));
    let machine = c.machine();
    if key == 0 || act.is_null() || !component::is_within(machine, act, this) {
        return Ok(Some(Value::Int(0)));
    }
    let mut all = shortcuts(machine, this)?;
    all.retain(|s| s.0 != key && s.1 != act);
    all.push((key, act));
    store_shortcuts(machine, this, &all)?;
    Ok(Some(Value::Int(1)))
}
