//! `HSceneFactory` and `HSceneTemplate`: getting a scene and placing it.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::geometry;
use crate::awt::{geom, list};
use crate::awt2d::geom::Rect;
use crate::gui::{self, GuiState};
use crate::natutil::{alloc, fget_f32, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{constant, field, int, m, stat, ClassDef, Ret};
use crate::app::context;

use super::scene::{self, SCENE};
use super::{modes, order};

const FACTORY: &str = "org/havi/ui/HSceneFactory";
const TEMPLATE: &str = "org/havi/ui/HSceneTemplate";
const PIXEL_DIMENSION: i32 = 1;
const PIXEL_LOCATION: i32 = 2;
const SCREEN_DIMENSION: i32 = 4;
const SCREEN_LOCATION: i32 = 8;
const PREFERRED: i32 = 2;
const UNNECESSARY: i32 = 3;

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(FACTORY, "java/lang/Object").methods(&[
        stat("getInstance", "()Lorg/havi/ui/HSceneFactory;", |_, c, s| {
            Ok(Some(Value::Ref(gui::singleton(c.machine(), s, FACTORY)?)))
        }),
        m("getDefaultHScene", "()Lorg/havi/ui/HScene;", default_scene),
        m("getDefaultHScene", "(Lorg/havi/ui/HScreen;)Lorg/havi/ui/HScene;", default_scene),
        m("getFullScreenScene", "(Lorg/havi/ui/HGraphicsDevice;)Lorg/havi/ui/HScene;", default_scene),
        m("getBestScene", "(Lorg/havi/ui/HSceneTemplate;)Lorg/havi/ui/HScene;", |a, c, s| {
            let area = placement(c.machine(), s, ref_arg(a, 1), full_screen(s))?;
            Ok(Some(Value::Ref(scene_at(c, s, area)?)))
        }),
        m("getBestSceneTemplate", "(Lorg/havi/ui/HSceneTemplate;)Lorg/havi/ui/HSceneTemplate;", |a, c, s| {
            let area = placement(c.machine(), s, ref_arg(a, 1), full_screen(s))?;
            Ok(Some(Value::Ref(describe(c.machine(), s, area)?)))
        }),
        m("resizeScene", "(Lorg/havi/ui/HScene;Lorg/havi/ui/HSceneTemplate;)Lorg/havi/ui/HSceneTemplate;", resize),
        m("dispose", "(Lorg/havi/ui/HScene;)V", |a, c, s| {
            if !ref_arg(a, 1).is_null() {
                scene::dispose(c.machine(), s, ref_arg(a, 1))?;
            }
            Ok(None)
        }),
    ]),
    ClassDef::class(TEMPLATE, "java/lang/Object")
        .fields(&[
            int("REQUIRED", 1),
            int("PREFERRED", 2),
            int("UNNECESSARY", 3),
            constant("LARGEST_PIXEL_DIMENSION", "Ljava/awt/Dimension;"),
            int("GRAPHICS_CONFIGURATION", 0),
            int("SCENE_PIXEL_DIMENSION", PIXEL_DIMENSION),
            int("SCENE_PIXEL_LOCATION", PIXEL_LOCATION),
            int("SCENE_SCREEN_DIMENSION", SCREEN_DIMENSION),
            int("SCENE_SCREEN_LOCATION", SCREEN_LOCATION),
            field("objects", "[Ljava/lang/Object;"),
            field("priorities", "[I"),
        ])
        .clinit(|c| {
            let d = geom::new_dimension(c.machine(), -1, -1)?;
            c.set_static(TEMPLATE, "LARGEST_PIXEL_DIMENSION", "Ljava/awt/Dimension;", Value::Ref(d))
        })
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                init_template(c.machine(), recv(a, "HSceneTemplate.<init>")?)?;
                Ok(None)
            }),
            m("setPreference", "(ILjava/lang/Object;I)V", |a, c, _| {
                let this = recv(a, "HSceneTemplate.setPreference")?;
                prefer(c.machine(), this, int_arg(a, 1), ref_arg(a, 2), int_arg(a, 3))?;
                Ok(None)
            }),
            m("getPreferenceObject", "(I)Ljava/lang/Object;", |a, c, _| {
                let o = preference(c.machine(), recv(a, "getPreferenceObject")?, int_arg(a, 1))?;
                Ok(Some(Value::Ref(o)))
            }),
            m("getPreferencePriority", "(I)I", |a, c, _| {
                let i = slot(int_arg(a, 1))?;
                let p = fget_ref(c.machine(), recv(a, "getPreferencePriority")?, "priorities")?;
                Ok(Some(Value::Int(list::read_ints(c.machine(), p, i as i32, 1)?[0])))
            }),
        ]),
];

fn full_screen(s: &Session) -> [i32; 4] {
    let (w, h) = gui::screen_size(s);
    [0, 0, w, h]
}

fn default_scene(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    Ok(Some(Value::Ref(scene_at(c, s, full_screen(s))?)))
}

/// The calling application's scene. There is one for each; the area is that of a new one.
fn scene_at(c: &mut NativeCtx<'_>, s: &Session, area: [i32; 4]) -> Result<JRef, JavaFault> {
    let owner = context::current(c.machine(), s);
    let known = GuiState::lock(s).scenes().iter().find(|e| e.context == owner).map(|e| e.scene);
    if let Some(scene) = known {
        return Ok(scene);
    }
    let scene = alloc(c.machine(), SCENE)?;
    scene::init(c.machine(), scene)?;
    for (name, v) in ["x", "y", "width", "height"].into_iter().zip(area) {
        fset(c.machine(), scene, name, "I", Value::Int(v))?;
    }
    gui::add_scene(c.machine(), s, scene, owner)?;
    Ok(scene)
}

