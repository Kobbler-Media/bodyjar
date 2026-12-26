//! The classes and natives title switching adds to the platform.

use std::sync::Arc;

use bdj_corelib::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PRIVATE, ACCESS_PUBLIC};
use bdj_corelib::timer::{
    timer_schedule, timer_schedule_fixed_delay, timer_schedule_fixed_rate, TIMER,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use super::events::{
    NORMAL_CONTENT, PRESENTATION_CHANGED, PRESENTATION_TERMINATED, SELECTION_FAILED,
    SERVICE_CONTEXT_DESTROYED,
};
use crate::codegen::Body;
use crate::natutil;
use crate::session::Session;
use crate::si::SERVICE_CONTEXT_EVENT;

const CONTEXT_INIT: &str = "(Ljavax/tv/service/selection/ServiceContext;)V";
const REASON_INIT: &str = "(Ljavax/tv/service/selection/ServiceContext;I)V";

pub(crate) fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (PRESENTATION_CHANGED, event_bytes(PRESENTATION_CHANGED, SERVICE_CONTEXT_EVENT)),
        (NORMAL_CONTENT, event_bytes(NORMAL_CONTENT, PRESENTATION_CHANGED)),
        (
            SERVICE_CONTEXT_DESTROYED,
            event_bytes(SERVICE_CONTEXT_DESTROYED, SERVICE_CONTEXT_EVENT),
        ),
        (
            SELECTION_FAILED,
            reason_event_bytes(
                SELECTION_FAILED,
                &[
                    ("INTERRUPTED", 1),
                    ("CA_REFUSAL", 2),
                    ("CONTENT_NOT_FOUND", 3),
                    ("MISSING_HANDLER", 4),
                    ("TUNING_FAILURE", 5),
                    ("INSUFFICIENT_RESOURCES", 6),
                    ("OTHER", 255),
                ],
            ),
        ),
        (
            PRESENTATION_TERMINATED,
            reason_event_bytes(
                PRESENTATION_TERMINATED,
                &[
                    ("SERVICE_VANISHED", 1),
                    ("TUNED_AWAY", 2),
                    ("RESOURCES_REMOVED", 3),
                    ("ACCESS_WITHDRAWN", 4),
                    ("USER_STOP", 5),
                    ("OTHER", 255),
                ],
            ),
        ),
    ]
}

fn event_bytes(name: &str, parent: &str) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", CONTEXT_INIT);
    b.build(name, Some(parent), ACCESS_PUBLIC)
}

fn reason_event_bytes(name: &str, reasons: &[(&str, i32)]) -> Vec<u8> {
    use bdj_corelib::emitter::{ConstVal, ACCESS_FINAL, ACCESS_STATIC};
    let mut b = ClassBuilder::new();
    for (reason, value) in reasons {
        b.field_const(
            ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
            reason,
            "I",
            ConstVal::Int(*value),
        );
    }
    b.field(ACCESS_PRIVATE, "reason", "I");
    b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", REASON_INIT);
    let reason = b.fieldref(name, "reason", "I");
    let mut get = Body::new();
    get.aload_0().getfield(reason).ireturn();
    b.method_with_code(ACCESS_PUBLIC, "getReason", "()I", get.build(1, 1));
    b.build(name, Some(SERVICE_CONTEXT_EVENT), ACCESS_PUBLIC)
}

fn event_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = natutil::recv(args, "ServiceContextEvent.<init>")?;
    natutil::set_source(ctx.machine(), this, natutil::ref_arg(args, 1))?;
    Ok(None)
}

fn reason_event_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    event_init(args, ctx)?;
    let this = natutil::recv(args, "ServiceContextEvent.<init>")?;
    let reason = Value::Int(natutil::int_arg(args, 2));
    natutil::fset(ctx.machine(), this, "reason", "I", reason)?;
    Ok(None)
}

type NativeFn = fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault>;

pub(crate) fn register(machine: &mut Machine, session: Arc<Session>) {
    machine.with_natives(move |reg| {
        for class in [
            SERVICE_CONTEXT_EVENT,
            PRESENTATION_CHANGED,
            NORMAL_CONTENT,
            SERVICE_CONTEXT_DESTROYED,
        ] {
            reg.register(class, "<init>", CONTEXT_INIT, event_init);
        }
        for class in [SELECTION_FAILED, PRESENTATION_TERMINATED] {
            reg.register(class, "<init>", REASON_INIT, reason_event_init);
        }
        // An app's timers run on threads outside its group, so teardown
        // can only find them if scheduling records them.
        let schedules: [(&str, &str, NativeFn); 3] = [
            ("schedule", "(Ljava/util/TimerTask;J)V", timer_schedule),
            ("schedule", "(Ljava/util/TimerTask;JJ)V", timer_schedule_fixed_delay),
            (
                "scheduleAtFixedRate",
                "(Ljava/util/TimerTask;JJ)V",
                timer_schedule_fixed_rate,
            ),
        ];
        for (name, desc, schedule) in schedules {
            let session = Arc::clone(&session);
            reg.register(TIMER, name, desc, move |args, ctx| {
                let result = schedule(args, ctx)?;
                let timer = natutil::ref_arg(args, 0);
                session.track_timer(ctx.machine(), timer, natutil::ref_arg(args, 1));
                Ok(result)
            });
        }
    });
}
