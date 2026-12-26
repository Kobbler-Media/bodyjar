//! The `java.util.Properties` file format behind `Properties.load`.

use bdj_vm::mem::objmodel;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::io::arg_int;
use crate::string::char_array_units;

pub fn register(reg: &mut NativeRegistry) {
    reg.register("java/util/Properties", "parse", "([CI)[Ljava/lang/String;", |args, ctx| {
        let mut text = char_array_units(ctx, args, 0, "Properties.parse")?;
        text.truncate(arg_int(args, 1, "Properties.parse")? as usize);
        let pairs = parse_properties(&text)?;
        let machine = ctx.machine();
        let array_id = machine.class_id("[Ljava/lang/String;");
        let element_id = machine.class_id("java/lang/String");
        let out = objmodel::alloc_ref_array(
            machine.memory_mut(),
            array_id,
            element_id,
            pairs.len() as i32 * 2,
        )
        .map_err(bdj_vm::objects::heap_fault)?;
        for (i, units) in pairs.iter().flat_map(|(k, v)| [k, v]).enumerate() {
            if let Value::Ref(s) = crate::string::new_str(ctx, units)? {
                ctx.machine().set_ref_slot(out, i as u32, s)?;
            }
        }
        Ok(Some(Value::Ref(out)))
    });
}

const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;
const BACKSLASH: u16 = b'\\' as u16;

fn is_blank(c: u16) -> bool {
    matches!(c, 0x20 | 0x09 | 0x0c)
}

/// The text after a line terminator, if `text` starts with one.
fn after_terminator(text: &[u16]) -> Option<&[u16]> {
    match text {
        [CR, LF, rest @ ..] | [CR | LF, rest @ ..] => Some(rest),
        _ => None,
    }
}

fn skip_blanks(text: &[u16]) -> &[u16] {
    let blanks = text.iter().take_while(|c| is_blank(**c)).count();
    &text[blanks..]
}

/// Takes the next entry's line off `text`, joined with the lines that continue it and with its
/// escapes still in it. Comments and lines without content are passed over.
fn next_line(text: &mut &[u16]) -> Option<Vec<u16>> {
    loop {
        *text = skip_blanks(text);
        match text {
            [] => return None,
            [c, ..] if *c == u16::from(b'#') || *c == u16::from(b'!') => {
                let end = text.iter().position(|c| matches!(*c, CR | LF)).unwrap_or(text.len());
                *text = &text[end..];
            }
            [CR | LF, rest @ ..] => *text = rest,
            [BACKSLASH, rest @ ..] if after_terminator(rest).is_some() => *text = &rest[1..],
            _ => break,
        }
    }
    let mut line = Vec::new();
    loop {
        match *text {
            [] => return Some(line),
            [BACKSLASH, rest @ ..] => match after_terminator(rest) {
                Some(next) => *text = skip_blanks(next),
                None => {
                    // The pair stays together, so that an escaped backslash continues nothing.
                    let pair = 2.min(text.len());
                    if pair == 2 {
                        line.extend_from_slice(&text[..2]);
                    }
                    *text = &text[pair..];
                }
            },
            _ => {
                if let Some(rest) = after_terminator(text) {
                    *text = rest;
                    return Some(line);
                }
                line.push(text[0]);
                *text = &text[1..];
            }
        }
    }
}

/// A character of an entry, and whether an escape stood for it. Works on UTF-16 units, because
/// `\uD83D` may be an unpaired surrogate.
#[derive(Clone, Copy)]
struct Unit {
    c: u16,
    escaped: bool,
}

impl Unit {
    fn separates(self) -> bool {
        !self.escaped && (self.c == u16::from(b'=') || self.c == u16::from(b':'))
    }

    fn is_blank(self) -> bool {
        !self.escaped && is_blank(self.c)
    }
}

