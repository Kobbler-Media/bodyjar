//! `HScreen`, its graphics, video and background devices, and how applications reserve and configure them.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::ref_field;
use crate::awt::{geom, list};
use crate::gui;
use crate::natutil::{recv, ref_arg};
use crate::session::Session;
use crate::table::{constant, field, m, nop, prot, stat, ClassDef, Ret};

use super::configuration::CONFIGURATION;
use super::fields::{self, listen, unlisten};
use super::modes::{self, best, configs, current, set_current};
use super::reserve::{release, reserve};
pub(crate) use super::template::init_template;
use super::video;

const SCREEN: &str = "org/havi/ui/HScreen";
const DEVICE: &str = "org/havi/ui/HScreenDevice";
const STATUS_LISTENER: &str = "(Lorg/davic/resources/ResourceStatusListener;)V";
const CONFIG_LISTENER: &str = "(Lorg/havi/ui/event/HScreenConfigurationListener;)V";

pub static CLASSES: [ClassDef; 5] = [
    ClassDef::class(SCREEN, "java/lang/Object").methods(&[
        stat("getDefaultHScreen", "()Lorg/havi/ui/HScreen;", |_, c, s| {
            Ok(Some(Value::Ref(gui::singleton(c.machine(), s, SCREEN)?)))
        }),
        stat("getHScreens", "()[Lorg/havi/ui/HScreen;", |_, c, s| {
            let one = gui::singleton(c.machine(), s, SCREEN)?;
            Ok(Some(Value::Ref(list::new_array(c.machine(), SCREEN, &[one])?)))
        }),
            m("getDefaultHGraphicsDevice", "()Lorg/havi/ui/HGraphicsDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, "org/havi/ui/HGraphicsDevice")?)))
            }),
            m("getHGraphicsDevices", "()[Lorg/havi/ui/HGraphicsDevice;", |_, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HGraphicsDevice")?;
                Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HGraphicsDevice", &[d])?)))
            }),
            m("getBestConfiguration", "([Lorg/havi/ui/HGraphicsConfigTemplate;)Lorg/havi/ui/HGraphicsConfiguration;", |a, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HGraphicsDevice")?;
                let wanted = list::array_items(c.machine(), ref_arg(a, 1));
                best(c.machine(), d, &wanted)
            }),
            m("getDefaultHVideoDevice", "()Lorg/havi/ui/HVideoDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, "org/havi/ui/HVideoDevice")?)))
            }),
            m("getHVideoDevices", "()[Lorg/havi/ui/HVideoDevice;", |_, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HVideoDevice")?;
                Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HVideoDevice", &[d])?)))
            }),
            m("getBestConfiguration", "([Lorg/havi/ui/HVideoConfigTemplate;)Lorg/havi/ui/HVideoConfiguration;", |a, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HVideoDevice")?;
                let wanted = list::array_items(c.machine(), ref_arg(a, 1));
                best(c.machine(), d, &wanted)
            }),
            m("getDefaultHBackgroundDevice", "()Lorg/havi/ui/HBackgroundDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, "org/havi/ui/HBackgroundDevice")?)))
            }),
            m("getHBackgroundDevices", "()[Lorg/havi/ui/HBackgroundDevice;", |_, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HBackgroundDevice")?;
                Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HBackgroundDevice", &[d])?)))
            }),
            m("getBestConfiguration", "([Lorg/havi/ui/HBackgroundConfigTemplate;)Lorg/havi/ui/HBackgroundConfiguration;", |a, c, s| {
                let d = gui::singleton(c.machine(), s, "org/havi/ui/HBackgroundDevice")?;
                let wanted = list::array_items(c.machine(), ref_arg(a, 1));
                best(c.machine(), d, &wanted)
            }),
            m("getCoherentScreenConfigurations", "([Lorg/havi/ui/HScreenConfigTemplate;)[Lorg/havi/ui/HScreenConfiguration;", coherent),
            m("setCoherentScreenConfigurations", "([Lorg/havi/ui/HScreenConfiguration;)Z", set_coherent),
    ]),
    ClassDef::class(DEVICE, "java/lang/Object")
        .implements(&["org/davic/resources/ResourceProxy", "org/davic/resources/ResourceServer"])
        .fields(&[
            field("configs", "[Ljava/lang/Object;"),
            field("current", "Lorg/havi/ui/HScreenConfiguration;"),
            field("client", "Lorg/davic/resources/ResourceClient;"),
            field("owner", "Ljava/lang/Object;"),
            field("statusListeners", "[Ljava/lang/Object;"),
            field("configListeners", "[Ljava/lang/Object;"),
            field("configTemplates", "[Ljava/lang/Object;"),
        ])
        .methods(&[
            m("getIDstring", "()Ljava/lang/String;", |_, c, _| {
                Ok(Some(Value::Ref(c.intern_string("HAVi Screen Device")?)))
            }),
            m("getScreenAspectRatio", "()Ljava/awt/Dimension;", |_, c, _| {
                Ok(Some(Value::Ref(geom::new_dimension(c.machine(), 16, 9)?)))
            }),
            m("reserveDevice", "(Lorg/davic/resources/ResourceClient;)Z", reserve),
            m("releaseDevice", "()V", release),
            m("getClient", "()Lorg/davic/resources/ResourceClient;", |a, c, _| ref_field(a, c, "client")),
            m("addResourceStatusEventListener", STATUS_LISTENER, |a, c, _| listen(a, c, "statusListeners")),
            m("removeResourceStatusEventListener", STATUS_LISTENER, |a, c, _| unlisten(a, c, "statusListeners")),
            m("addScreenConfigurationListener", CONFIG_LISTENER, modes::add_listener),
            m("addScreenConfigurationListener", "(Lorg/havi/ui/event/HScreenConfigurationListener;Lorg/havi/ui/HScreenConfigTemplate;)V", modes::add_listener),
            m("removeScreenConfigurationListener", CONFIG_LISTENER, modes::remove_listener),
            prot("reportScreenConfigurationEvent", modes::REPORT, |a, c, _| {
                let this = recv(a, "reportScreenConfigurationEvent")?;
                fields::notify(c, this, "configListeners", ("report", modes::REPORT), ref_arg(a, 1))?;
                Ok(None)
            }),
        ]),
    ClassDef::class("org/havi/ui/HGraphicsDevice", DEVICE).methods(&[
        prot("<init>", "()V", nop),
        m("getConfigurations", "()[Lorg/havi/ui/HGraphicsConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getConfigurations")?)?;
            Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HGraphicsConfiguration", &all)?)))
        }),
        m("getDefaultConfiguration", "()Lorg/havi/ui/HGraphicsConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getDefaultConfiguration")?)?;
            Ok(Some(Value::Ref(all[0])))
        }),
        m("getCurrentConfiguration", "()Lorg/havi/ui/HGraphicsConfiguration;", |a, c, _| {
            Ok(Some(Value::Ref(current(c.machine(), recv(a, "getCurrentConfiguration")?)?)))
        }),
        m("getBestConfiguration", "(Lorg/havi/ui/HGraphicsConfigTemplate;)Lorg/havi/ui/HGraphicsConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            best(c.machine(), this, &[ref_arg(a, 1)])
        }),
        m("getBestConfiguration", "([Lorg/havi/ui/HGraphicsConfigTemplate;)Lorg/havi/ui/HGraphicsConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            let wanted = list::array_items(c.machine(), ref_arg(a, 1));
            best(c.machine(), this, &wanted)
        }),
        m("setGraphicsConfiguration", "(Lorg/havi/ui/HGraphicsConfiguration;)Z", set_current),
    ]),
    ClassDef::class("org/havi/ui/HVideoDevice", DEVICE)
        .fields(&[constant("NOT_CONTRIBUTING", "Lorg/havi/ui/HVideoConfiguration;")])
        .methods(&[
        prot("<init>", "()V", nop),
        m("getConfigurations", "()[Lorg/havi/ui/HVideoConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getConfigurations")?)?;
            Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HVideoConfiguration", &all)?)))
        }),
        m("getDefaultConfiguration", "()Lorg/havi/ui/HVideoConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getDefaultConfiguration")?)?;
            Ok(Some(Value::Ref(all[0])))
        }),
        m("getCurrentConfiguration", "()Lorg/havi/ui/HVideoConfiguration;", |a, c, _| {
            Ok(Some(Value::Ref(current(c.machine(), recv(a, "getCurrentConfiguration")?)?)))
        }),
        m("getBestConfiguration", "(Lorg/havi/ui/HVideoConfigTemplate;)Lorg/havi/ui/HVideoConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            best(c.machine(), this, &[ref_arg(a, 1)])
        }),
        m("getBestConfiguration", "([Lorg/havi/ui/HVideoConfigTemplate;)Lorg/havi/ui/HVideoConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            let wanted = list::array_items(c.machine(), ref_arg(a, 1));
            best(c.machine(), this, &wanted)
        }),
        m("setVideoConfiguration", "(Lorg/havi/ui/HVideoConfiguration;)Z", set_current),
        m("getVideoSource", "()Ljava/lang/Object;", video::source),
        m("getVideoController", "()Ljava/lang/Object;", video::controller),
    ]),
    ClassDef::class("org/havi/ui/HBackgroundDevice", DEVICE).methods(&[
        prot("<init>", "()V", nop),
        m("getConfigurations", "()[Lorg/havi/ui/HBackgroundConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getConfigurations")?)?;
            Ok(Some(Value::Ref(list::new_array(c.machine(), "org/havi/ui/HBackgroundConfiguration", &all)?)))
        }),
        m("getDefaultConfiguration", "()Lorg/havi/ui/HBackgroundConfiguration;", |a, c, _| {
            let all = configs(c.machine(), recv(a, "getDefaultConfiguration")?)?;
            Ok(Some(Value::Ref(all[0])))
        }),
        m("getCurrentConfiguration", "()Lorg/havi/ui/HBackgroundConfiguration;", |a, c, _| {
            Ok(Some(Value::Ref(current(c.machine(), recv(a, "getCurrentConfiguration")?)?)))
        }),
        m("getBestConfiguration", "(Lorg/havi/ui/HBackgroundConfigTemplate;)Lorg/havi/ui/HBackgroundConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            best(c.machine(), this, &[ref_arg(a, 1)])
        }),
        m("getBestConfiguration", "([Lorg/havi/ui/HBackgroundConfigTemplate;)Lorg/havi/ui/HBackgroundConfiguration;", |a, c, _| {
            let this = recv(a, "getBestConfiguration")?;
            let wanted = list::array_items(c.machine(), ref_arg(a, 1));
            best(c.machine(), this, &wanted)
        }),
        m("setBackgroundConfiguration", "(Lorg/havi/ui/HBackgroundConfiguration;)Z", set_current),
    ]),
];

