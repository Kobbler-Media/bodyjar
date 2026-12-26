//! The state listeners of `org.bodyjar.XletRunner`. They are kept in the `Session`, which drops
//! those of an application that ends.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use super::RUNNER;
use crate::dvb::application::{
    mint_app_id, mint_state_change_event, APP_STATE_CHANGE_LISTENER,
};
use crate::natutil::{call_void, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::Ret;

const LISTENER_ARG: &str = "(Lorg/dvb/application/AppStateChangeEventListener;)V";

fn add(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let listener = ref_arg(args, 1);
    if listener.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    s.add_app_state_listener(ctx.machine(), recv(args, RUNNER)?, listener);
    Ok(None)
}

fn remove(args: &[Value], _: &mut NativeCtx<'_>, s: &Session) -> Ret {
    s.remove_app_state_listener(recv(args, RUNNER)?, ref_arg(args, 1));
    Ok(None)
}

/// A listener that throws must not end the runner's thread.
fn announce(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let runner = recv(args, RUNNER)?;
    let listeners = s.app_state_listeners(ctx.machine(), runner);
    let app = s.ctx_of_proxy(runner).and_then(|context| s.context(context));
    let Some(app) = app.filter(|_| !listeners.is_empty()) else {
        return Ok(None);
    };
    let (before, goal, reached) = (int_arg(args, 1), int_arg(args, 2), int_arg(args, 3) != 0);
    let id = mint_app_id(ctx.machine(), app.oid, app.aid)?;
    let event: JRef = mint_state_change_event(ctx.machine(), id, before, goal, runner, !reached)?;
    for listener in listeners {
        let desc = "(Lorg/dvb/application/AppStateChangeEvent;)V";
        if let Err(e) = call_void(ctx, listener, "stateChange", desc, &[Value::Ref(event)]) {
            s.log("error", APP_STATE_CHANGE_LISTENER, &format!("stateChange threw: {e}"));
        }
    }
    Ok(None)
}

type Native = fn(&[Value], &mut NativeCtx<'_>, &Session) -> Ret;

pub(super) fn register(machine: &mut Machine, session: &Arc<Session>) {
    let natives: [(&str, &str, Native); 3] = [
        ("addAppStateChangeEventListener", LISTENER_ARG, add),
        ("removeAppStateChangeEventListener", LISTENER_ARG, remove),
        ("announce", "(IIZ)V", announce),
    ];
    machine.with_natives(|reg| {
        for (name, desc, native) in natives {
            let session = Arc::clone(session);
            reg.register(RUNNER, name, desc, move |args, ctx| native(args, ctx, &session));
        }
    });
}