fn unescape(mut line: &[u16]) -> Result<Vec<Unit>, JavaFault> {
    let mut out = Vec::with_capacity(line.len());
    while let [c, rest @ ..] = line {
        line = rest;
        let [escaped, rest @ ..] = rest else {
            out.push(Unit { c: *c, escaped: false });
            break;
        };
        if *c != BACKSLASH {
            out.push(Unit { c: *c, escaped: false });
            continue;
        }
        line = rest;
        let c = match u8::try_from(*escaped) {
            Ok(b't') => 0x09,
            Ok(b'n') => LF,
            Ok(b'f') => 0x0c,
            Ok(b'r') => CR,
            Ok(b'u') => {
                let value = rest.get(..4).and_then(|digits| {
                    digits.iter().try_fold(0, |n, d| Some(n << 4 | char::from_u32(u32::from(*d))?.to_digit(16)?))
                });
                line = rest.get(4..).unwrap_or_default();
                value.ok_or_else(|| JavaFault::IllegalArgumentException {
                    what: "Malformed \\uxxxx encoding.".to_string(),
                })? as u16
            }
            _ => *escaped,
        };
        out.push(Unit { c, escaped: true });
    }
    Ok(out)
}

type Pair = (Vec<u16>, Vec<u16>);

fn parse_properties(mut text: &[u16]) -> Result<Vec<Pair>, JavaFault> {
    let mut out = Vec::new();
    while let Some(line) = next_line(&mut text) {
        let line = unescape(&line)?;
        let blanks = |units: &[Unit]| units.iter().take_while(|u| u.is_blank()).count();
        let key = line.iter().position(|u| u.separates() || u.is_blank()).unwrap_or(line.len());
        let mut value = &line[key..];
        value = &value[blanks(value)..];
        if value.first().is_some_and(|u| u.separates()) {
            value = &value[1..];
            value = &value[blanks(value)..];
        }
        let plain = |units: &[Unit]| units.iter().map(|u| u.c).collect();
        out.push((plain(&line[..key]), plain(value)));
    }
    Ok(out)
}

#[cfg(test)]
mod props_parse_tests {
    use super::parse_properties;

    fn parse_text(text: &str) -> Vec<(String, String)> {
        parse_properties(&text.encode_utf16().collect::<Vec<_>>())
            .expect("valid test properties")
            .into_iter()
            .map(|(key, value)| {
                (
                    String::from_utf16(&key).expect("valid test key"),
                    String::from_utf16(&value).expect("valid test value"),
                )
            })
            .collect()
    }

    #[test]
    fn the_discs_startup_properties_parse() {
        let text = "\
##################################################################################
# Start Up Screen Properties File
##################################################################################
# Playlist ID for Logo & SUS page background
##################################################################################
playlist.logo=11
playlist.sus=0
#
# Menu Language GPR.  Defaults as 1008
gpr.sus=499
##################################################################################
button.total=15

button.info.0=Cantonese,429,294,60
button.info.3=English,429,482,66
button.info.14=Turkish,984,671,98
";
        let got = parse_text(text);
        let m: std::collections::HashMap<&str, &str> =
            got.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        assert_eq!(m.get("playlist.logo"), Some(&"11"));
        assert_eq!(m.get("playlist.sus"), Some(&"0"));
        assert_eq!(m.get("gpr.sus"), Some(&"499"));
        assert_eq!(m.get("button.total"), Some(&"15"));
        assert_eq!(m.get("button.info.0"), Some(&"Cantonese,429,294,60"));
        assert_eq!(m.get("button.info.14"), Some(&"Turkish,984,671,98"));
        assert_eq!(got.len(), 7, "comments and blanks contribute nothing");
    }

    #[test]
    fn separators_comments_and_escapes_follow_the_jdk() {
        let text = "\
# comment
! bang comment
key1 = value with spaces   
key2:value
key3   spaced value
  indented.key=indented value
esc\\:akey=esc\\=aval
uni.key=\\u00e9x\\u00e0
cont.key=line one \\
line two
empty.key=
noeol.key=tail
";
        let got = parse_text(text);
        let m: std::collections::HashMap<&str, &str> =
            got.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        // The JDK keeps trailing whitespace in the value.
        assert_eq!(m.get("key1"), Some(&"value with spaces   "));
        assert_eq!(m.get("key2"), Some(&"value"));
        assert_eq!(m.get("key3"), Some(&"spaced value"));
        assert_eq!(m.get("indented.key"), Some(&"indented value"));
        assert_eq!(m.get("esc:akey"), Some(&"esc=aval"));
        assert_eq!(m.get("uni.key"), Some(&"\u{e9}x\u{e0}"));
        assert_eq!(m.get("cont.key"), Some(&"line one line two"));
        assert_eq!(m.get("empty.key"), Some(&""));
        assert_eq!(m.get("noeol.key"), Some(&"tail"));
        assert_eq!(got.len(), 9);
    }
}
