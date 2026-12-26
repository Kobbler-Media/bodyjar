//! `java/lang/Math` and `StrictMath`. The transcendental functions come from the `libm` crate, not
//! the host's maths library, so every platform gives the same answer.

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, ConstVal, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC};

pub const CLASS: &str = "java/lang/Math";
/// The two classes with these members; they do not differ here.
pub const CLASSES: [&str; 2] = [CLASS, "java/lang/StrictMath"];

const METHODS: &[(&str, &str)] = &[
    ("abs", "(I)I"),
    ("abs", "(J)J"),
    ("abs", "(F)F"),
    ("abs", "(D)D"),
    ("max", "(II)I"),
    ("max", "(JJ)J"),
    ("max", "(FF)F"),
    ("max", "(DD)D"),
    ("min", "(II)I"),
    ("min", "(JJ)J"),
    ("min", "(FF)F"),
    ("min", "(DD)D"),
    ("floor", "(D)D"),
    ("ceil", "(D)D"),
    ("round", "(D)J"),
    ("round", "(F)I"),
    ("sqrt", "(D)D"),
    ("cbrt", "(D)D"),
    ("pow", "(DD)D"),
    ("exp", "(D)D"),
    ("log", "(D)D"),
    ("log10", "(D)D"),
    ("sin", "(D)D"),
    ("cos", "(D)D"),
    ("tan", "(D)D"),
    ("asin", "(D)D"),
    ("acos", "(D)D"),
    ("atan", "(D)D"),
    ("atan2", "(DD)D"),
    ("IEEEremainder", "(DD)D"),
    ("hypot", "(DD)D"),
    ("signum", "(D)D"),
    ("signum", "(F)F"),
    ("floorDiv", "(II)I"),
    ("floorDiv", "(JJ)J"),
    ("floorMod", "(II)I"),
    ("floorMod", "(JJ)J"),
    ("addExact", "(II)I"),
    ("addExact", "(JJ)J"),
    ("subtractExact", "(II)I"),
    ("subtractExact", "(JJ)J"),
    ("multiplyExact", "(II)I"),
    ("multiplyExact", "(JJ)J"),
    ("toIntExact", "(J)I"),
    ("random", "()D"),
    ("rint", "(D)D"),
    ("cosh", "(D)D"),
    ("sinh", "(D)D"),
    ("tanh", "(D)D"),
    ("expm1", "(D)D"),
    ("log1p", "(D)D"),
    ("scalb", "(DI)D"),
    ("scalb", "(FI)F"),
];

type Function = fn(f64) -> f64;

const UNARY: &[(&str, Function)] = &[
    ("rint", f64::round_ties_even),
    ("cosh", libm::cosh),
    ("sinh", libm::sinh),
    ("tanh", libm::tanh),
    ("expm1", libm::expm1),
    ("log1p", libm::log1p),
];

/// `class` is one of [`CLASSES`].
pub fn class_bytes(class: &str) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, value) in [("E", std::f64::consts::E), ("PI", std::f64::consts::PI)] {
        b.field_const(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, name, "D", ConstVal::Double(value));
    }
    for &(name, desc) in METHODS {
        b.method(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, name, desc);
    }
    crate::delegates::declare(&mut b, CLASS);
    b.build(class, Some("java/lang/Object"), ACCESS_PUBLIC | ACCESS_FINAL | 0x0020)
}

