//! The arithmetic behind `java.math.BigInteger`, whose values are minimal
//! big-endian two's complement `byte[]`s.
//!
//! A native cannot be interrupted, so each one refuses operands that would
//! keep it busy for more than about a second.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};
use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer;
use num_traits::{One, ToPrimitive, Zero};

use crate::io::{arg_int, arg_string, byte_array, bytes_of, bytes_value, icce, str_value};
use crate::raise::throw_new;

const CLASS: &str = "java/math/BigInteger";

const MAX_BITS: u64 = 1 << 20;
/// For the algorithms whose cost grows with the square of the bit count.
const MAX_GCD_BITS: u64 = 1 << 16;
/// Exponent bits times squared modulus words.
const MAX_POWER_COST: u64 = 1 << 30;

type Outcome = Result<Option<Value>, JavaFault>;

pub fn register(reg: &mut NativeRegistry) {
    reg.register(CLASS, "binary", "(I[B[B)[B", binary);
    reg.register(CLASS, "power", "([BI)[B", |args, ctx| {
        let base = arg(args, 0, ctx)?;
        let exponent = arg_int(args, 1, CLASS)?.unsigned_abs();
        if base.bits().saturating_mul(u64::from(exponent)) > MAX_BITS + 64 && base.bits() > 1 {
            return overflow(ctx);
        }
        // Only 0, 1 and -1 get here with an exponent worth shortening.
        let exponent = if base.bits() <= 1 && exponent > 2 { 2 - exponent % 2 } else { exponent };
        give(ctx, &base.pow(exponent))
    });
    reg.register(CLASS, "shift", "([BI)[B", |args, ctx| {
        let value = arg(args, 0, ctx)?;
        let by = arg_int(args, 1, CLASS)?;
        if by >= 0 && value.bits().saturating_add(by as u64) > MAX_BITS && !value.is_zero() {
            return overflow(ctx);
        }
        let shifted = match by {
            _ if value.is_zero() => value,
            0.. => value << by,
            _ => value >> by.unsigned_abs(),
        };
        give(ctx, &shifted)
    });
    reg.register(CLASS, "modPower", "([B[B[B)[B", |args, ctx| {
        let (base, exponent, modulus) = (arg(args, 0, ctx)?, arg(args, 1, ctx)?, arg(args, 2, ctx)?);
        if exponent.sign() == Sign::Minus || modulus.sign() != Sign::Plus {
            return Err(icce("modPower: Java checks the signs".to_string()));
        }
        if power_cost(&exponent.bits(), modulus.magnitude()) > MAX_POWER_COST {
            return overflow(ctx);
        }
        give(ctx, &base.mod_floor(&modulus).modpow(&exponent, &modulus))
    });
    reg.register(CLASS, "inverse", "([B[B)[B", |args, ctx| {
        let (value, modulus) = (arg(args, 0, ctx)?, arg(args, 1, ctx)?);
        if modulus.sign() != Sign::Plus {
            return Err(icce("inverse: Java checks the sign".to_string()));
        }
        if modulus.bits() > MAX_GCD_BITS {
            return overflow(ctx);
        }
        match value.mod_floor(&modulus).modinv(&modulus) {
            Some(inverse) => give(ctx, &inverse),
            None => throw_new(ctx, "java/lang/ArithmeticException", Some("BigInteger not invertible.")),
        }
    });
    reg.register(CLASS, "compare", "([B[B)I", |args, ctx| {
        Ok(Some(Value::Int(arg(args, 0, ctx)?.cmp(&arg(args, 1, ctx)?) as i32)))
    });
    reg.register(CLASS, "minimal", "([B)[B", |args, ctx| {
        let value = arg(args, 0, ctx)?;
        give(ctx, &value)
    });
    reg.register(CLASS, "ofLong", "(J)[B", |args, ctx| match args.first() {
        Some(Value::Long(v)) => give(ctx, &BigInt::from(*v)),
        other => Err(icce(format!("ofLong: expected a long, got {other:?}"))),
    });
    reg.register(CLASS, "parse", "(Ljava/lang/String;I)[B", |args, ctx| {
        let digits = arg_string(ctx, args, 0, CLASS)?;
        let radix = arg_int(args, 1, CLASS)? as u32;
        if digits.len() as u64 > MAX_BITS / u64::from(radix.max(2).ilog2()) {
            return overflow(ctx);
        }
        // The crate's own parser also takes underscores and a second sign.
        let unsigned = digits.strip_prefix('-').unwrap_or(&digits);
        if unsigned.is_empty() || !unsigned.chars().all(|c| c.is_digit(radix)) {
            return Ok(Some(Value::Ref(JRef::NULL)));
        }
        match BigInt::parse_bytes(digits.as_bytes(), radix) {
            Some(value) => give(ctx, &value),
            None => Ok(Some(Value::Ref(JRef::NULL))),
        }
    });
    reg.register(CLASS, "text", "([BI)Ljava/lang/String;", |args, ctx| {
        let value = arg(args, 0, ctx)?;
        let radix = arg_int(args, 1, CLASS)?.clamp(2, 36) as u32;
        str_value(ctx, &value.to_str_radix(radix)).map(Some)
    });
    reg.register(CLASS, "real", "([B)D", |args, ctx| {
        Ok(Some(Value::Double(arg(args, 0, ctx)?.to_f64().unwrap_or(f64::NAN))))
    });
    reg.register(CLASS, "single", "([B)F", |args, ctx| {
        Ok(Some(Value::Float(arg(args, 0, ctx)?.to_f32().unwrap_or(f32::NAN))))
    });
    reg.register(CLASS, "prime", "([BI)Z", |args, ctx| {
        let value = arg(args, 0, ctx)?;
        let certainty = arg_int(args, 1, CLASS)?;
        let rounds = (certainty.max(1).unsigned_abs().div_ceil(2)).min(sufficient_rounds(value.bits()));
        if power_cost(&value.bits(), value.magnitude()).saturating_mul(rounds.into()) > MAX_POWER_COST {
            return overflow(ctx);
        }
        match is_probable_prime(value.magnitude(), rounds) {
            Ok(prime) => Ok(Some(Value::Int(prime.into()))),
            Err(e) => throw_new(ctx, "java/lang/InternalError", Some(&e.to_string())),
        }
    });
}

