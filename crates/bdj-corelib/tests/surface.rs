//! What the core library declares: its own references resolve, its natives
//! are bound, and the members real discs link against are there.

use std::collections::{BTreeMap, BTreeSet};

use bdj_classfile::constant_pool::Constant;
use bdj_classfile::{AccessFlags, ClassFile};
use bdj_vm::MapClassLoader;

type Classes = BTreeMap<String, ClassFile>;

fn classes() -> Classes {
    bdj_corelib::classes()
        .into_iter()
        .map(|(name, bytes)| {
            let class = bdj_classfile::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name.to_string(), class)
        })
        .collect()
}

/// `class` and everything it inherits from. An interface does not get
/// Object's methods: the VM's interface method resolution stops short of them.
fn lineage<'a>(all: &'a Classes, class: &str) -> Vec<&'a ClassFile> {
    let mut found = Vec::new();
    let mut pending = vec![class.to_string()];
    while let Some(name) = pending.pop() {
        let Some(class) = all.get(&name) else { continue };
        found.push(class);
        if !class.access_flags().is_interface() {
            pending.extend(class.super_class_name().map(str::to_string));
        }
        pending.extend(class.interface_names().into_iter().flatten().map(str::to_string));
    }
    found
}

fn declares(all: &Classes, class: &str, name: &str, desc: &str) -> bool {
    let inherited = name != "<init>";
    let lineage = lineage(all, class);
    let searched = if inherited { &lineage[..] } else { &lineage[..lineage.len().min(1)] };
    searched.iter().any(|c| {
        if desc.starts_with('(') {
            c.method(name, desc).is_some()
        } else {
            let pool = c.constant_pool();
            c.fields().iter().any(|f| {
                pool.utf8(f.name_index()) == Some(name) && pool.utf8(f.descriptor_index()) == Some(desc)
            })
        }
    })
}

#[test]
fn every_reference_between_core_classes_resolves() {
    let all = classes();
    let mut missing = BTreeSet::new();
    for (name, class) in &all {
        let pool = class.constant_pool();
        for (_, constant) in pool.iter() {
            match constant {
                Constant::Class { name_index } => {
                    let target = pool.utf8(*name_index).unwrap_or("?");
                    if !target.starts_with('[') && !all.contains_key(target) {
                        missing.insert(format!("{name}: {target}"));
                    }
                }
                Constant::FieldRef { class_index, name_and_type_index }
                | Constant::MethodRef { class_index, name_and_type_index }
                | Constant::InterfaceMethodRef { class_index, name_and_type_index } => {
                    let owner = pool.class_name(*class_index).unwrap_or("?");
                    let member = pool.name_and_type_name(*name_and_type_index).unwrap_or("?");
                    let desc = pool.name_and_type_descriptor(*name_and_type_index).unwrap_or("?");
                    if !declares(&all, owner, member, desc) {
                        missing.insert(format!("{name}: {owner}.{member}{desc}"));
                    }
                }
                _ => {}
            }
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn every_native_is_bound() {
    let mut machine = bdj_corelib::new_machine(Box::new(MapClassLoader::new()));
    let mut unbound = Vec::new();
    for (name, class) in classes() {
        let pool = class.constant_pool();
        for method in class.methods() {
            if method.access_flags() & AccessFlags::NATIVE == 0 {
                continue;
            }
            let member = pool.utf8(method.name_index()).unwrap_or("?");
            let desc = pool.utf8(method.descriptor_index()).unwrap_or("?");
            let mut bound = false;
            machine.with_natives(|reg| bound = reg.get(&name, member, desc).is_some());
            if !bound {
                unbound.push(format!("{name}.{member}{desc}"));
            }
        }
    }
    assert!(unbound.is_empty(), "{unbound:#?}");
}

#[test]
fn members_real_discs_link_against_are_declared() {
    let all = classes();
    let missing: Vec<&str> = include_str!("fixtures/linked_members.txt")
        .lines()
        .filter(|line| {
            let mut parts = line.split(' ');
            let (Some(class), Some(name), Some(desc)) = (parts.next(), parts.next(), parts.next())
            else {
                panic!("bad row: {line}");
            };
            !declares(&all, class, name, desc)
        })
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}