/// `class` is one of [`CLASSES`].
pub fn register(reg: &mut NativeRegistry, class: &'static str) {
    reg.register(class, "abs", "(I)I", abs_i);
    reg.register(class, "abs", "(J)J", abs_l);
    reg.register(class, "abs", "(F)F", abs_f);
    reg.register(class, "abs", "(D)D", abs_d);
    reg.register(class, "max", "(II)I", max_ii);
    reg.register(class, "max", "(JJ)J", max_jj);
    reg.register(class, "max", "(FF)F", max_ff);
    reg.register(class, "max", "(DD)D", max_dd);
    reg.register(class, "min", "(II)I", min_ii);
    reg.register(class, "min", "(JJ)J", min_jj);
    reg.register(class, "min", "(FF)F", min_ff);
    reg.register(class, "min", "(DD)D", min_dd);
    reg.register(class, "floor", "(D)D", floor_d);
    reg.register(class, "ceil", "(D)D", ceil_d);
    reg.register(class, "round", "(D)J", round_d_native);
    reg.register(class, "round", "(F)I", round_f_native);
    reg.register(class, "sqrt", "(D)D", sqrt_d);
    reg.register(class, "cbrt", "(D)D", cbrt_d);
    reg.register(class, "pow", "(DD)D", pow_dd);
    reg.register(class, "exp", "(D)D", exp_d);
    reg.register(class, "log", "(D)D", log_d);
    reg.register(class, "log10", "(D)D", log10_d);
    reg.register(class, "sin", "(D)D", sin_d);
    reg.register(class, "cos", "(D)D", cos_d);
    reg.register(class, "tan", "(D)D", tan_d);
    reg.register(class, "asin", "(D)D", asin_d);
    reg.register(class, "acos", "(D)D", acos_d);
    reg.register(class, "atan", "(D)D", atan_d);
    reg.register(class, "atan2", "(DD)D", atan2_dd);
    reg.register(class, "IEEEremainder", "(DD)D", ieee_remainder_native);
    reg.register(class, "hypot", "(DD)D", hypot_native);
    reg.register(class, "signum", "(D)D", signum_d);
    reg.register(class, "signum", "(F)F", signum_f);
    reg.register(class, "floorDiv", "(II)I", floor_div_ii);
    reg.register(class, "floorDiv", "(JJ)J", floor_div_jj);
    reg.register(class, "floorMod", "(II)I", floor_mod_ii);
    reg.register(class, "floorMod", "(JJ)J", floor_mod_jj);
    reg.register(class, "addExact", "(II)I", add_exact_ii);
    reg.register(class, "addExact", "(JJ)J", add_exact_jj);
    reg.register(class, "subtractExact", "(II)I", sub_exact_ii);
    reg.register(class, "subtractExact", "(JJ)J", sub_exact_jj);
    reg.register(class, "multiplyExact", "(II)I", mul_exact_ii);
    reg.register(class, "multiplyExact", "(JJ)J", mul_exact_jj);
    reg.register(class, "toIntExact", "(J)I", to_int_exact);
    reg.register(class, "random", "()D", random);
    reg.register(class, "scalb", "(DI)D", |a, _| {
        Ok(Some(Value::Double(libm::scalbn(f64_arg(a, 0, "scalb")?, i32_arg(a, 1, "scalb")?))))
    });
    reg.register(class, "scalb", "(FI)F", |a, _| {
        Ok(Some(Value::Float(libm::scalbnf(f32_arg(a, 0, "scalb")?, i32_arg(a, 1, "scalb")?))))
    });
    for &(name, f) in UNARY {
        reg.register(class, name, "(D)D", move |a, _| Ok(Some(Value::Double(f(f64_arg(a, 0, name)?)))));
    }
}

fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

