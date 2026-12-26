//! The text `Double.parseDouble` and `Float.parseFloat` take, after the grammar in the documentation of
//! `Double.valueOf`. Decimal text is left to Rust, which rounds correctly; hexadecimal text is rounded here.

/// Why text is no number; Java has a message for each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanErr {
    /// Nothing but white space.
    Empty,
    /// Two decimal points.
    MultiplePoints,
    /// Anything else.
    ForInput,
}

/// A number without its sign.
enum Magnitude {
    NotANumber,
    Infinite,
    /// What `FromStr` reads.
    Decimal(String),
    /// `mantissa` times two to the power of `scale`.
    Binary { mantissa: u128, scale: i64 },
}

/// Beyond every exponent that makes a difference, for digits that fit in memory.
const FAR: i64 = 1 << 40;

/// The value of `s` as a `double`.
pub fn parse_double(s: &str) -> Result<f64, ScanErr> {
    let (negative, magnitude) = scan(s)?;
    let value = match magnitude {
        Magnitude::NotANumber => f64::NAN,
        Magnitude::Infinite => f64::INFINITY,
        Magnitude::Decimal(text) => text.parse().map_err(|_| ScanErr::ForInput)?,
        Magnitude::Binary { mantissa, scale } => f64::from_bits(round(mantissa, scale, 53, -1074, 2047)),
    };
    Ok(if negative { -value } else { value })
}

/// The value of `s` as a `float`.
pub fn parse_float(s: &str) -> Result<f32, ScanErr> {
    let (negative, magnitude) = scan(s)?;
    let value = match magnitude {
        Magnitude::NotANumber => f32::NAN,
        Magnitude::Infinite => f32::INFINITY,
        Magnitude::Decimal(text) => text.parse().map_err(|_| ScanErr::ForInput)?,
        Magnitude::Binary { mantissa, scale } => f32::from_bits(round(mantissa, scale, 24, -149, 255) as u32),
    };
    Ok(if negative { -value } else { value })
}

/// The sign and the rest.
fn scan(s: &str) -> Result<(bool, Magnitude), ScanErr> {
    let s = s.trim_matches(|c: char| c <= ' ');
    if s.is_empty() {
        return Err(ScanErr::Empty);
    }
    let negative = s.starts_with('-');
    let body = s.strip_prefix(['-', '+']).unwrap_or(s);
    let magnitude = match body {
        "NaN" => return Ok((false, Magnitude::NotANumber)),
        "Infinity" => Magnitude::Infinite,
        _ => match body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
            Some(hex) => {
                let (digits, exponent) = parts(hex, true)?;
                binary(digits, exponent.ok_or(ScanErr::ForInput)?)
            }
            None => {
                let (digits, exponent) = parts(body, false)?;
                Magnitude::Decimal(format!("{digits}e{}", exponent.unwrap_or(0)))
            }
        },
    };
    Ok((negative, magnitude))
}

/// The digits, with their point, and the exponent, once the text is known to be well formed.
fn parts(text: &str, hex: bool) -> Result<(&str, Option<i64>), ScanErr> {
    let mut points = 0;
    let mut end = 0;
    for b in text.bytes() {
        if b == b'.' {
            points += 1;
            if points > 1 {
                return Err(ScanErr::MultiplePoints);
            }
        } else if !b.is_ascii_digit() && !(hex && b.is_ascii_hexdigit()) {
            break;
        }
        end += 1;
    }
    if end == points {
        return Err(ScanErr::ForInput);
    }
    let (digits, mut rest) = text.split_at(end);
    let mut exponent = None;
    if let Some(power) = rest.strip_prefix(if hex { ['p', 'P'] } else { ['e', 'E'] }) {
        let below = power.starts_with('-');
        let power = power.strip_prefix(['-', '+']).unwrap_or(power);
        let (number, after) = power.split_at(power.bytes().take_while(u8::is_ascii_digit).count());
        if number.is_empty() {
            return Err(ScanErr::ForInput);
        }
        let size = number.bytes().fold(0, |v, b| FAR.min(v * 10 + i64::from(b - b'0')));
        exponent = Some(if below { -size } else { size });
        rest = after;
    }
    if matches!(rest, "" | "f" | "F" | "d" | "D") { Ok((digits, exponent)) } else { Err(ScanErr::ForInput) }
}

/// Hexadecimal digits as a number. Of more than fit, only whether any is not zero matters.
fn binary(digits: &str, exponent: i64) -> Magnitude {
    let mut mantissa = 0u128;
    let mut scale = exponent;
    let mut fraction = false;
    let mut more = false;
    for b in digits.bytes() {
        let Some(digit) = char::from(b).to_digit(16) else {
            fraction = true;
            continue;
        };
        if mantissa >> 120 == 0 {
            mantissa = mantissa << 4 | u128::from(digit);
            scale -= if fraction { 4 } else { 0 };
        } else {
            more |= digit != 0;
            scale += if fraction { 0 } else { 4 };
        }
    }
    Magnitude::Binary { mantissa: mantissa << 1 | u128::from(more), scale: scale - 1 }
}

/// The bits of the float nearest to `mantissa * 2^scale`, the even one of two. The type has `digits` bits of
/// precision, `2^lowest` as its least value and `infinite` as the exponent field of infinity.
fn round(mantissa: u128, scale: i64, digits: u32, lowest: i64, infinite: u64) -> u64 {
    if mantissa == 0 {
        return 0;
    }
    let length = 128 - mantissa.leading_zeros();
    // One unit of the result is 2^unit.
    let mut unit = (scale + i64::from(length) - i64::from(digits)).max(lowest);
    let mut units = if scale >= unit {
        (mantissa << (scale - unit)) as u64
    } else {
        match u32::try_from(unit - scale) {
            Ok(shift) if shift <= length => {
                let rest = mantissa << (128 - shift);
                let whole = mantissa.checked_shr(shift).unwrap_or(0) as u64;
                let half = 1 << 127;
                whole + u64::from(rest > half || rest == half && whole & 1 == 1)
            }
            // Less than half a unit.
            _ => 0,
        }
    };
    let top = 1 << (digits - 1);
    if units == top << 1 {
        units = top;
        unit += 1;
    }
    if units < top {
        return units;
    }
    let field = (unit - lowest + 1) as u64;
    if field >= infinite { infinite << (digits - 1) } else { field << (digits - 1) | (units - top) }
}
