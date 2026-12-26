//! `java/lang/Character`. Its character data comes from [`crate::unicode`].

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::COMPARABLE;
use crate::emitter::{
    ClassBuilder, ConstVal, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PRIVATE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use crate::string::Outcome;
use crate::unicode::{self, category};
use crate::wrapper::{
    box_value, boxed_slot, cache_get, ensure_cache, first_slot, i32_arg, icce, init_recv, init_set, SERIALIZABLE,
};

const ACC_SUPER: u16 = 0x0020;
pub const CLASS: &str = "java/lang/Character";
const CACHE_DESC: &str = "[Ljava/lang/Character;";

type Body = fn(&[Value], &mut NativeCtx<'_>) -> Outcome;

const INSTANCE: &[(&str, &str, Body)] = &[
    ("<init>", "(C)V", |a, c| {
        let recv = init_recv(c, a, "Character.<init>")?;
        init_set(c, recv, Value::Int(i32::from(unit(a, 1)?)), "Character.<init>")?;
        Ok(None)
    }),
    ("charValue", "()C", |a, c| int(value(a, c)?)),
    ("hashCode", "()I", |a, c| int(value(a, c)?)),
    ("toString", "()Ljava/lang/String;", |a, c| {
        let value = value(a, c)?;
        text(c, value)
    }),
    ("compareTo", "(Ljava/lang/Character;)I", |a, c| {
        let this = i32::from(value(a, c)?);
        match boxed_slot(c, a.get(1), CLASS)? {
            Some(Value::Int(that)) => int(this - that),
            _ => Err(JavaFault::NullPointerException),
        }
    }),
    ("equals", "(Ljava/lang/Object;)Z", |a, c| {
        let this = i32::from(value(a, c)?);
        int(matches!(boxed_slot(c, a.get(1), CLASS)?, Some(Value::Int(that)) if that == this))
    }),
];

const STATIC: &[(&str, &str, Body)] = &[
    ("valueOf", "(C)Ljava/lang/Character;", value_of),
    ("toString", "(C)Ljava/lang/String;", |a, c| text(c, unit(a, 0)?)),
    ("compare", "(CC)I", |a, _| int(i32::from(unit(a, 0)?) - i32::from(unit(a, 1)?))),
    ("forDigit", "(II)C", |a, _| {
        let (digit, radix) = (i32_arg(a, 0, "forDigit")?, i32_arg(a, 1, "forDigit")?);
        let known = (2..=36).contains(&radix) && (0..radix).contains(&digit);
        int(if known { char::from_digit(digit as u32, 36).map_or(0, |c| c as i32) } else { 0 })
    }),
    ("isHighSurrogate", "(C)Z", |a, _| int((0xD800..0xDC00).contains(&unit(a, 0)?))),
    ("isLowSurrogate", "(C)Z", |a, _| int((0xDC00..0xE000).contains(&unit(a, 0)?))),
    ("isSurrogatePair", "(CC)Z", |a, _| {
        int((0xD800..0xDC00).contains(&unit(a, 0)?) && (0xDC00..0xE000).contains(&unit(a, 1)?))
    }),
    ("isJavaLetter", "(C)Z", |a, _| int(is_java_start(code_point(a)?))),
    ("isJavaLetterOrDigit", "(C)Z", |a, _| int(is_java_part(code_point(a)?))),
    ("isSpace", "(C)Z", |a, _| int(matches!(unit(a, 0)?, 9 | 10 | 12 | 13 | 32))),
    ("reverseBytes", "(C)C", |a, _| int(unit(a, 0)?.swap_bytes())),
    ("charCount", "(I)I", |a, _| int(if i32_arg(a, 0, "charCount")? >= 0x10000 { 2 } else { 1 })),
];

type Known<T> = fn(u32) -> T;

const TESTS: &[(&str, Known<bool>)] = &[
    ("isDefined", |c| unicode::category(c) != 0),
    ("isDigit", is_digit),
    ("isLetter", is_letter),
    ("isLetterOrDigit", |c| is_letter(c) || is_digit(c)),
    ("isLowerCase", |c| unicode::category(c) == category::LOWERCASE || char::from_u32(c).is_some_and(char::is_lowercase)),
    ("isUpperCase", |c| unicode::category(c) == category::UPPERCASE || char::from_u32(c).is_some_and(char::is_uppercase)),
    ("isTitleCase", |c| unicode::category(c) == category::TITLECASE),
    ("isWhitespace", |c| {
        matches!(c, 9..=13 | 28..=31) || is_space(c) && !matches!(c, 0xA0 | 0x2007 | 0x202F)
    }),
    ("isSpaceChar", is_space),
    ("isISOControl", |c| matches!(c, 0..=0x1F | 0x7F..=0x9F)),
    ("isMirrored", unicode::mirrored),
    ("isIdentifierIgnorable", is_ignorable),
    ("isJavaIdentifierStart", is_java_start),
    ("isJavaIdentifierPart", is_java_part),
    ("isUnicodeIdentifierStart", is_unicode_start),
    ("isUnicodeIdentifierPart", |c| {
        is_unicode_start(c)
            || is_ignorable(c)
            || matches!(
                unicode::category(c),
                category::CONNECTOR | category::DIGIT | category::NON_SPACING_MARK | category::COMBINING_MARK
            )
    }),
];

const LOOKUPS: &[(&str, &str, Known<i32>)] = &[
    ("getType", "I", |c| i32::from(unicode::category(c))),
    ("getDirectionality", "B", unicode::directionality),
    ("getNumericValue", "I", unicode::numeric_value),
];

const MAPPINGS: &[(&str, Known<u32>)] = &[
    ("toUpperCase", unicode::upper),
    ("toLowerCase", unicode::lower),
    ("toTitleCase", unicode::title),
];

const CONSTANTS: &[(&str, &str, i32)] = &[
    ("MIN_VALUE", "C", 0),
    ("MAX_VALUE", "C", 0xFFFF),
    ("MIN_RADIX", "I", 2),
    ("MAX_RADIX", "I", 36),
    ("SIZE", "I", 16),
    ("MIN_HIGH_SURROGATE", "C", 0xD800),
    ("MAX_HIGH_SURROGATE", "C", 0xDBFF),
    ("MIN_LOW_SURROGATE", "C", 0xDC00),
    ("MAX_LOW_SURROGATE", "C", 0xDFFF),
    ("MIN_SURROGATE", "C", 0xD800),
    ("MAX_SURROGATE", "C", 0xDFFF),
    ("MIN_SUPPLEMENTARY_CODE_POINT", "I", 0x10000),
    ("MIN_CODE_POINT", "I", 0),
    ("MAX_CODE_POINT", "I", 0x10_FFFF),
    ("UNASSIGNED", "B", 0),
    ("UPPERCASE_LETTER", "B", 1),
    ("LOWERCASE_LETTER", "B", 2),
    ("TITLECASE_LETTER", "B", 3),
    ("MODIFIER_LETTER", "B", 4),
    ("OTHER_LETTER", "B", 5),
    ("NON_SPACING_MARK", "B", 6),
    ("ENCLOSING_MARK", "B", 7),
    ("COMBINING_SPACING_MARK", "B", 8),
    ("DECIMAL_DIGIT_NUMBER", "B", 9),
    ("LETTER_NUMBER", "B", 10),
    ("OTHER_NUMBER", "B", 11),
    ("SPACE_SEPARATOR", "B", 12),
    ("LINE_SEPARATOR", "B", 13),
    ("PARAGRAPH_SEPARATOR", "B", 14),
    ("CONTROL", "B", 15),
    ("FORMAT", "B", 16),
    ("PRIVATE_USE", "B", 18),
    ("SURROGATE", "B", 19),
    ("DASH_PUNCTUATION", "B", 20),
    ("START_PUNCTUATION", "B", 21),
    ("END_PUNCTUATION", "B", 22),
    ("CONNECTOR_PUNCTUATION", "B", 23),
    ("OTHER_PUNCTUATION", "B", 24),
    ("MATH_SYMBOL", "B", 25),
    ("CURRENCY_SYMBOL", "B", 26),
    ("MODIFIER_SYMBOL", "B", 27),
    ("OTHER_SYMBOL", "B", 28),
    ("INITIAL_QUOTE_PUNCTUATION", "B", 29),
    ("FINAL_QUOTE_PUNCTUATION", "B", 30),
    ("DIRECTIONALITY_UNDEFINED", "B", -1),
    ("DIRECTIONALITY_LEFT_TO_RIGHT", "B", 0),
    ("DIRECTIONALITY_RIGHT_TO_LEFT", "B", 1),
    ("DIRECTIONALITY_RIGHT_TO_LEFT_ARABIC", "B", 2),
    ("DIRECTIONALITY_EUROPEAN_NUMBER", "B", 3),
    ("DIRECTIONALITY_EUROPEAN_NUMBER_SEPARATOR", "B", 4),
    ("DIRECTIONALITY_EUROPEAN_NUMBER_TERMINATOR", "B", 5),
    ("DIRECTIONALITY_ARABIC_NUMBER", "B", 6),
    ("DIRECTIONALITY_COMMON_NUMBER_SEPARATOR", "B", 7),
    ("DIRECTIONALITY_NONSPACING_MARK", "B", 8),
    ("DIRECTIONALITY_BOUNDARY_NEUTRAL", "B", 9),
    ("DIRECTIONALITY_PARAGRAPH_SEPARATOR", "B", 10),
    ("DIRECTIONALITY_SEGMENT_SEPARATOR", "B", 11),
    ("DIRECTIONALITY_WHITESPACE", "B", 12),
    ("DIRECTIONALITY_OTHER_NEUTRALS", "B", 13),
    ("DIRECTIONALITY_LEFT_TO_RIGHT_EMBEDDING", "B", 14),
    ("DIRECTIONALITY_LEFT_TO_RIGHT_OVERRIDE", "B", 15),
    ("DIRECTIONALITY_RIGHT_TO_LEFT_EMBEDDING", "B", 16),
    ("DIRECTIONALITY_RIGHT_TO_LEFT_OVERRIDE", "B", 17),
    ("DIRECTIONALITY_POP_DIRECTIONAL_FORMAT", "B", 18),
];

pub fn class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", "C");
    crate::wrapper::declare_type(&mut b);
    b.field(ACCESS_PRIVATE | ACCESS_STATIC, "cache", CACHE_DESC);
    for &(name, desc, value) in CONSTANTS {
        b.field_const(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, name, desc, ConstVal::Int(value));
    }
    for (name, desc, _) in INSTANCE {
        b.method(ACCESS_PUBLIC | ACCESS_NATIVE, name, desc);
    }
    b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "compareTo", "(Ljava/lang/Object;)I");
    each_static(|name, desc, _| b.method(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, name, desc));
    crate::delegates::declare(&mut b, CLASS);
    let access = ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER;
    b.build_with_interfaces(CLASS, Some("java/lang/Object"), access, &[COMPARABLE, SERIALIZABLE])
}