fn i32_arg(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected an int, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn i64_arg(args: &[Value], i: usize, what: &str) -> Result<i64, JavaFault> {
    match args.get(i) {
        Some(Value::Long(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a long, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn f32_arg(args: &[Value], i: usize, what: &str) -> Result<f32, JavaFault> {
    match args.get(i) {
        Some(Value::Float(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a float, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn f64_arg(args: &[Value], i: usize, what: &str) -> Result<f64, JavaFault> {
    match args.get(i) {
        Some(Value::Double(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a double, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn arith_overflow(what: &str) -> JavaFault {
    JavaFault::ArithmeticOverflow {
        what: what.to_string(),
    }
}

fn abs_i(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Int(i32_arg(args, 0, "Math.abs(I)I")?.wrapping_abs())))
}

fn abs_l(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(i64_arg(args, 0, "Math.abs(J)J")?.wrapping_abs())))
}

fn abs_f(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Float(f32_arg(args, 0, "Math.abs(F)F")?.abs())))
}

fn abs_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(f64_arg(args, 0, "Math.abs(D)D")?.abs())))
}

fn signum_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let d = f64_arg(args, 0, "Math.signum(D)D")?;
    Ok(Some(Value::Double(if d > 0.0 {
        1.0
    } else if d < 0.0 {
        -1.0
    } else {
        d
    })))
}

fn signum_f(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let f = f32_arg(args, 0, "Math.signum(F)F")?;
    Ok(Some(Value::Float(if f > 0.0 {
        1.0
    } else if f < 0.0 {
        -1.0
    } else {
        f
    })))
}

fn max_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.max(II)I")?;
    let b = i32_arg(args, 1, "Math.max(II)I")?;
    Ok(Some(Value::Int(a.max(b))))
}

fn max_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.max(JJ)J")?;
    let b = i64_arg(args, 1, "Math.max(JJ)J")?;
    Ok(Some(Value::Long(a.max(b))))
}

fn max_ff(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = f32_arg(args, 0, "Math.max(FF)F")?;
    let b = f32_arg(args, 1, "Math.max(FF)F")?;
    Ok(Some(Value::Float(max_f32(a, b))))
}

fn max_dd(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = f64_arg(args, 0, "Math.max(DD)D")?;
    let b = f64_arg(args, 1, "Math.max(DD)D")?;
    Ok(Some(Value::Double(max_f64(a, b))))
}

fn min_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.min(II)I")?;
    let b = i32_arg(args, 1, "Math.min(II)I")?;
    Ok(Some(Value::Int(a.min(b))))
}

fn min_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.min(JJ)J")?;
    let b = i64_arg(args, 1, "Math.min(JJ)J")?;
    Ok(Some(Value::Long(a.min(b))))
}

fn min_ff(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = f32_arg(args, 0, "Math.min(FF)F")?;
    let b = f32_arg(args, 1, "Math.min(FF)F")?;
    Ok(Some(Value::Float(min_f32(a, b))))
}

fn min_dd(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = f64_arg(args, 0, "Math.min(DD)D")?;
    let b = f64_arg(args, 1, "Math.min(DD)D")?;
    Ok(Some(Value::Double(min_f64(a, b))))
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        // Two negative zeros give -0.0, any other pair of zeros 0.0.
        return if a == 0.0 {
            if a.is_sign_positive() || b.is_sign_positive() {
                0.0
            } else {
                -0.0
            }
        } else {
            a
        };
    }
    if a > b {
        a
    } else {
        b
    }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == b {
        return if a == 0.0 { -0.0 } else { a };
    }
    if a < b {
        a
    } else {
        b
    }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == b {
        return if a == 0.0 {
            if a.is_sign_positive() || b.is_sign_positive() {
                0.0
            } else {
                -0.0
            }
        } else {
            a
        };
    }
    if a > b {
        a
    } else {
        b
    }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == b {
        return if a == 0.0 { -0.0 } else { a };
    }
    if a < b {
        a
    } else {
        b
    }
}

fn floor_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(f64_arg(args, 0, "Math.floor(D)D")?.floor())))
}

fn ceil_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(f64_arg(args, 0, "Math.ceil(D)D")?.ceil())))
}

fn round_d(a: f64) -> i64 {
    // Not `(a + 0.5).floor()`, whose sum rounds up to 1 for 0.49999999999999994.
    let below = a.floor();
    (if a - below >= 0.5 { below + 1.0 } else { below }) as i64
}

fn round_f(a: f32) -> i32 {
    (f64::from(a) + 0.5).floor() as i32
}

fn round_d_native(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(round_d(f64_arg(
        args, 0, "Math.round(D)J",
    )?))))
}

fn round_f_native(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Int(round_f(f32_arg(
        args, 0, "Math.round(F)I",
    )?))))
}

fn sqrt_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(f64_arg(args, 0, "Math.sqrt(D)D")?.sqrt())))
}

