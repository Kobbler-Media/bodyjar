//! `HVideoComponent`, and what `HVideoDevice` says about the film.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::{component, list};
use crate::gui::{queue, singleton, GuiState};
use crate::natutil::{alloc, jf, set_source};
use crate::session::Session;
use crate::table::{field, m, prot, ClassDef, Ret};

use super::component::{init_native, COMPONENT};
use super::fields::{listen, unlisten};

const LISTENER: &str = "(Lorg/havi/ui/event/HScreenLocationModifiedListener;)V";
const REPORT: &str = "(Lorg/havi/ui/event/HScreenLocationModifiedEvent;)V";

pub const VIDEO: ClassDef = ClassDef::class("org/havi/ui/HVideoComponent", COMPONENT)
    .fields(&[field("locationListeners", "[Ljava/lang/Object;")])
    .methods(&[
        prot("<init>", "()V", |a, c, _| init_native(a, c)),
        m("getVideoDevice", "()Lorg/havi/ui/HVideoDevice;", |_, c, s| {
            Ok(Some(Value::Ref(singleton(c.machine(), s, "org/havi/ui/HVideoDevice")?)))
        }),
        m(
            "addOnScreenLocationModifiedListener",
            LISTENER,
            |a, c, s| {
                GuiState::lock(s).watch_locations();
                listen(a, c, "locationListeners")
            },
        ),
        m(
            "removeOnScreenLocationModifiedListener",
            LISTENER,
            |a, c, _| unlisten(a, c, "locationListeners"),
        ),
    ]);

/// Tell the video components that moved on screen because `c` did.
pub fn moved(machine: &mut Machine, s: &Session, c: JRef) -> Result<(), JavaFault> {
    if !GuiState::lock(s).locations_watched() {
        return Ok(());
    }
    let mut below = vec![c];
    while let Some(c) = below.pop() {
        for l in list::items(machine, c, "locationListeners") {
            let e = alloc(machine, "org/havi/ui/event/HScreenLocationModifiedEvent")?;
            set_source(machine, e, c)?;
            queue::call_void(machine, l, "report", REPORT, &[Value::Ref(e)])?;
        }
        below.extend(component::children(machine, c));
    }
    Ok(())
}

/// The locator of the playlist on screen, or null.
pub fn source(_: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    ask(c, "presented", "()Lorg/bluray/net/BDLocator;")
}

/// The player that has the screen, or null.
pub fn controller(_: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    ask(c, "presenting", "()Ljavax/media/Player;")
}

fn ask(c: &mut NativeCtx<'_>, method: &str, desc: &str) -> Ret {
    c.machine().invoke_static("org/bodyjar/media/DiscPlayer", method, desc, &[]).map_err(jf)
}
