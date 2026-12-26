//! `java.util.Date`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::{fget, fset, icce, inst_recv, str_value};
use crate::maps::{bind, native_class, signatures, Method};

const DATE: &str = "java/util/Date";
const MILLIS: (&str, &str) = ("millis", "J");

fn date_ctor_now_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.<init>")?;
    fset(ctx, recv, MILLIS, DATE, Value::Long(ctx.current_time_millis()))?;
    Ok(None)
}

fn date_ctor_long_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.<init>(long)")?;
    let t = match args.get(1) {
        Some(Value::Long(t)) => *t,
        Some(other) => return Err(icce(format!("Date.<init>: arg 1 is {other:?}, want long"))),
        None => return Err(icce("Date.<init>: missing arg 1".into())),
    };
    fset(ctx, recv, MILLIS, DATE, Value::Long(t))?;
    Ok(None)
}

fn date_get_time_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.getTime")?;
    date_time(ctx, recv).map(|t| Some(Value::Long(t)))
}

fn date_set_time_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.setTime")?;
    let t = match args.get(1) {
        Some(Value::Long(t)) => *t,
        Some(other) => return Err(icce(format!("Date.setTime: arg 1 is {other:?}, want long"))),
        None => return Err(icce("Date.setTime: missing arg 1".into())),
    };
    fset(ctx, recv, MILLIS, DATE, Value::Long(t))?;
    Ok(None)
}

fn date_time(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<i64, JavaFault> {
    match fget(ctx, recv, MILLIS, DATE)? {
        Value::Long(t) => Ok(t),
        other => Err(icce(format!("Date: millis holds {other:?}"))),
    }
}

const DAY_NAMES: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Howard Hinnant's civil-from-days algorithm: days since 1970-01-01 to year, month and day.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn date_to_string_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.toString")?;
    let t = date_time(ctx, recv)?;
    // Always UTC: the VM has no host time zone.
    let days = t.div_euclid(86_400_000);
    let rem = t.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(days);
    let dow = DAY_NAMES[days.rem_euclid(7) as usize];
    let s = format!(
        "{dow} {mon} {d:02} {:02}:{:02}:{:02} UTC {y}",
        rem / 3_600_000,
        (rem % 3_600_000) / 60_000,
        (rem % 60_000) / 1_000,
        mon = MONTH_NAMES[(m - 1) as usize],
    );
    str_value(ctx, &s).map(Some)
}

fn date_equals_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.equals")?;
    let o = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    let b = match o {
        Value::Ref(obj) if obj == recv => true,
        Value::Ref(obj) if ctx.value_assignable(&Value::Ref(obj), "java/util/Date")? => {
            date_time(ctx, obj)? == date_time(ctx, recv)?
        }
        _ => false,
    };
    Ok(Some(Value::Int(i32::from(b))))
}

fn date_hash_code_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.hashCode")?;
    let t = date_time(ctx, recv)?;
    Ok(Some(Value::Int((t ^ ((t as u64 >> 32) as i64)) as i32)))
}

fn date_compare_to_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Date.compareTo")?;
    let o = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    let other = match &o {
        Value::Ref(r) if r.is_null() => return Err(JavaFault::NullPointerException),
        Value::Ref(obj) => *obj,
        other => {
            return Err(icce(format!(
                "Date.compareTo: argument is {other:?}, want a Date"
            )))
        }
    };
    let a = date_time(ctx, recv)?;
    let b = date_time(ctx, other)?;
    Ok(Some(Value::Int(match a.cmp(&b) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    })))
}
const METHODS: &[Method] = &[
    ("<init>", "()V", date_ctor_now_e),
    ("<init>", "(J)V", date_ctor_long_e),
    ("getTime", "()J", date_get_time_e),
    ("setTime", "(J)V", date_set_time_e),
    ("toString", "()Ljava/lang/String;", date_to_string_e),
    ("equals", "(Ljava/lang/Object;)Z", date_equals_e),
    ("hashCode", "()I", date_hash_code_e),
    ("compareTo", "(Ljava/util/Date;)I", date_compare_to_e),
];

/// The class, as `(internal name, classfile)`.
pub fn class_bytes() -> (&'static str, Vec<u8>) {
    let interfaces = ["java/io/Serializable", "java/lang/Cloneable", "java/lang/Comparable"];
    native_class(DATE, "java/lang/Object", &interfaces, &[MILLIS], signatures(METHODS))
}

/// Register the natives.
pub fn register(reg: &mut NativeRegistry) {
    bind(reg, DATE, METHODS);
}