fn cbrt_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::cbrt(f64_arg(args, 0, "Math.cbrt(D)D")?))))
}

fn pow_value(a: f64, b: f64) -> f64 {
    // Java gives NaN here, C's `pow` 1.0.
    if (a == 1.0 || a == -1.0) && (b.is_nan() || b.is_infinite()) {
        return f64::NAN;
    }
    libm::pow(a, b)
}

fn pow_dd(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = f64_arg(args, 0, "Math.pow(DD)D")?;
    let b = f64_arg(args, 1, "Math.pow(DD)D")?;
    Ok(Some(Value::Double(pow_value(a, b))))
}

fn exp_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::exp(f64_arg(args, 0, "Math.exp(D)D")?))))
}

fn log_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::log(f64_arg(args, 0, "Math.log(D)D")?))))
}

fn log10_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::log10(f64_arg(args, 0, "Math.log10(D)D")?))))
}

fn sin_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::sin(f64_arg(args, 0, "Math.sin(D)D")?))))
}

fn cos_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::cos(f64_arg(args, 0, "Math.cos(D)D")?))))
}

fn tan_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::tan(f64_arg(args, 0, "Math.tan(D)D")?))))
}

fn asin_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::asin(f64_arg(args, 0, "Math.asin(D)D")?))))
}

fn acos_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::acos(f64_arg(args, 0, "Math.acos(D)D")?))))
}

fn atan_d(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Double(libm::atan(f64_arg(args, 0, "Math.atan(D)D")?))))
}

fn atan2_dd(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let y = f64_arg(args, 0, "Math.atan2(DD)D")?;
    let x = f64_arg(args, 1, "Math.atan2(DD)D")?;
    Ok(Some(Value::Double(libm::atan2(y, x))))
}

/// The magnitude of a finite number, as a whole number times a power of two.
fn significand_and_exponent(v: f64) -> (u64, i32) {
    let fraction = v.to_bits() & ((1 << 52) - 1);
    match (v.to_bits() >> 52 & 0x7ff) as i32 {
        0 => (fraction, -1074),
        e => (fraction | 1 << 52, e - 1075),
    }
}

/// `x - p * n` for the whole number `n` nearest to `x / p`, the even one of two as near. It is
/// always exact, so whole numbers of the smaller unit are enough to work it out.
pub fn ieee_remainder(x: f64, p: f64) -> f64 {
    if x.is_nan() || p.is_nan() || x.is_infinite() || p == 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || p.is_infinite() {
        return x;
    }
    let ((x_units, x_exp), (p_units, p_exp)) = (significand_and_exponent(x), significand_and_exponent(p));
    let (unit, mut rest, divisor) = if x_exp >= p_exp {
        (p_exp, u128::from(x_units), i128::from(p_units))
    } else if p_exp - x_exp == 1 {
        (x_exp, u128::from(x_units), i128::from(p_units) * 2)
    } else {
        // Less than half of `p`.
        return x;
    };
    // Modulo twice the divisor, which keeps whether the quotient is odd.
    let twice = divisor as u128 * 2;
    let mut shift = x_exp - unit;
    rest %= twice;
    while shift > 0 {
        let step = shift.min(64);
        rest = (rest << step) % twice;
        shift -= step;
    }
    let (odd, rest) = (rest as i128 >= divisor, rest as i128 % divisor);
    let above = rest * 2 > divisor || (rest * 2 == divisor && odd);
    let units = if above { rest - divisor } else { rest };
    let magnitude = libm::scalbn(units as f64, unit);
    if x.is_sign_negative() {
        -magnitude
    } else {
        magnitude
    }
}

fn ieee_remainder_native(
    args: &[Value],
    _: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let x = f64_arg(args, 0, "Math.IEEEremainder(DD)D")?;
    let p = f64_arg(args, 1, "Math.IEEEremainder(DD)D")?;
    Ok(Some(Value::Double(ieee_remainder(x, p))))
}

// Divides by the larger operand first, because its square can overflow.

