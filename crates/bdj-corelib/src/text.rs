//! `java/text/Digits`: exact decimal digits of a double.

use bdj_vm::{NativeRegistry, Value};

use crate::io::{arg_int, icce, str_value};

/// The JDK's own limit: a double has no more fraction digits to give.
const MAX_FRACTION: i32 = 340;

pub fn register(reg: &mut NativeRegistry) {
    reg.register("java/text/Digits", "fixed", "(DI)Ljava/lang/String;", |args, ctx| {
        let Some(Value::Double(value)) = args.first().cloned() else {
            return Err(icce("Digits.fixed: expected a double".to_string()));
        };
        let places = arg_int(args, 1, "Digits.fixed")?.clamp(0, MAX_FRACTION) as usize;
        // Rounds the exact value half to even, as DecimalFormat specifies.
        str_value(ctx, &format!("{:.*}", places, value.abs())).map(Some)
    });
}
