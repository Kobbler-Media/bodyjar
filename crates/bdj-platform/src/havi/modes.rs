//! The configurations of a screen device, choosing among them and switching.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::{color, list};
use crate::gui::{self, queue};
use crate::natutil::{alloc, fget_i32, fget_ref, fset, recv, ref_arg, set_source};
use crate::session::Session;
use crate::table::Ret;

use super::fields::is_a;
use super::{backdrop, template};

/// The descriptor of `HScreenConfigurationListener.report`.
pub const REPORT: &str = "(Lorg/havi/ui/event/HScreenConfigurationEvent;)V";

/// Every device's resolutions with their pixel aspect ratios; the first is the default.
pub const MODES: [[i32; 4]; 5] = [
    [1920, 1080, 1, 1],
    [1280, 720, 1, 1],
    [960, 540, 1, 1],
    [720, 576, 64, 45],
    [720, 480, 32, 27],
];

/// Give a configuration its resolution and pixel aspect ratio.
pub fn set_mode(machine: &mut Machine, config: JRef, mode: [i32; 4]) -> Result<(), JavaFault> {
    for (n, v) in ["width", "height", "aspectX", "aspectY"].into_iter().zip(mode) {
        fset(machine, config, n, "I", Value::Int(v))?;
    }
    Ok(())
}

/// A device's configurations, created on first use.
pub fn configs(machine: &mut Machine, device: JRef) -> Result<Vec<JRef>, JavaFault> {
    let known = list::items(machine, device, "configs");
    if !known.is_empty() {
        return Ok(known);
    }
    let class = machine.runtime_type_name(device)?.replace('.', "/").replace("Device", "Configuration");
    let background = class == backdrop::BACKGROUND;
    let class = if background { backdrop::STILL } else { &class };
    let mut out = Vec::new();
    for mode in MODES {
        let o = alloc(machine, class)?;
        set_mode(machine, o, mode)?;
        if background {
            let clear = color::new_color(machine, 0)?;
            fset(machine, o, "color", "Ljava/awt/Color;", Value::Ref(clear))?;
        }
        out.push(o);
    }
    list::set(machine, device, "configs", &out)?;
    Ok(out)
}

pub fn current(machine: &mut Machine, device: JRef) -> Result<JRef, JavaFault> {
    let now = fget_ref(machine, device, "current")?;
    if now.is_null() { Ok(configs(machine, device)?[0]) } else { Ok(now) }
}

/// The configuration that suits the first template any of them satisfies. A null template
/// asks for the default.
pub fn best(machine: &mut Machine, device: JRef, templates: &[JRef]) -> Ret {
    let all = configs(machine, device)?;
    for t in templates {
        if t.is_null() {
            return Ok(Some(Value::Ref(all[0])));
        }
        let mut found: Option<(i32, JRef)> = None;
        for config in &all {
            if let Some(s) = template::score(machine, *t, *config)? {
                if found.is_none_or(|(b, _)| s > b) {
                    found = Some((s, *config));
                }
            }
        }
        if let Some((_, config)) = found {
            return Ok(Some(Value::Ref(config)));
        }
    }
    Ok(Some(Value::Ref(JRef::NULL)))
}

/// `setGraphicsConfiguration` and the like: graphics take the new size, the background shows
/// what the configuration holds.
pub fn set_current(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, config) = (recv(a, "setConfiguration")?, ref_arg(a, 1));
    if config.is_null() {
        return Ok(Some(Value::Int(0)));
    }
    let before = current(c.machine(), this)?;
    fset(c.machine(), this, "current", "Lorg/havi/ui/HScreenConfiguration;", Value::Ref(config))?;
    if is_a(c, config, "org/havi/ui/HGraphicsConfiguration")? {
        let machine = c.machine();
        let size = (fget_i32(machine, config, "width")?, fget_i32(machine, config, "height")?);
        gui::resize(machine, s, size)?;
    } else if is_a(c, config, backdrop::BACKGROUND)? {
        backdrop::show(c, s, config)?;
    }
    if before != config {
        report(c.machine(), this, config)?;
    }
    Ok(Some(Value::Int(1)))
}

/// Switch the graphics plane to one of [`MODES`], as a title asks before its apps run.
pub fn start_with(machine: &mut Machine, s: &Session, size: (i32, i32)) -> Result<(), JavaFault> {
    if gui::screen_size(s) == size {
        return Ok(());
    }
    let device = gui::singleton(machine, s, "org/havi/ui/HGraphicsDevice")?;
    for config in configs(machine, device)? {
        if (fget_i32(machine, config, "width")?, fget_i32(machine, config, "height")?) == size {
            fset(machine, device, "current", "Lorg/havi/ui/HScreenConfiguration;", Value::Ref(config))?;
            gui::resize(machine, s, size)?;
            return report(machine, device, config);
        }
    }
    Ok(())
}

fn new_event(machine: &mut Machine, device: JRef) -> Result<Value, JavaFault> {
    let e = alloc(machine, "org/havi/ui/event/HScreenConfigurationEvent")?;
    set_source(machine, e, device)?;
    Ok(Value::Ref(e))
}

fn is_met(machine: &mut Machine, template: JRef, config: JRef) -> Result<bool, JavaFault> {
    Ok(!template.is_null() && template::score(machine, template, config)?.is_some())
}

/// Tell the listeners whose template, if any, the new configuration does not meet.
fn report(machine: &mut Machine, device: JRef, config: JRef) -> Result<(), JavaFault> {
    let listeners = list::items(machine, device, "configListeners");
    let templates = list::items(machine, device, "configTemplates");
    for (listener, template) in listeners.into_iter().zip(templates) {
        if !is_met(machine, template, config)? {
            let e = new_event(machine, device)?;
            queue::call_void(machine, listener, "report", REPORT, &[e])?;
        }
    }
    Ok(())
}

/// `addScreenConfigurationListener`, with or without a template. One whose template the
/// device already fails to meet hears of it at once.
pub fn add_listener(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, listener, template) = (recv(a, "configListeners")?, ref_arg(a, 1), ref_arg(a, 2));
    if listener.is_null() {
        return Ok(None);
    }
    let machine = c.machine();
    for (name, item) in [("configListeners", listener), ("configTemplates", template)] {
        let mut all = list::items(machine, this, name);
        all.push(item);
        list::set(machine, this, name, &all)?;
    }
    let config = current(machine, this)?;
    if !template.is_null() && !is_met(machine, template, config)? {
        let e = new_event(machine, this)?;
        queue::call_void(machine, listener, "report", REPORT, &[e])?;
    }
    Ok(None)
}

pub fn remove_listener(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, machine) = (recv(a, "configListeners")?, c.machine());
    let mut listeners = list::items(machine, this, "configListeners");
    let mut templates = list::items(machine, this, "configTemplates");
    if let Some(i) = listeners.iter().rposition(|l| *l == ref_arg(a, 1)) {
        listeners.remove(i);
        templates.remove(i);
        list::set(machine, this, "configListeners", &listeners)?;
        list::set(machine, this, "configTemplates", &templates)?;
    }
    Ok(None)
}