pub fn hypot(x: f64, y: f64) -> f64 {
    let ax = x.abs();
    let ay = y.abs();
    if ax.is_infinite() || ay.is_infinite() {
        return f64::INFINITY;
    }
    if ax.is_nan() || ay.is_nan() {
        return f64::NAN;
    }
    let (big, small) = if ax >= ay { (ax, ay) } else { (ay, ax) };
    if big == 0.0 {
        return 0.0;
    }
    let r = small / big;
    big * (1.0 + r * r).sqrt()
}

fn hypot_native(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let x = f64_arg(args, 0, "Math.hypot(DD)D")?;
    let y = f64_arg(args, 1, "Math.hypot(DD)D")?;
    Ok(Some(Value::Double(hypot(x, y))))
}

fn floor_div_i(a: i32, b: i32) -> Result<i32, JavaFault> {
    if b == 0 {
        return Err(JavaFault::ArithmeticByZero);
    }
    let q = a.wrapping_div(b);
    let r = a.wrapping_rem(b);
    // Rust rounds toward zero; floor rounds down when the signs differ.
    if r != 0 && (r < 0) != (b < 0) {
        Ok(q.wrapping_sub(1))
    } else {
        Ok(q)
    }
}

fn floor_mod_i(a: i32, b: i32) -> Result<i32, JavaFault> {
    if b == 0 {
        return Err(JavaFault::ArithmeticByZero);
    }
    let r = a.wrapping_rem(b);
    if r != 0 && (r < 0) != (b < 0) {
        Ok(r.wrapping_add(b))
    } else {
        Ok(r)
    }
}

fn floor_div_l(a: i64, b: i64) -> Result<i64, JavaFault> {
    if b == 0 {
        return Err(JavaFault::ArithmeticByZero);
    }
    let q = a.wrapping_div(b);
    let r = a.wrapping_rem(b);
    if r != 0 && (r < 0) != (b < 0) {
        Ok(q.wrapping_sub(1))
    } else {
        Ok(q)
    }
}

fn floor_mod_l(a: i64, b: i64) -> Result<i64, JavaFault> {
    if b == 0 {
        return Err(JavaFault::ArithmeticByZero);
    }
    let r = a.wrapping_rem(b);
    if r != 0 && (r < 0) != (b < 0) {
        Ok(r.wrapping_add(b))
    } else {
        Ok(r)
    }
}

fn floor_div_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.floorDiv(II)I")?;
    let b = i32_arg(args, 1, "Math.floorDiv(II)I")?;
    Ok(Some(Value::Int(floor_div_i(a, b)?)))
}

fn floor_div_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.floorDiv(JJ)J")?;
    let b = i64_arg(args, 1, "Math.floorDiv(JJ)J")?;
    Ok(Some(Value::Long(floor_div_l(a, b)?)))
}

fn floor_mod_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.floorMod(II)I")?;
    let b = i32_arg(args, 1, "Math.floorMod(II)I")?;
    Ok(Some(Value::Int(floor_mod_i(a, b)?)))
}

fn floor_mod_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.floorMod(JJ)J")?;
    let b = i64_arg(args, 1, "Math.floorMod(JJ)J")?;
    Ok(Some(Value::Long(floor_mod_l(a, b)?)))
}

fn add_exact_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.addExact(II)I")?;
    let b = i32_arg(args, 1, "Math.addExact(II)I")?;
    Ok(Some(Value::Int(
        a.checked_add(b).ok_or_else(|| arith_overflow("integer overflow"))?,
    )))
}

fn add_exact_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.addExact(JJ)J")?;
    let b = i64_arg(args, 1, "Math.addExact(JJ)J")?;
    Ok(Some(Value::Long(
        a.checked_add(b).ok_or_else(|| arith_overflow("long overflow"))?,
    )))
}

fn sub_exact_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.subtractExact(II)I")?;
    let b = i32_arg(args, 1, "Math.subtractExact(II)I")?;
    Ok(Some(Value::Int(
        a.checked_sub(b).ok_or_else(|| arith_overflow("integer overflow"))?,
    )))
}

