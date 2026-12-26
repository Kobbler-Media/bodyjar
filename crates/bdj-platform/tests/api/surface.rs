//! The visible API of a classfile, and its one-line-per-member text form.

use std::collections::BTreeMap;
use std::fmt::Write;

use bdj_classfile::{AttributeValue, ClassFile, Constant};

const PUBLIC: u16 = 0x0001;
const PROTECTED: u16 = 0x0004;
const STATIC: u16 = 0x0008;
const INTERFACE: u16 = 0x0200;
const ABSTRACT: u16 = 0x0400;
const SYNTHETIC: u16 = 0x1000;

/// One class: its header words and its members keyed by kind, name and descriptor.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Class {
    pub interface: bool,
    pub abstract_: bool,
    pub superclass: String,
    pub interfaces: Vec<String>,
    pub members: BTreeMap<String, Member>,
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Member {
    pub static_: bool,
    pub constant: Option<String>,
}

/// Classes by internal name.
pub type Surface = BTreeMap<String, Class>;

/// Adds a class if applications can see it.
pub fn add(surface: &mut Surface, bytes: &[u8]) {
    let cf = bdj_classfile::parse(bytes).expect("classfile");
    let name = cf.this_class_name().expect("class name").to_string();
    let flags = cf.access_flags().bits();
    if flags & PUBLIC == 0 || name.contains('$') {
        return;
    }
    let mut class = Class {
        interface: flags & INTERFACE != 0,
        abstract_: flags & ABSTRACT != 0,
        superclass: cf.super_class_name().unwrap_or_default().to_string(),
        interfaces: cf.interface_names().into_iter().flatten().map(String::from).collect(),
        members: BTreeMap::new(),
    };
    class.interfaces.sort();
    let pool = cf.constant_pool();
    let key = |kind: char, n: u16, d: u16| {
        format!("{kind} {} {}", pool.utf8(n).expect("name"), pool.utf8(d).expect("descriptor"))
    };
    let visible = |f: u16| f & (PUBLIC | PROTECTED) != 0 && f & SYNTHETIC == 0;
    for m in cf.methods().iter().filter(|m| visible(m.access_flags())) {
        let member = Member { static_: m.access_flags() & STATIC != 0, constant: None };
        class.members.insert(key('m', m.name_index(), m.descriptor_index()), member);
    }
    for f in cf.fields().iter().filter(|f| visible(f.access_flags())) {
        let constant = f.attributes().iter().find_map(|a| match a.value() {
            AttributeValue::ConstantValue { value_index } => {
                constant(&cf, *value_index)
            }
            _ => None,
        });
        let member = Member { static_: f.access_flags() & STATIC != 0, constant };
        class.members.insert(key('f', f.name_index(), f.descriptor_index()), member);
    }
    surface.insert(name, class);
}

fn constant(cf: &ClassFile, index: u16) -> Option<String> {
    let pool = cf.constant_pool();
    Some(match pool.slot(index)? {
        Constant::Integer(v) => v.to_string(),
        Constant::Long(v) => v.to_string(),
        Constant::Float(v) => format!("{v:?}"),
        Constant::Double(v) => format!("{v:?}"),
        Constant::String { string_index } => format!("{:?}", pool.utf8(*string_index)?),
        _ => return None,
    })
}

/// The text form: a header line per class, then one indented line per member.
pub fn to_text(surface: &Surface) -> String {
    let mut out = String::new();
    for (name, c) in surface {
        let kind = match (c.interface, c.abstract_) {
            (true, _) => "interface",
            (_, true) => "abstract",
            _ => "class",
        };
        let _ = writeln!(out, "{kind} {name} {} {}", c.superclass, c.interfaces.join(","));
        for (key, m) in &c.members {
            let _ = write!(out, " {}{key}", if m.static_ { "static " } else { "" });
            if let Some(v) = &m.constant {
                let _ = write!(out, " = {v}");
            }
            out.push('\n');
        }
    }
    out
}

pub fn from_text(text: &str) -> Surface {
    let mut out = Surface::new();
    let mut current = String::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if let Some(member) = line.strip_prefix(' ') {
            let (static_, member) = match member.strip_prefix("static ") {
                Some(rest) => (true, rest),
                None => (false, member),
            };
            let (key, constant) = match member.split_once(" = ") {
                Some((k, v)) => (k, Some(v.to_string())),
                None => (member, None),
            };
            let class = out.get_mut(&current).expect("a member follows its class");
            class.members.insert(key.to_string(), Member { static_, constant });
            continue;
        }
        let words: Vec<&str> = line.split(' ').collect();
        current = words[1].to_string();
        let class = Class {
            interface: words[0] == "interface",
            abstract_: words[0] != "class",
            superclass: words[2].to_string(),
            interfaces: words[3].split(',').filter(|i| !i.is_empty()).map(String::from).collect(),
            members: BTreeMap::new(),
        };
        out.insert(current.clone(), class);
    }
    out
}
