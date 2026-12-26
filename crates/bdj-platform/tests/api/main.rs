//! Compares the platform with the API discs are compiled for. `reference.txt` lists the visible
//! members of libbluray 1.5.2's Java tree, `java.txt` those of the `java` packages, and the
//! `missing` files what bodyjar leaves out on purpose. The `api_reference` example prints this
//! form.

#[allow(dead_code)]
mod surface;

use surface::Surface;

fn provided() -> Surface {
    let mut out = Surface::new();
    let all = [
        bdj_corelib::classes(),
        bdj_platform::lifecycle::platform_classes(),
    ];
    for (_, bytes) in all.iter().flatten() {
        surface::add(&mut out, bytes);
    }
    out
}

/// The class itself, then everything it inherits from.
fn lineage<'a>(all: &'a Surface, name: &'a str) -> Vec<&'a str> {
    let mut out = vec![name];
    let mut i = 0;
    while let Some(c) = out.get(i).and_then(|n| all.get(*n)) {
        out.extend(std::iter::once(c.superclass.as_str()).chain(c.interfaces.iter().map(String::as_str)));
        i += 1;
        while i < out.len() && !all.contains_key(out[i]) {
            i += 1;
        }
    }
    out
}

fn differences(reference: &Surface, ours: &Surface) -> Vec<String> {
    let mut out = Vec::new();
    for (name, want) in reference {
        let Some(have) = ours.get(name) else {
            out.push(name.clone());
            continue;
        };
        if have.interface != want.interface {
            out.push(format!("{name} kind"));
        }
        let line = lineage(ours, name);
        for up in want.interfaces.iter().chain([&want.superclass]) {
            if !line.contains(&up.as_str()) {
                out.push(format!("{name} is not a {up}"));
            }
        }
        for (key, member) in &want.members {
            // Constructors are not inherited.
            let scope = if key.starts_with("m <init>") { &line[..1] } else { &line[..] };
            let found = scope.iter().find_map(|c| ours.get(*c)?.members.get(key));
            match found {
                None => out.push(format!("{name} {key}")),
                Some(m) if m.static_ != member.static_ => out.push(format!("{name} {key} static")),
                Some(m) if m.constant.is_some() && m.constant != member.constant => {
                    out.push(format!("{name} {key} value"));
                }
                Some(_) => {}
            }
        }
    }
    out
}

/// Fails unless the differences from `reference` are exactly the ones `missing` lists.
fn check(reference: &str, missing: &[&str]) {
    let known: Vec<&str> = missing
        .iter()
        .flat_map(|list| list.lines())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let found = differences(&surface::from_text(reference), &provided());
    let unexpected: Vec<_> = found.iter().filter(|d| !known.contains(&d.as_str())).collect();
    let stale: Vec<_> = known.iter().filter(|k| !found.iter().any(|d| d == *k)).collect();
    assert!(
        unexpected.is_empty() && stale.is_empty(),
        "missing and not listed: {unexpected:#?}\nlisted but no longer missing: {stale:#?}"
    );
}

#[test]
fn the_platform_provides_what_the_reference_does() {
    check(include_str!("reference.txt"), &[include_str!("missing.txt")]);
}

#[test]
fn the_core_library_provides_the_personal_basis_profile() {
    check(
        include_str!("java.txt"),
        &[
            include_str!("java-missing-base.txt"),
            include_str!("java-missing-net.txt"),
            include_str!("java-missing-awt.txt"),
        ],
    );
}