fn sub_exact_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.subtractExact(JJ)J")?;
    let b = i64_arg(args, 1, "Math.subtractExact(JJ)J")?;
    Ok(Some(Value::Long(
        a.checked_sub(b).ok_or_else(|| arith_overflow("long overflow"))?,
    )))
}

fn mul_exact_ii(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Math.multiplyExact(II)I")?;
    let b = i32_arg(args, 1, "Math.multiplyExact(II)I")?;
    Ok(Some(Value::Int(
        a.checked_mul(b).ok_or_else(|| arith_overflow("integer overflow"))?,
    )))
}

fn mul_exact_jj(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.multiplyExact(JJ)J")?;
    let b = i64_arg(args, 1, "Math.multiplyExact(JJ)J")?;
    Ok(Some(Value::Long(
        a.checked_mul(b).ok_or_else(|| arith_overflow("long overflow"))?,
    )))
}

fn to_int_exact(args: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Math.toIntExact(J)I")?;
    Ok(Some(Value::Int(
        i32::try_from(a).map_err(|_| arith_overflow("integer overflow"))?,
    )))
}

fn random(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = args;
    Ok(Some(Value::Double(ctx.next_random())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(x: f64) -> i64 {
        x.to_bits() as i64
    }

    #[test]
    fn ieee_remainder_matches_jdk27_corpus() {
        let cases: &[(f64, f64, i64)] = &[
            (3.0, 2.0, -4616189618054758400),
            (std::f64::consts::PI, 2.0, -4617464971298649184),
            (-3.0, 2.0, 4607182418800017408),
            (1.0, 2.0, 4607182418800017408),
            (2.5, 1.0, 4602678819172646912),
            (-2.5, 1.0, -4620693217682128896),
            (0.5, 2.0, 4602678819172646912),
            (4.0, 2.0, 0),
            (1e17, 3.0, 4607182418800017408),
            (1e300, 7.0, 4607182418800017408),
        ];
        for &(x, p, want) in cases {
            assert_eq!(db(ieee_remainder(x, p)), want, "IEEEremainder({x}, {p})");
        }
    }

    #[test]
    fn hypot_matches_jdk27_corpus() {
        let cases: &[(f64, f64, i64)] = &[
            (3.0, 4.0, 4617315517961601024),
            (1.0, 2.0, 4612217596255138984),
            (1e200, 1e200, 7601389629357644631),
            (1e-200, 1e-200, 1617163860496020496),
            (0.0, 0.0, 0),
            (-3.0, 4.0, 4617315517961601024),
            (1e308, 1e308, 9216947043162673653),
            (f64::INFINITY, 1.0, 9218868437227405312),
            (f64::NAN, 0.0, 9221120237041090560),
        ];
        for &(x, y, want) in cases {
            assert_eq!(db(hypot(x, y)), want, "hypot({x}, {y})");
        }
    }

    #[test]
    fn floor_div_mod_matches_jdk27_corpus() {
        assert_eq!(floor_div_i(-5, 2).unwrap(), -3);
        assert_eq!(floor_div_i(5, -2).unwrap(), -3);
        assert_eq!(floor_div_i(-5, -2).unwrap(), 2);
        assert_eq!(floor_div_i(i32::MIN, -1).unwrap(), i32::MIN);
        assert_eq!(floor_div_i(i32::MIN, 3).unwrap(), -715827883);
        assert_eq!(floor_mod_i(-5, 3).unwrap(), 1);
        assert_eq!(floor_mod_i(5, -3).unwrap(), -1);
        assert_eq!(floor_mod_i(-5, -3).unwrap(), -2);
        assert_eq!(floor_mod_i(i32::MIN, -1).unwrap(), 0);
        assert_eq!(floor_mod_i(i32::MIN, 7).unwrap(), 5);
        assert_eq!(floor_div_l(i64::MIN, -1).unwrap(), i64::MIN);
        assert_eq!(floor_mod_l(i64::MIN, -1).unwrap(), 0);
        assert_eq!(floor_div_i(7, -2).unwrap(), -4);
        assert_eq!(floor_mod_i(7, -2).unwrap(), -1);
        assert!(matches!(floor_div_i(1, 0), Err(JavaFault::ArithmeticByZero)));
    }

    #[test]
    fn max_min_signed_zero_and_nan() {
        assert_eq!(db(max_f64(0.0, -0.0)), 0);
        assert_eq!(db(min_f64(0.0, -0.0)), -9223372036854775808);
        assert_eq!(db(max_f64(-0.0, -0.0)), -9223372036854775808);
        assert_eq!(db(max_f64(-0.0, 0.0)), 0);
        assert_eq!(db(min_f64(-0.0, -0.0)), -9223372036854775808);
        assert_eq!(max_f32(-0.0, -0.0).to_bits(), 0x8000_0000);
        assert_eq!(min_f32(-0.0, -0.0).to_bits(), 0x8000_0000);
        assert!(max_f64(f64::NAN, 1.0).is_nan());
        assert!(max_f64(1.0, f64::NAN).is_nan());
        assert_eq!(db(max_f64(f64::NEG_INFINITY, f64::INFINITY)), 9218868437227405312);
        assert_eq!(db(min_f64(f64::NEG_INFINITY, f64::INFINITY)), -4503599627370496);
        assert_eq!(db(max_f64(1.5, 2.5)), db(2.5));
    }

    #[test]
    fn round_edges() {
        assert_eq!(round_d(-0.5), 0);
        assert_eq!(round_d(2.5), 3);
        assert_eq!(round_d(-2.5), -2);
        assert_eq!(round_d(0.49999999999999994), 0);
        assert_eq!(round_d(0.49999999999999994f64.next_down()), 0);
        assert_eq!(round_d(0.49999999999999994f64.next_up()), 1);
        assert_eq!(round_d(4503599627370495.5), 4503599627370496);
        assert_eq!(round_d(-4503599627370495.5), -4503599627370495);
        assert_eq!(round_d(f64::from_bits(1)), 0); // Double.MIN_VALUE
        assert_eq!(round_d(f64::MAX), i64::MAX);
        assert_eq!(round_d(-1.5), -1);
        assert_eq!(round_d(f64::INFINITY), i64::MAX);
        assert_eq!(round_d(f64::NEG_INFINITY), i64::MIN);
        assert_eq!(round_d(f64::NAN), 0);
        assert_eq!(round_f(0.49999997f32), 0);
        assert_eq!(round_f(-0.49999997f32), 0);
        assert_eq!(round_f(-0.5f32), 0);
        assert_eq!(round_f(2.5f32), 3);
        assert_eq!(round_f(-2.5f32), -2);
        assert_eq!(round_f(f32::NAN), 0);
        assert_eq!(round_f(f32::INFINITY), i32::MAX);
        assert_eq!(round_f(f32::NEG_INFINITY), i32::MIN);
    }

    #[test]
    fn pow_unit_base_special_cases() {
        let nan_bits = 0x7ff8_0000_0000_0000u64;
        assert_eq!(pow_value(1.0, f64::NAN).to_bits(), nan_bits);
        assert_eq!(pow_value(-1.0, f64::NAN).to_bits(), nan_bits);
        assert_eq!(pow_value(1.0, f64::INFINITY).to_bits(), nan_bits);
        assert_eq!(pow_value(1.0, f64::NEG_INFINITY).to_bits(), nan_bits);
        assert_eq!(pow_value(-1.0, f64::INFINITY).to_bits(), nan_bits);
        assert_eq!(pow_value(-1.0, f64::NEG_INFINITY).to_bits(), nan_bits);
        assert_eq!(pow_value(1.0, 2.5).to_bits(), 1.0f64.to_bits());
        assert_eq!(pow_value(2.0, f64::NAN).to_bits(), nan_bits);
        assert_eq!(pow_value(f64::NAN, 0.0).to_bits(), 1.0f64.to_bits());
    }
}
