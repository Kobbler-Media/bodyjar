//! Plays every test disc by its script and judges the player by the manifest in `tools/test-discs`.

#[path = "../common/mod.rs"]
mod common;
mod judge;
mod manifest;
mod session;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{disc_image, Host};
use manifest::Entry;

/// Scripts mostly wait, so they share the cores well.
const AT_ONCE: usize = 8;

fn run(entries: &[Entry], video_delay: Duration) {
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                while let Some(entry) = entries.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let host = Host::open(&disc_image(&entry.id), video_delay);
                    let seen = session::perform(entry, host);
                    let problems = judge::problems(entry, &seen);
                    if problems.is_empty() {
                        println!("ok   {}", entry.id);
                    } else {
                        failed.fetch_add(1, Ordering::Relaxed);
                        println!("FAIL {}\n     {}", entry.id, problems.join("\n     "));
                        println!("     the disc said {:#?}", seen.printed);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner();
    assert_eq!(failed, 0, "{failed} of {} discs failed", entries.len());
}

fn discs(kind: &str) -> Vec<Entry> {
    let only = std::env::var("DISCS").ok();
    let wanted = |e: &Entry| only.as_ref().is_none_or(|ids| ids.split(',').any(|id| id == e.id));
    manifest::read().into_iter().filter(|e| e.kind == kind && wanted(e)).collect()
}

#[test]
#[ignore = "needs the built test discs"]
fn hdmv_discs_play_as_their_manifest_says() {
    run(&discs("hdmv"), Duration::from_millis(80));
}

#[test]
#[ignore = "needs the built test discs"]
fn bdj_discs_play_as_their_manifest_says() {
    run(&discs("bdj"), Duration::from_millis(80));
}
