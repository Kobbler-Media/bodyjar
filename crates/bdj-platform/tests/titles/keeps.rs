//! What only the platform refers to stays alive across collections: listeners, timers,
//! user-event registrations and exported objects.

#[allow(dead_code)]
mod disc;
mod world;

use disc::{keeps, Entry, FakeDisc};
use world::World;

const VK_COLORED_KEY_0: i32 = 0x193;
const VK_COLORED_KEY_1: i32 = 0x194;

#[test]
fn registered_objects_survive_collections() {
    let mut w = World::started(FakeDisc::new(1, 2, vec![Entry::Apps(vec![keeps()]), Entry::Apps(vec![])]), 1);
    w.run_until_printed("ready");
    w.harness.inject_key(VK_COLORED_KEY_0);
    w.harness.inject_key(VK_COLORED_KEY_1);
    for line in [
        "remote",
        "idle spec",
        "repeating spec",
        "repeating task",
        "shared key",
        "exclusive key",
        "component key",
        "resource status",
    ] {
        w.run_until_printed(line);
    }
    w.close();
}