fn binary(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let (a, b) = (arg(args, 1, ctx)?, arg(args, 2, ctx)?);
    let op = arg_int(args, 0, CLASS)?;
    if b.is_zero() && matches!(op, 3 | 4) {
        return throw_new(ctx, "java/lang/ArithmeticException", Some("BigInteger divide by zero"));
    }
    if op == 5 && a.bits().min(b.bits()) > MAX_GCD_BITS {
        return overflow(ctx);
    }
    let result = match op {
        0 => a + b,
        1 => a - b,
        2 => a * b,
        3 => a / b,
        4 => a % b,
        5 => a.gcd(&b),
        6 => a & b,
        7 => a | b,
        8 => a ^ b,
        _ => return Err(icce(format!("binary: no operation {op}"))),
    };
    give(ctx, &result)
}

fn arg(args: &[Value], i: usize, ctx: &mut NativeCtx<'_>) -> Result<BigInt, JavaFault> {
    let array = byte_array(ctx, args, i, CLASS)?;
    let len = ctx.machine().arr_len_of(array)? as i32;
    Ok(BigInt::from_signed_bytes_be(&bytes_of(ctx, array, 0, len)?))
}

fn give(ctx: &mut NativeCtx<'_>, value: &BigInt) -> Outcome {
    if value.bits() > MAX_BITS {
        return overflow(ctx);
    }
    bytes_value(ctx, &value.to_signed_bytes_be()).map(Some)
}

fn overflow(ctx: &mut NativeCtx<'_>) -> Outcome {
    throw_new(ctx, "java/lang/ArithmeticException", Some("BigInteger would overflow supported range"))
}

fn power_cost(exponent_bits: &u64, modulus: &BigUint) -> u64 {
    let words = modulus.bits().div_ceil(64);
    exponent_bits.saturating_mul(words.saturating_mul(words))
}

/// Enough Miller-Rabin rounds for an error below 2^-100 on a random number.
fn sufficient_rounds(bits: u64) -> u32 {
    match bits {
        0..=99 => 50,
        100..=255 => 27,
        256..=511 => 15,
        _ => 8,
    }
}

fn is_probable_prime(n: &BigUint, rounds: u32) -> Result<bool, getrandom::Error> {
    const SMALL: [u32; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    if n <= &BigUint::one() {
        return Ok(false);
    }
    for p in SMALL {
        if (n % p).is_zero() {
            return Ok(*n == BigUint::from(p));
        }
    }
    let last = n - 1u32;
    let twos = last.trailing_zeros().unwrap_or(0);
    let odd = &last >> twos;
    let mut random = vec![0; n.to_bytes_be().len()];
    for _ in 0..rounds {
        getrandom::fill(&mut random)?;
        let witness = BigUint::from_bytes_be(&random) % (&last - 1u32) + 2u32;
        let mut x = witness.modpow(&odd, n);
        if x.is_one() || x == last {
            continue;
        }
        let passes = (1..twos).any(|_| {
            x = &x * &x % n;
            x == last
        });
        if !passes {
            return Ok(false);
        }
    }
    Ok(true)
}
