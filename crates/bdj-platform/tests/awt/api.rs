use std::sync::Arc;

use bdj_classfile::{AttributeValue, Constant};
use bdj_platform::harness::Harness;
use bdj_vm::resolve::ClassEntry;

/// Every public and protected member of libbluray's `org.havi` tree.
const REFERENCE: &str = include_str!("havi-api.txt");
/// Internal members of libbluray that are public only for its own packages.
const INTERNAL: &[&str] = &[
    "org/havi/ui/HActionableHelper",
    "org/havi/ui/HNavigableHelper",
    "org/havi/ui/HScene getXletContext ()Lorg/videolan/BDJXletContext;",
    "org/havi/ui/HScene disposeImpl ()V",
    "org/havi/ui/HSceneFactory dispose ()V",
    "org/havi/ui/HScreenDevice isProfile5 ()Z",
    "org/havi/ui/HScreenDevice isProfile6 ()Z",
    "org/havi/ui/HScreenDevice testRight ()V",
];

/// The class, its superclasses and every interface they implement.
fn lineage(h: &mut Harness, name: &str) -> Result<Vec<Arc<ClassEntry>>, String> {
    let mut names = vec![name.to_string()];
    let mut out: Vec<Arc<ClassEntry>> = Vec::new();
    while let Some(n) = names.pop() {
        let e = h.machine.load_class(&n).map_err(|e| format!("{n}: {e}"))?;
        names.extend(e.interface_names.iter().cloned());
        names.extend(e.super_name.clone());
        out.push(e);
    }
    Ok(out)
}

fn has_method(classes: &[Arc<ClassEntry>], name: &str, desc: &str) -> bool {
    // Constructors are not inherited.
    let reach = if name == "<init>" { &classes[..1] } else { classes };
    reach.iter().any(|e| e.cf.method(name, desc).is_some())
}

fn has_field(classes: &[Arc<ClassEntry>], name: &str, desc: &str, value: Option<&str>) -> bool {
    let found = classes.iter().find_map(|e| Some((e, e.cf.field(name)?)));
    let Some((e, f)) = found else { return false };
    if e.cf.constant_pool().utf8(f.descriptor_index()) != Some(desc) {
        return false;
    }
    let Some(value) = value.filter(|_| desc == "I") else { return true };
    f.attributes().iter().any(|a| match a.value() {
        AttributeValue::ConstantValue { value_index } => {
            matches!(e.cf.constant_pool().slot(*value_index),
                Some(Constant::Integer(v)) if v.to_string() == value)
        }
        _ => false,
    })
}

#[test]
fn every_member_of_the_reference_api_is_present() {
    let mut h = Harness::new(Vec::new());
    let (mut class, mut classes, mut gaps) = ("", Vec::new(), Vec::new());
    for line in REFERENCE.lines() {
        let words: Vec<&str> = line.split(' ').filter(|w| !w.is_empty()).collect();
        if !line.starts_with(' ') {
            class = words[1];
            if INTERNAL.contains(&class) {
                classes.clear();
                continue;
            }
            classes = lineage(&mut h, class).unwrap_or_else(|e| {
                gaps.push(e);
                Vec::new()
            });
            for parent in words[2..].iter().filter(|p| !classes.is_empty() && !classes.iter().any(|e| e.name == **p)) {
                gaps.push(format!("{class} is not a {parent}"));
            }
            if let Some(e) = classes.first().filter(|e| e.is_interface != (words[0] == "interface")) {
                gaps.push(format!("{} is of the wrong kind", e.name));
            }
            continue;
        }
        if classes.is_empty() {
            continue;
        }
        let member = &words[if words[1] == "static" { 2 } else { 1 }..];
        let (name, desc) = (member[0], member[1]);
        let present = if desc.starts_with('(') {
            has_method(&classes, name, desc)
        } else {
            has_field(&classes, name, desc, member.get(3).copied())
        };
        let full = format!("{class} {}", member.join(" "));
        // Preference matching inside libbluray's device classes.
        let matching = words[0] == "protected" && class.ends_with("ConfigTemplate");
        if !present && !matching && !INTERNAL.contains(&full.as_str()) {
            gaps.push(full);
        }
    }
    assert!(gaps.is_empty(), "{} gaps:\n{}", gaps.len(), gaps.join("\n"));
}