fn device_of(machine: &mut Machine, s: &Session, o: JRef) -> Result<Option<JRef>, JavaFault> {
    let name = machine.runtime_type_name(o)?;
    for (kind, device) in [
        ("HGraphics", "org/havi/ui/HGraphicsDevice"),
        ("HVideo", "org/havi/ui/HVideoDevice"),
        ("Background", "org/havi/ui/HBackgroundDevice"),
    ] {
        if name.contains(kind) {
            return gui::singleton(machine, s, device).map(Some);
        }
    }
    Ok(None)
}

fn coherent(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let machine = c.machine();
    let mut out = Vec::new();
    for t in list::array_items(machine, ref_arg(a, 1)) {
        let Some(device) = device_of(machine, s, t)? else { continue };
        match best(machine, device, &[t])? {
            Some(Value::Ref(r)) if !r.is_null() => out.push(r),
            _ => return Ok(Some(Value::Ref(JRef::NULL))),
        }
    }
    Ok(Some(Value::Ref(list::new_array(machine, CONFIGURATION, &out)?)))
}

fn set_coherent(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    for config in list::array_items(c.machine(), ref_arg(a, 1)) {
        if let Some(device) = device_of(c.machine(), s, config)? {
            set_current(&[Value::Ref(device), Value::Ref(config)], c, s)?;
        }
    }
    Ok(Some(Value::Int(1)))
}
