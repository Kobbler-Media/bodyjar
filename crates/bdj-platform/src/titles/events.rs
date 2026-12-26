//! The events a title change sends to apps, each delivered on the
//! listening app's own callback queue.

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::app::context::{enqueue, Queue};
use crate::dvb::application::mint_new_database_event;
use crate::natutil;
use crate::session::Session;

const CALLBACK: &str = "org/bodyjar/TitleEventCallback";
pub(super) const PRESENTATION_CHANGED: &str =
    "javax/tv/service/selection/PresentationChangedEvent";
pub(super) const NORMAL_CONTENT: &str = "javax/tv/service/selection/NormalContentEvent";
pub(super) const SELECTION_FAILED: &str = "javax/tv/service/selection/SelectionFailedEvent";
pub(super) const PRESENTATION_TERMINATED: &str =
    "javax/tv/service/selection/PresentationTerminatedEvent";
pub(super) const SERVICE_CONTEXT_DESTROYED: &str =
    "javax/tv/service/selection/ServiceContextDestroyedEvent";

#[derive(Clone, Copy)]
pub(super) enum TitleEvent {
    Started,
    Interrupted,
    Failed,
    Stopped,
    Destroyed,
}

impl TitleEvent {
    fn class_and_reason(self) -> (&'static str, Option<i32>) {
        match self {
            TitleEvent::Started => (NORMAL_CONTENT, None),
            TitleEvent::Interrupted => (SELECTION_FAILED, Some(1)),
            TitleEvent::Failed => (SELECTION_FAILED, Some(255)),
            TitleEvent::Stopped => (PRESENTATION_TERMINATED, Some(5)),
            TitleEvent::Destroyed => (SERVICE_CONTEXT_DESTROYED, None),
        }
    }
}

pub(super) fn notify(machine: &mut Machine, session: &Session, what: TitleEvent) {
    let Some(context) = session.service_context() else {
        return;
    };
    let listeners = session.listeners(machine, context);
    if listeners.is_empty() {
        return;
    }
    let event = mint(machine, context, what);
    post(machine, session, listeners, event);
}

/// Tell apps their view of the application table was replaced.
pub(super) fn notify_new_database(machine: &mut Machine, session: &Session) {
    let listeners = session.apps_db_listeners(machine);
    if listeners.is_empty() {
        return;
    }
    if let Some(event) = mint_new_database_event(machine, session).transpose() {
        post(machine, session, listeners, event);
    }
}

fn mint(machine: &mut Machine, context: JRef, what: TitleEvent) -> Result<JRef, JavaFault> {
    let (class, reason) = what.class_and_reason();
    let event = natutil::alloc(machine, class)?;
    natutil::set_source(machine, event, context)?;
    if let Some(reason) = reason {
        natutil::fset(machine, event, "reason", "I", Value::Int(reason))?;
    }
    Ok(event)
}

fn post(
    machine: &mut Machine,
    session: &Session,
    listeners: Vec<JRef>,
    event: Result<JRef, JavaFault>,
) {
    let result = event.and_then(|event| {
        for listener in listeners {
            let Some(app) = session.owner_of(listener) else {
                continue;
            };
            let callback = natutil::alloc(machine, CALLBACK)?;
            natutil::fset(machine, callback, "listener", "Ljava/lang/Object;", Value::Ref(listener))?;
            natutil::fset(machine, callback, "event", "Ljava/util/EventObject;", Value::Ref(event))?;
            enqueue(machine, session, app, Queue::General, callback).map_err(natutil::jf)?;
        }
        Ok(())
    });
    if let Err(e) = result {
        session.log("error", super::manager::LOG, &format!("title event not sent: {e}"));
    }
}
