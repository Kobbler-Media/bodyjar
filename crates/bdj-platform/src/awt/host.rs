//! `java.awt.Host`: what the package's Java classes need from the platform.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value};

use crate::gui::{self, focus, paint, queue, GuiState};
use crate::natutil::{fget_ref, ref_arg};
use crate::session::Session;
use crate::table::{pkg_stat, ClassDef, Ret};
use crate::app::context;

use super::{component, event};

const EVENT_QUEUE: &str = "java/awt/EventQueue";
const FOCUS_MANAGER: &str = "java/awt/KeyboardFocusManager";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class("java/awt/Host", "java/lang/Object").methods(&[
    pkg_stat("eventQueue", "()Ljava/awt/EventQueue;", |_, c, s| installed(c, s, EVENT_QUEUE)),
    pkg_stat("setEventQueue", "(Ljava/awt/EventQueue;)V", |a, c, s| install(a, c, s, EVENT_QUEUE)),
    pkg_stat("focusManager", "()Ljava/awt/KeyboardFocusManager;", |_, c, s| installed(c, s, FOCUS_MANAGER)),
    pkg_stat("setFocusManager", "(Ljava/awt/KeyboardFocusManager;)V", |a, c, s| install(a, c, s, FOCUS_MANAGER)),
    pkg_stat("post", "(Ljava/awt/AWTEvent;)Lorg/bodyjar/Callback;", |a, c, s| {
        let source = event::source(c.machine(), ref_arg(a, 0))?;
        let scene = paint::scene_of(c.machine(), s, source);
        let app = scene.and_then(|e| e.context).or_else(|| context::current(c.machine(), s));
        Ok(focus::opt_ref(queue::post_event(c.machine(), s, app, ref_arg(a, 0))?))
    }),
    pkg_stat("mailbox", "()Lorg/bodyjar/Mailbox;", |_, c, s| {
        let app = context::current(c.machine(), s).and_then(|app| s.context(app));
        match app.filter(|app| !app.released && !app.awt_q.is_null()) {
            Some(app) => Ok(Some(Value::Ref(fget_ref(c.machine(), app.awt_q, "mailbox")?))),
            None => Ok(Some(Value::Ref(JRef::NULL))),
        }
    }),
    pkg_stat("eventOf", "(Ljava/lang/Object;)Ljava/awt/AWTEvent;", |a, c, _| {
        Ok(Some(Value::Ref(queue::event_of(c.machine(), ref_arg(a, 0))?)))
    }),
    pkg_stat("onEventThread", "()Z", |_, c, _| {
        Ok(Some(Value::Int(queue::on_event_thread(c.machine()) as i32)))
    }),
    pkg_stat("watchHierarchy", "()V", |_, _, s| {
        GuiState::lock(s).hierarchy_watched = true;
        Ok(None)
    }),
    pkg_stat("focusOwner", "()Ljava/awt/Component;", |_, c, s| {
        let owner = focus_owner(c.machine(), s);
        Ok(focus::opt_ref(owner))
    }),
    pkg_stat("dropFocus", "()V", |_, c, s| {
        let owner = GuiState::lock(s).focus();
        if let Some(owner) = owner {
            focus::forget_focus(c.machine(), s, owner)?;
        }
        Ok(None)
    }),
])];

fn installed(c: &mut NativeCtx<'_>, s: &Session, class: &'static str) -> Ret {
    let app = context::current(c.machine(), s);
    Ok(focus::opt_ref(gui::installed(s, app, class)))
}

fn install(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &'static str) -> Ret {
    let app = context::current(c.machine(), s);
    gui::install(c.machine(), s, app, class, ref_arg(a, 0))?;
    Ok(None)
}

fn focus_owner(machine: &mut Machine, s: &Session) -> Option<JRef> {
    let owner = GuiState::lock(s).focus();
    owner.filter(|o| component::is_showing(machine, s, *o))
}
