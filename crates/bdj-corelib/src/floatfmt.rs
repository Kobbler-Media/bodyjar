//! `Float.toString` and `Double.toString`: decimal from 10^-3 up to 10^7 and scientific outside
//! that, always with a fraction digit. The digits are the shortest that read back as the same
//! value, but at least two if two are nearer: 4.9E-324, not 5.0E-324.

use std::fmt::Write as _;

/// Format an `f32` the way `Float.toString` does.
pub fn float_to_string(x: f32) -> String {
    java_float_to_string(x)
}

/// Format an `f64` the way `Double.toString` does.
pub fn double_to_string(x: f64) -> String {
    java_float_to_string(x)
}

fn java_float_to_string<T>(x: T) -> String
where
    T: FloatFormat,
{
    if x.is_special() {
        return x.special_to_string();
    }
    let neg = x.is_negative_zero();
    let abs = x.abs();
    let sci = abs.to_exponent_string();
    let sci = if sci.contains('.') { even_tie(&abs, sci) } else { two_digits(&abs).unwrap_or(sci) };
    let (mantissa, exp) = sci.split_once('e').expect("LowerExp always has an exponent");
    let exp10: i32 = exp.parse().expect("LowerExp exponent is decimal");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let sign = if neg { "-" } else { "" };
    if (-3..=6).contains(&exp10) {
        format!("{sign}{}", decimal_form(&digits, exp10))
    } else {
        let mut s = String::from(sign);
        s.push_str(&digits[..1]);
        s.push('.');
        if digits.len() > 1 {
            s.push_str(&digits[1..]);
        } else {
            s.push('0');
        }
        s.push('E');
        let _ = write!(s, "{exp10}");
        s
    }
}

/// The nearest two digits, if there are two and they read back as the value.
fn two_digits<T: FloatFormat>(abs: &T) -> Option<String> {
    Some(abs.nearest(1)).filter(|s| !s.contains(".0") && abs.is(s))
}

/// Halfway between two texts of the same length Rust takes the upper, Java the one with the even last digit.
fn even_tie<T: FloatFormat>(abs: &T, sci: String) -> String {
    let (mantissa, exp) = sci.split_once('e').expect("LowerExp always has an exponent");
    let (head, last) = mantissa.split_at(mantissa.len() - 1);
    let lower = match last {
        "1" => "0",
        "3" => "2",
        "5" => "4",
        "7" => "6",
        "9" => "8",
        _ => return sci,
    };
    let exact = abs.nearest(mantissa.len() + 25);
    let below = exact.strip_prefix(head).and_then(|s| s.strip_prefix(lower)).and_then(|s| s.strip_prefix('5'));
    let halfway = below.is_some_and(|s| s.split('e').next().is_some_and(|zeros| zeros.bytes().all(|b| b == b'0')));
    let even = format!("{head}{lower}e{exp}");
    if halfway && abs.is(&even) { even } else { sci }
}

fn decimal_form(digits: &str, exp10: i32) -> String {
    let k = exp10 + 1;
    let n = digits.len() as i32;
    let mut s = String::new();
    if k <= 0 {
        s.push('0');
        s.push('.');
        for _ in 0..(-k) {
            s.push('0');
        }
        s.push_str(digits);
    } else if k >= n {
        // Pad to the decimal point: 100.0 is the digit 1 at exponent 2.
        s.push_str(digits);

        s.push_str(&"0".repeat((k - n) as usize));
        s.push('.');
        s.push('0');
    } else {
        s.push_str(&digits[..k as usize]);
        s.push('.');
        s.push_str(&digits[k as usize..]);
    }
    s
}

trait FloatFormat {
    fn is_special(&self) -> bool;
    /// The JDK's spelling of the special values.
    fn special_to_string(&self) -> String;
    /// Whether the sign is negative, -0.0 included.
    fn is_negative_zero(&self) -> bool;
    fn abs(&self) -> Self;
    /// Shortest round-trip scientific notation, Rust's `{:e}`.
    fn to_exponent_string(&self) -> String;
    /// The nearest with so many digits after the point, as `{:e}`.
    fn nearest(&self, places: usize) -> String;
    /// Whether the text reads back as the value.
    fn is(&self, text: &str) -> bool;
}

impl FloatFormat for f32 {
    fn is_special(&self) -> bool {
        self.is_nan() || self.is_infinite()
    }
    fn special_to_string(&self) -> String {
        if self.is_nan() {
            "NaN".to_string()
        } else if *self > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    }
    fn is_negative_zero(&self) -> bool {
        self.is_sign_negative()
    }
    fn abs(&self) -> Self {
        f32::abs(*self)
    }
    fn to_exponent_string(&self) -> String {
        format!("{self:e}")
    }
    fn nearest(&self, places: usize) -> String {
        format!("{self:.places$e}")
    }
    fn is(&self, text: &str) -> bool {
        text.parse() == Ok(*self)
    }
}

impl FloatFormat for f64 {
    fn is_special(&self) -> bool {
        self.is_nan() || self.is_infinite()
    }
    fn special_to_string(&self) -> String {
        if self.is_nan() {
            "NaN".to_string()
        } else if *self > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    }
    fn is_negative_zero(&self) -> bool {
        self.is_sign_negative()
    }
    fn abs(&self) -> Self {
        f64::abs(*self)
    }
    fn to_exponent_string(&self) -> String {
        format!("{self:e}")
    }
    fn nearest(&self, places: usize) -> String {
        format!("{self:.places$e}")
    }
    fn is(&self, text: &str) -> bool {
        text.parse() == Ok(*self)
    }
}