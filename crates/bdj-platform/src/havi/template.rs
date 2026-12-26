//! Matching `HScreenConfigTemplate` preferences with configurations.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::{geom, list};
use crate::natutil::{alloc, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, ClassDef, Method, Ret};

use super::shapes::new_screen_rect;

const TEMPLATE: &str = "org/havi/ui/HScreenConfigTemplate";

const REQUIRED: i32 = 1;
const DONT_CARE: i32 = 3;
const ASPECT: i32 = 7;
const RESOLUTION: i32 = 8;
const SCREEN_AREA: i32 = 9;
/// Preference codes run up to the 3D and UHD extensions.
const PREFERENCES: usize = 32;
const SD_LINES: [i32; 2] = [480, 576];
/// The preferences every configuration of a kind of device meets.
const FEATURES: [(&str, &[i32]); 3] =
    [("HBackground", &[10, 11]), ("HGraphics", &[12, 13, 14]), ("HVideo", &[15])];

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::abstract_class(TEMPLATE, "java/lang/Object")
        .fields(&[
            int("REQUIRED", 1),
            int("PREFERRED", 2),
            int("DONT_CARE", DONT_CARE),
            int("PREFERRED_NOT", 4),
            int("REQUIRED_NOT", 5),
            int("ZERO_BACKGROUND_IMPACT", 1),
            int("ZERO_GRAPHICS_IMPACT", 2),
            int("ZERO_VIDEO_IMPACT", 3),
            int("INTERLACED_DISPLAY", 4),
            int("FLICKER_FILTERING", 5),
            int("VIDEO_GRAPHICS_PIXEL_ALIGNED", 6),
            int("PIXEL_ASPECT_RATIO", ASPECT),
            int("PIXEL_RESOLUTION", RESOLUTION),
            int("SCREEN_RECTANGLE", SCREEN_AREA),
            field("objects", "[Ljava/lang/Object;"),
            field("priorities", "[I"),
        ])
        .methods(&[
            m("<init>", "()V", init_template),
            m("setPreference", "(II)V", |a, c, _| {
                prefer(c.machine(), recv(a, "setPreference")?, int_arg(a, 1), None, int_arg(a, 2))?;
                Ok(None)
            }),
            m("setPreference", "(ILjava/lang/Object;I)V", |a, c, _| {
                let this = recv(a, "setPreference")?;
                prefer(c.machine(), this, int_arg(a, 1), Some(ref_arg(a, 2)), int_arg(a, 3))?;
                Ok(None)
            }),
            m("getPreferencePriority", "(I)I", |a, c, _| {
                let this = recv(a, "getPreferencePriority")?;
                Ok(Some(Value::Int(priority(c.machine(), this, int_arg(a, 1))?)))
            }),
            m("getPreferenceObject", "(I)Ljava/lang/Object;", |a, c, _| {
                let this = recv(a, "getPreferenceObject")?;
                Ok(Some(Value::Ref(object(c.machine(), this, int_arg(a, 1))?)))
            }),
        ]),
    ClassDef::class("org/havi/ui/HGraphicsConfigTemplate", TEMPLATE)
        .fields(&[int("VIDEO_MIXING", 12), int("MATTE_SUPPORT", 13), int("IMAGE_SCALING_SUPPORT", 14)])
        .methods(&members("(Lorg/havi/ui/HGraphicsConfiguration;)Z")),
    ClassDef::class("org/havi/ui/HVideoConfigTemplate", TEMPLATE)
        .fields(&[int("GRAPHICS_MIXING", 15), int("KEEP_RESOLUTION", 16)])
        .methods(&members("(Lorg/havi/ui/HVideoConfiguration;)Z")),
    ClassDef::class("org/havi/ui/HBackgroundConfigTemplate", TEMPLATE)
        .fields(&[int("CHANGEABLE_SINGLE_COLOR", 10), int("STILL_IMAGE", 11)])
        .methods(&members("(Lorg/havi/ui/HBackgroundConfiguration;)Z")),
];

pub fn init_template(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    fill_template(c.machine(), recv(a, "HScreenConfigTemplate.<init>")?)?;
    Ok(None)
}

fn fill_template(machine: &mut Machine, t: JRef) -> Result<(), JavaFault> {
    list::set(machine, t, "objects", &[JRef::NULL; PREFERENCES])?;
    let p = list::new_int_array(machine, &[DONT_CARE; PREFERENCES])?;
    fset(machine, t, "priorities", "[I", Value::Ref(p))
}

fn check_preference(preference: i32) -> Result<(), JavaFault> {
    if (1..PREFERENCES as i32).contains(&preference) {
        return Ok(());
    }
    Err(JavaFault::IllegalArgumentException { what: "invalid preference".into() })
}