fn slot(preference: i32) -> Result<usize, JavaFault> {
    [0, 1, 2, 4, 8].iter().position(|p| *p == preference).ok_or_else(|| {
        JavaFault::IllegalArgumentException { what: format!("scene preference {preference}") }
    })
}

fn init_template(machine: &mut Machine, t: JRef) -> Result<(), JavaFault> {
    list::set(machine, t, "objects", &[JRef::NULL; 5])?;
    let p = list::new_int_array(machine, &[3; 5])?;
    fset(machine, t, "priorities", "[I", Value::Ref(p))
}

fn prefer(
    machine: &mut Machine,
    t: JRef,
    preference: i32,
    value: JRef,
    priority: i32,
) -> Result<(), JavaFault> {
    let i = slot(preference)? as i32;
    let objects = fget_ref(machine, t, "objects")?;
    machine.set_ref_slot(objects, i as u32, value)?;
    let p = fget_ref(machine, t, "priorities")?;
    list::write_ints(machine, p, i, &[priority])
}

fn preference(machine: &mut Machine, t: JRef, preference: i32) -> Result<JRef, JavaFault> {
    let objects = fget_ref(machine, t, "objects")?;
    machine.ref_slot(objects, slot(preference)? as u32)
}

/// The value of a preference that matters to the application.
fn wish(machine: &mut Machine, t: JRef, code: i32) -> Result<Option<JRef>, JavaFault> {
    let value = preference(machine, t, code)?;
    let priorities = fget_ref(machine, t, "priorities")?;
    let priority = list::read_ints(machine, priorities, slot(code)? as i32, 1)?[0];
    Ok(Some(value).filter(|v| !v.is_null() && priority != UNNECESSARY))
}

/// Where a scene goes that is at `area` until the template, which may be null, says
/// otherwise; never off the screen.
fn placement(
    machine: &mut Machine,
    s: &Session,
    t: JRef,
    area: [i32; 4],
) -> Result<[i32; 4], JavaFault> {
    if t.is_null() {
        return Ok(area);
    }
    let (sw, sh) = gui::screen_size(s);
    let near = |share: f32, size: i32| (share * size as f32).round() as i32;
    let [mut x, mut y, mut w, mut h] = area;
    if let Some(at) = wish(machine, t, SCREEN_LOCATION)? {
        (x, y) = (near(fget_f32(machine, at, "x")?, sw), near(fget_f32(machine, at, "y")?, sh));
    }
    if let Some(at) = wish(machine, t, PIXEL_LOCATION)? {
        (x, y) = (fget_i32(machine, at, "x")?, fget_i32(machine, at, "y")?);
    }
    if let Some(size) = wish(machine, t, SCREEN_DIMENSION)? {
        w = near(fget_f32(machine, size, "width")?, sw);
        h = near(fget_f32(machine, size, "height")?, sh);
    }
    if let Some(size) = wish(machine, t, PIXEL_DIMENSION)? {
        (w, h) = (fget_i32(machine, size, "width")?, fget_i32(machine, size, "height")?);
        if w < 0 || h < 0 {
            (w, h) = (sw, sh);
        }
    }
    let fit = Rect::xywh(x, y, w, h).intersect(Rect::new(0, 0, sw, sh));
    Ok([fit.x0, fit.y0, fit.width(), fit.height()])
}

fn describe(machine: &mut Machine, s: &Session, [x, y, w, h]: [i32; 4]) -> Result<JRef, JavaFault> {
    let t = alloc(machine, TEMPLATE)?;
    init_template(machine, t)?;
    let device = gui::singleton(machine, s, "org/havi/ui/HGraphicsDevice")?;
    let config = modes::current(machine, device)?;
    prefer(machine, t, 0, config, PREFERRED)?;
    let size = geom::new_dimension(machine, w, h)?;
    prefer(machine, t, PIXEL_DIMENSION, size, PREFERRED)?;
    let at = geom::new_point(machine, x, y)?;
    prefer(machine, t, PIXEL_LOCATION, at, PREFERRED)?;
    let (sw, sh) = gui::screen_size(s);
    for (code, class, names, share) in [
        (SCREEN_DIMENSION, "org/havi/ui/HScreenDimension", ["width", "height"], (w, h)),
        (SCREEN_LOCATION, "org/havi/ui/HScreenPoint", ["x", "y"], (x, y)),
    ] {
        let o = alloc(machine, class)?;
        fset(machine, o, names[0], "F", Value::Float(share.0 as f32 / sw as f32))?;
        fset(machine, o, names[1], "F", Value::Float(share.1 as f32 / sh as f32))?;
        prefer(machine, t, code, o, PREFERRED)?;
    }
    Ok(t)
}

/// The template a scene as it is now would come from.
pub fn template_of(c: &mut NativeCtx<'_>, s: &Session, scene: JRef) -> Result<JRef, JavaFault> {
    let g = geometry(c.machine(), scene)?;
    describe(c.machine(), s, [g.x, g.y, g.w, g.h])
}

fn resize(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (scene, t) = (ref_arg(a, 1), ref_arg(a, 2));
    if scene.is_null() || t.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    if !gui::is_scene(s, scene) {
        return Err(JavaFault::IllegalStateException { what: "disposed HScene".into() });
    }
    let g = geometry(c.machine(), scene)?;
    let area = placement(c.machine(), s, t, [g.x, g.y, g.w, g.h])?;
    order::set_bounds(c, scene, area)?;
    Ok(Some(Value::Ref(template_of(c, s, scene)?)))
}
