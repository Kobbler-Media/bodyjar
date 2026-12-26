//! `java.util.Timer` and `TimerTask` over the VM's timer wheel, which knows
//! both by object identity. Every timer thread is a daemon.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::{fset, fget_int, fset_int, inst_recv};
use crate::emitter::{ACCESS_ABSTRACT, ACCESS_NATIVE};

pub const TIMER: &str = "java/util/Timer";
pub const TIMER_TASK: &str = "java/util/TimerTask";

const ACC_SUPER: u16 = 0x0020;

/// A task's life so far; it can only be scheduled while `NEW`.
const USE: (&str, &str) = ("use", "I");
/// The task's timer, which must live until its last task is done even if the application
/// forgets it.
const ON: (&str, &str) = ("timer", "Ljava/util/Timer;");
/// When the last run was due. The wheel sets it.
const LAST_DUE: (&str, &str) = ("lastDue", "J");
const NEW: i32 = 0;
const ONCE: i32 = 1;
const REPEATING: i32 = 2;
const OVER: i32 = 3;

pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    use crate::emitter::{ACCESS_PUBLIC, ClassBuilder};

    let mut t = ClassBuilder::new();
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "()V");
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "(Z)V");
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "(Ljava/lang/String;)V");
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "(Ljava/lang/String;Z)V");
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "schedule", "(Ljava/util/TimerTask;J)V");
    t.method(
        ACCESS_PUBLIC | ACCESS_NATIVE,
        "schedule",
        "(Ljava/util/TimerTask;JJ)V",
    );
    t.method(
        ACCESS_PUBLIC | ACCESS_NATIVE,
        "scheduleAtFixedRate",
        "(Ljava/util/TimerTask;JJ)V",
    );
    t.method(ACCESS_PUBLIC | ACCESS_NATIVE, "cancel", "()V");
    crate::delegates::declare(&mut t, TIMER);
    let timer = t.build(TIMER, Some("java/lang/Object"), ACCESS_PUBLIC | ACC_SUPER);

    let mut k = ClassBuilder::new();
    k.field(0, USE.0, USE.1);
    k.field(0, ON.0, ON.1);
    k.field(0, LAST_DUE.0, LAST_DUE.1);
    k.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, "run", "()V");
    k.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "()V");
    k.method(ACCESS_PUBLIC | ACCESS_NATIVE, "cancel", "()Z");
    k.method(ACCESS_PUBLIC | ACCESS_NATIVE, "scheduledExecutionTime", "()J");
    let task = k.build_with_interfaces(
        TIMER_TASK,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACCESS_ABSTRACT | ACC_SUPER,
        &["java/lang/Runnable"],
    );

    vec![(TIMER, timer), (TIMER_TASK, task)]
}

fn task_arg(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(o)) if !o.is_null() => {
            if ctx
                .value_assignable(&Value::Ref(*o), TIMER_TASK)
                .unwrap_or(false)
            {
                Ok(*o)
            } else {
                // The JDK throws `ClassCastException` here.
                Err(crate::collections::icce(format!(
                    "{what}: the task is not a java/util/TimerTask ({o:?})"
                )))
            }
        }
        Some(Value::Ref(o)) if o.is_null() => Err(JavaFault::NullPointerException),
        Some(other) => Err(crate::collections::icce(format!(
            "{what}: expected a TimerTask, got {other:?}"
        ))),
        None => Err(crate::collections::icce(format!(
            "{what}: missing argument"
        ))),
    }
}

/// A `long` argument that may not be below `least`.
fn long_arg(args: &[Value], i: usize, least: i64, complaint: &str) -> Result<i64, JavaFault> {
    match args.get(i) {
        Some(Value::Long(v)) if *v >= least => Ok(*v),
        Some(Value::Long(_)) => {
            Err(JavaFault::IllegalArgumentException { what: complaint.to_string() })
        }
        other => Err(crate::collections::icce(format!("Timer: expected a long, got {other:?}"))),
    }
}

/// The wheel makes a timer's thread when the first task is scheduled.
fn timer_ctor(_args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}

/// Schedule `args[1]` after `args[2]` ms, then every `args[3]` ms if `repeating`.
fn schedule(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    repeating: bool,
    fixed_rate: bool,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Timer.schedule")?;
    let delay = long_arg(args, 2, 0, "the delay is negative")?;
    let period =
        if repeating { Some(long_arg(args, 3, 1, "the period is not positive")?) } else { None };
    let task = task_arg(ctx, args, 1, "Timer.schedule")?;
    if fget_int(ctx, task, USE, TIMER_TASK)? != NEW {
        return Err(JavaFault::IllegalStateException {
            what: "the task has been scheduled or cancelled before".to_string(),
        });
    }
    ctx.machine().timer_schedule(recv, task, delay, period, fixed_rate)?;
    fset(ctx, task, ON, TIMER_TASK, Value::Ref(recv))?;
    fset_int(ctx, task, USE, TIMER_TASK, if repeating { REPEATING } else { ONCE })?;
    Ok(None)
}

/// `Timer.schedule(TimerTask, long)`.
pub fn timer_schedule(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    schedule(args, ctx, false, false)
}

/// `Timer.schedule(TimerTask, long, long)`: the period runs from the start of a run.
pub fn timer_schedule_fixed_delay(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    schedule(args, ctx, true, false)
}

/// `Timer.scheduleAtFixedRate(TimerTask, long, long)`: a late run is caught up.
pub fn timer_schedule_fixed_rate(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    schedule(args, ctx, true, true)
}

fn timer_cancel(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Timer.cancel")?;
    ctx.machine().timer_cancel(recv);
    Ok(None)
}

/// Returns whether it prevented a run.
fn task_cancel(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "TimerTask.cancel")?;
    let used = fget_int(ctx, recv, USE, TIMER_TASK)?;
    let prevented =
        used == REPEATING || used == ONCE && ctx.machine().timer_task_execution_time(recv) == 0;
    ctx.machine().timer_cancel_task(recv);
    fset(ctx, recv, ON, TIMER_TASK, Value::Ref(JRef::NULL))?;
    fset_int(ctx, recv, USE, TIMER_TASK, OVER)?;
    Ok(Some(Value::Int(i32::from(prevented))))
}

/// When the last run was due, not when it began; 0 if the task never ran.
fn task_execution_time(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "TimerTask.scheduledExecutionTime")?;
    Ok(Some(Value::Long(
        ctx.machine().timer_task_execution_time(recv),
    )))
}

pub fn register(reg: &mut NativeRegistry) {
    for desc in ["()V", "(Z)V", "(Ljava/lang/String;)V", "(Ljava/lang/String;Z)V"] {
        reg.register(TIMER, "<init>", desc, timer_ctor);
    }
    reg.register(TIMER, "schedule", "(Ljava/util/TimerTask;J)V", timer_schedule);
    reg.register(TIMER, "schedule", "(Ljava/util/TimerTask;JJ)V", timer_schedule_fixed_delay);
    reg.register(TIMER, "scheduleAtFixedRate", "(Ljava/util/TimerTask;JJ)V", timer_schedule_fixed_rate);
    reg.register(TIMER, "cancel", "()V", timer_cancel);
    reg.register(TIMER_TASK, "<init>", "()V", timer_ctor);
    reg.register(TIMER_TASK, "cancel", "()Z", task_cancel);
    reg.register(TIMER_TASK, "scheduledExecutionTime", "()J", task_execution_time);
}