fn prefer(
    machine: &mut Machine,
    t: JRef,
    preference: i32,
    value: Option<JRef>,
    priority: i32,
) -> Result<(), JavaFault> {
    check_preference(preference)?;
    if !(1..=5).contains(&priority) {
        return Err(JavaFault::IllegalArgumentException { what: "invalid priority".into() });
    }
    if let Some(v) = value {
        let objects = fget_ref(machine, t, "objects")?;
        machine.set_ref_slot(objects, preference as u32, v)?;
    }
    let p = fget_ref(machine, t, "priorities")?;
    list::write_ints(machine, p, preference, &[priority])
}

fn priority(machine: &mut Machine, t: JRef, preference: i32) -> Result<i32, JavaFault> {
    check_preference(preference)?;
    let p = fget_ref(machine, t, "priorities")?;
    Ok(list::read_ints(machine, p, preference, 1)?[0])
}

fn object(machine: &mut Machine, t: JRef, preference: i32) -> Result<JRef, JavaFault> {
    check_preference(preference)?;
    let o = fget_ref(machine, t, "objects")?;
    machine.ref_slot(o, preference as u32)
}

/// The template that picks a configuration.
pub fn template_for(a: &[Value], c: &mut NativeCtx<'_>, class: &str) -> Ret {
    Ok(Some(Value::Ref(describe(c.machine(), recv(a, "getConfigTemplate")?, class)?)))
}

/// A template of a class describing a configuration.
pub fn describe(machine: &mut Machine, config: JRef, class: &str) -> Result<JRef, JavaFault> {
    let t = alloc(machine, class)?;
    fill_template(machine, t)?;
    for (code, x, y) in [(RESOLUTION, "width", "height"), (ASPECT, "aspectX", "aspectY")] {
        let (x, y) = (fget_i32(machine, config, x)?, fget_i32(machine, config, y)?);
        let d = geom::new_dimension(machine, x, y)?;
        prefer(machine, t, code, Some(d), REQUIRED)?;
    }
    let whole = new_screen_rect(machine, [0.0, 0.0, 1.0, 1.0])?;
    prefer(machine, t, SCREEN_AREA, Some(whole), REQUIRED)?;
    let features = FEATURES.iter().find(|f| class.contains(f.0)).map_or(&[][..], |f| f.1);
    for code in features {
        prefer(machine, t, *code, None, REQUIRED)?;
    }
    Ok(t)
}

/// Whether an aspect ratio given for the pixels is the shape of a screen the lines can fill;
/// Blu-ray applications name either.
fn fills_screen(ratio: (i32, i32), lines: i32) -> bool {
    ratio == (16, 9) || ratio == (4, 3) && SD_LINES.contains(&lines)
}

/// How well a configuration fits a template; `None` when a requirement fails.
pub fn score(machine: &mut Machine, t: JRef, config: JRef) -> Result<Option<i32>, JavaFault> {
    let mut total = 0;
    for (code, x, y) in [(RESOLUTION, "width", "height"), (ASPECT, "aspectX", "aspectY")] {
        let want = object(machine, t, code)?;
        if want.is_null() {
            continue;
        }
        let want = (fget_i32(machine, want, "width")?, fget_i32(machine, want, "height")?);
        let have = (fget_i32(machine, config, x)?, fget_i32(machine, config, y)?);
        let same = want == have
            || code == ASPECT && fills_screen(want, fget_i32(machine, config, "height")?);
        match (priority(machine, t, code)?, same) {
            (1, false) | (5, true) => return Ok(None),
            (1 | 2, true) | (4 | 5, false) => total += 1,
            _ => {}
        }
    }
    // Every mode is progressive and unfiltered.
    for code in [4, 5] {
        if priority(machine, t, code)? == 1 {
            return Ok(None);
        }
    }
    Ok(Some(total))
}

fn is_supported(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, config) = (recv(a, "isConfigSupported")?, ref_arg(a, 1));
    let ok = !config.is_null() && score(c.machine(), this, config)?.is_some();
    Ok(Some(Value::Int(ok as i32)))
}

const fn members(is_config_supported: &'static str) -> [Method; 2] {
    [m("<init>", "()V", init_template), m("isConfigSupported", is_config_supported, is_supported)]
}

/// The resolution and pixel aspect ratio a template asks for, where it names them.
pub fn wanted_mode(machine: &mut Machine, t: JRef) -> Result<[Option<(i32, i32)>; 2], JavaFault> {
    let mut out = [None; 2];
    for (o, code) in out.iter_mut().zip([RESOLUTION, ASPECT]) {
        let want = object(machine, t, code)?;
        if !want.is_null() {
            *o = Some((fget_i32(machine, want, "width")?, fget_i32(machine, want, "height")?));
        }
    }
    Ok(out)
}
