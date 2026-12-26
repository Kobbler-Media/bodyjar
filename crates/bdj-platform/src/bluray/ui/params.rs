//! `AnimationParameters` and `FrameAccurateAnimationTimer`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::ref_field;
use crate::awt::list;
use crate::bean::{illegal, non_null, string, text_of, TO_STRING};
use crate::natutil::{alloc, fget_bool, fget_i32, fget_i64, fget_ref, fset, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, pub_field, stat, ClassDef, Ret};

pub const PARAMETERS: &str = "org/bluray/ui/AnimationParameters";
pub const TIMER: &str = "org/bluray/ui/FrameAccurateAnimationTimer";
const TIMER_DESC: &str = "Lorg/bluray/ui/FrameAccurateAnimationTimer;";
const TIME: &str = "Ljavax/media/Time;";

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(PARAMETERS, "java/lang/Object")
        .fields(&[
            pub_field("faaTimer", TIMER_DESC),
            pub_field("lockedToVideo", "Z"),
            pub_field("repeatCount", "[I"),
            pub_field("scaleFactor", "I"),
            pub_field("threadPriority", "I"),
        ])
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                let this = recv(a, "AnimationParameters.<init>")?;
                fset(c.machine(), this, "scaleFactor", "I", Value::Int(1))?;
                fset(c.machine(), this, "threadPriority", "I", Value::Int(5))?;
                Ok(None)
            }),
            m("toString", TO_STRING, parameters_text),
        ]),
    ClassDef::class(TIMER, "java/lang/Object")
        .fields(&[field("start", TIME), field("stop", TIME)])
        .methods(&[
            stat("getInstance", "(Ljavax/media/Time;Ljavax/media/Time;)Lorg/bluray/ui/FrameAccurateAnimationTimer;", new_timer),
            m("getStartTime", "()Ljavax/media/Time;", |a, c, _| ref_field(a, c, "start")),
            m("getStopTime", "()Ljavax/media/Time;", |a, c, _| ref_field(a, c, "stop")),
            m("toString", TO_STRING, |a, c, _| {
                let (from, to) = window(c, recv(a, "FrameAccurateAnimationTimer.toString")?)?;
                string(c, &format!("FrameAccurateAnimationTimer [StartTime={from}, StopTime={to}]"))
            }),
        ]),
];

fn new_timer(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (start, stop) = (non_null(a, 0)?, non_null(a, 1)?);
    let (from, to) = (nanos(c, start)?, nanos(c, stop)?);
    if to <= from {
        return Err(illegal("the stop time is not after the start time"));
    }
    let t = alloc(c.machine(), TIMER)?;
    fset(c.machine(), t, "start", TIME, Value::Ref(start))?;
    fset(c.machine(), t, "stop", TIME, Value::Ref(stop))?;
    Ok(Some(Value::Ref(t)))
}

fn nanos(c: &mut NativeCtx<'_>, time: JRef) -> Result<i64, JavaFault> {
    fget_i64(c.machine(), time, "nanoseconds")
}

/// A timer's start and stop in nanoseconds.
pub fn window(c: &mut NativeCtx<'_>, timer: JRef) -> Result<(i64, i64), JavaFault> {
    let (start, stop) = (fget_ref(c.machine(), timer, "start")?, fget_ref(c.machine(), timer, "stop")?);
    Ok((nanos(c, start)?, nanos(c, stop)?))
}

/// The parameters' timer, in milliseconds.
pub fn window_ms(c: &mut NativeCtx<'_>, params: JRef) -> Result<Option<(i64, i64)>, JavaFault> {
    let timer = fget_ref(c.machine(), params, "faaTimer")?;
    if timer.is_null() {
        return Ok(None);
    }
    let (from, to) = window(c, timer)?;
    Ok(Some((from / 1_000_000, to / 1_000_000)))
}

/// The repeat counts; empty when none are set.
pub fn repeats(c: &mut NativeCtx<'_>, params: JRef) -> Result<Vec<i32>, JavaFault> {
    let arr = fget_ref(c.machine(), params, "repeatCount")?;
    if arr.is_null() {
        return Ok(Vec::new());
    }
    let len = c.machine().arr_len_of(arr)? as i32;
    list::read_ints(c.machine(), arr, 0, len)
}

/// Check the repeat counts against the number of images or buffers.
pub fn check_repeats(c: &mut NativeCtx<'_>, params: JRef, count: usize) -> Result<(), JavaFault> {
    if fget_ref(c.machine(), params, "repeatCount")?.is_null() {
        return Ok(());
    }
    let r = repeats(c, params)?;
    if r.len() != count || r.iter().any(|n| *n < 0) {
        return Err(illegal("invalid repeat counts"));
    }
    Ok(())
}

/// An independent copy; a null original gives the defaults.
pub fn copy(c: &mut NativeCtx<'_>, from: JRef) -> Result<JRef, JavaFault> {
    let out = alloc(c.machine(), PARAMETERS)?;
    let mut ints = [("scaleFactor", 1), ("threadPriority", 5)];
    if !from.is_null() {
        for (name, v) in &mut ints {
            *v = fget_i32(c.machine(), from, name)?;
        }
        let locked = fget_bool(c.machine(), from, "lockedToVideo")?;
        fset(c.machine(), out, "lockedToVideo", "Z", Value::Int(locked))?;
        let timer = fget_ref(c.machine(), from, "faaTimer")?;
        fset(c.machine(), out, "faaTimer", TIMER_DESC, Value::Ref(timer))?;
        if !fget_ref(c.machine(), from, "repeatCount")?.is_null() {
            let r = repeats(c, from)?;
            let arr = list::new_int_array(c.machine(), &r)?;
            fset(c.machine(), out, "repeatCount", "[I", Value::Ref(arr))?;
        }
    }
    for (name, v) in ints {
        fset(c.machine(), out, name, "I", Value::Int(v))?;
    }
    Ok(out)
}

fn parameters_text(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "AnimationParameters.toString")?;
    let timer = fget_ref(c.machine(), this, "faaTimer")?;
    let timer = text_of(c, timer)?;
    let locked = fget_bool(c.machine(), this, "lockedToVideo")? != 0;
    let counts = if fget_ref(c.machine(), this, "repeatCount")?.is_null() {
        "null".to_string()
    } else {
        format!("{:?}", repeats(c, this)?)
    };
    let scale = fget_i32(c.machine(), this, "scaleFactor")?;
    let priority = fget_i32(c.machine(), this, "threadPriority")?;
    string(c, &format!(
        "AnimationParameters [faaTimer={timer}, lockedToVideo={locked}, repeatCount={counts}, \
         scaleFactor={scale}, threadPriority={priority}]"
    ))
}

pub fn set_timer(a: &[Value], c: &mut NativeCtx<'_>, params: JRef) -> Result<(), JavaFault> {
    let timer = ref_arg(a, 1);
    if timer.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    fset(c.machine(), params, "faaTimer", TIMER_DESC, Value::Ref(timer))
}