pub fn register(reg: &mut NativeRegistry) {
    for &(name, desc, body) in INSTANCE {
        reg.register(CLASS, name, desc, body);
    }
    each_static(|name, desc, body| reg.register(CLASS, name, desc, body));
}

fn each_static(mut with: impl FnMut(&str, &str, Box<dyn Fn(&[Value], &mut NativeCtx<'_>) -> Outcome + Send + Sync>)) {
    for &(name, desc, body) in STATIC {
        with(name, desc, Box::new(body));
    }
    for of in ["C", "I"] {
        for &(name, test) in TESTS {
            with(name, &format!("({of})Z"), Box::new(move |a, _| int(test(code_point(a)?))));
        }
        for &(name, returns, lookup) in LOOKUPS {
            with(name, &format!("({of}){returns}"), Box::new(move |a, _| int(lookup(code_point(a)?))));
        }
        for &(name, map) in MAPPINGS {
            with(name, &format!("({of}){of}"), Box::new(move |a, _| int(map(code_point(a)?) as i32)));
        }
        with("digit", &format!("({of}I)I"), Box::new(|a, _| int(digit(code_point(a)?, i32_arg(a, 1, "digit")?))));
    }
}

fn int(value: impl Into<i32>) -> Outcome {
    Ok(Some(Value::Int(value.into())))
}

fn unit(args: &[Value], i: usize) -> Result<u16, JavaFault> {
    Ok(i32_arg(args, i, "Character")? as u16)
}

/// Works for a `char` too, which is passed as an `int`.
fn code_point(args: &[Value]) -> Result<u32, JavaFault> {
    Ok(i32_arg(args, 0, "Character")? as u32)
}

fn value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<u16, JavaFault> {
    let held = match args.first() {
        Some(Value::Ref(obj)) => first_slot(ctx, *obj)?,
        _ => None,
    };
    match held {
        Some(Value::Int(v)) => Ok(v as u16),
        other => Err(icce(format!("Character holds {other:?}"))),
    }
}

fn text(ctx: &mut NativeCtx<'_>, unit: u16) -> Outcome {
    crate::string::new_str(ctx, &[unit]).map(Some)
}

fn value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let v = unit(args, 0)?;
    if v <= 127 {
        let cache = ensure_cache(ctx, CLASS, CACHE_DESC, 0, 127)?;
        return Ok(Some(cache_get(ctx, cache, v as usize, "Character.valueOf")?));
    }
    Ok(Some(Value::Ref(box_value(ctx, CLASS, Value::Int(i32::from(v)))?)))
}

fn digit(c: u32, radix: i32) -> i32 {
    let latin = matches!(c, 0x41..=0x5A | 0x61..=0x7A | 0xFF21..=0xFF3A | 0xFF41..=0xFF5A);
    let value = if latin || is_digit(c) { unicode::numeric_value(c) } else { -1 };
    if (2..=36).contains(&radix) && value < radix { value } else { -1 }
}

fn is_digit(c: u32) -> bool {
    unicode::category(c) == category::DIGIT
}

fn is_letter(c: u32) -> bool {
    (category::UPPERCASE..=category::OTHER_LETTER).contains(&unicode::category(c))
}

fn is_space(c: u32) -> bool {
    (category::SPACE..=category::PARAGRAPH_SEPARATOR).contains(&unicode::category(c))
}

fn is_ignorable(c: u32) -> bool {
    matches!(c, 0..=8 | 0xE..=0x1B | 0x7F..=0x9F) || unicode::category(c) == category::FORMAT
}

fn is_unicode_start(c: u32) -> bool {
    is_letter(c) || unicode::category(c) == category::LETTER_NUMBER
}

fn is_java_start(c: u32) -> bool {
    is_unicode_start(c) || matches!(unicode::category(c), category::CURRENCY | category::CONNECTOR)
}

fn is_java_part(c: u32) -> bool {
    is_java_start(c)
        || is_ignorable(c)
        || matches!(unicode::category(c), category::DIGIT | category::NON_SPACING_MARK | category::COMBINING_MARK)
}
