//! Things shipped discs do that must not stop the menu, the next title or the player.

#[allow(dead_code)]
mod disc;
mod world;
#[path = "../common/test_surface.rs"]
mod test_surface;

use std::sync::{Arc, Mutex};

use bdj_platform::bluray::vfs::PlatformVfs;
use disc::{habit, Entry, FakeDisc, DISC_BOUND, TITLE_BOUND};
use test_surface::TestSurface;
use world::{World, INVALID, STARTED};

const MONO: &[u8] = include_bytes!("../../../bdj-graphics/fonts/LiberationMono-Regular.ttf");
const NOT_LOADED: i32 = 2;
const GREEN: i32 = 0xFF00_FF00_u32 as i32;

/// Title 1 has the habit; title 2 is an ordinary one.
fn disc(name: &str) -> FakeDisc {
    let apps = |app| Entry::Apps(vec![app]);
    FakeDisc::new(
        1,
        2,
        vec![apps(habit("a", 1, TITLE_BOUND, name)), apps(habit("b", 2, TITLE_BOUND, ""))],
    )
}

#[test]
fn the_next_title_starts_after_any_habit() {
    let cases: &[(&str, i32, &[&str])] = &[
        ("exits", NOT_LOADED, &["a:start", "a:exit refused", "a:runtime exit refused", "a:ready"]),
        ("throws", INVALID, &["a:start"]),
        (
            "goes-online",
            STARTED,
            &[
                "a:start",
                "a:stream java.net.UnknownHostException",
                "a:name java.net.UnknownHostException",
                "a:socket java.net.ConnectException",
                "a:ready",
            ],
        ),
    ];
    for (name, state, lines) in cases {
        println!("{name}");
        let mut w = World::started(disc(name), 1);
        w.run_until_printed(lines.last().unwrap());
        w.run_until_settled(1, &[(1, *state)]);
        assert_eq!(w.lines(), *lines, "{name}");
        w.harness.session.request_title(2, true);
        w.run_until_settled(2, &[(2, STARTED)]);
        w.close();
    }
}

#[test]
fn an_app_that_never_returns_from_start_can_be_left() {
    let mut w = World::started(disc("never-returns"), 1);
    w.run_until_printed("a:start");
    w.harness.session.request_title(2, true);
    w.run_until_settled(2, &[(2, STARTED)]);
    w.close();
}

#[test]
fn a_scene_goes_on_drawing_after_a_component_throws_in_paint() {
    let surface = Arc::new(Mutex::new(TestSurface::default()));
    let mut w = World::new(disc("throws-in-paint"));
    w.harness.session.set_surface(surface.clone());
    w.harness.session.request_title(1, true);
    w.run_until_printed("a:ready");
    w.run_until("the other component is drawn where it moved to", |_| {
        let pixels = surface.lock().unwrap().pixels().unwrap_or_default();
        pixels.get(205 + 5 * 1920) == Some(&GREEN) && pixels.get(105 + 5 * 1920) != Some(&GREEN)
    });
    w.close();
}

#[test]
fn a_title_starts_with_its_own_resolution_and_font() {
    let app = |name, id| Entry::Apps(vec![habit(name, id, TITLE_BOUND, "looks-at-screen")]);
    let titles = vec![app("a", 1), app("b", 2), app("c", 3), app("d", 4)];
    let disc = FakeDisc::new(1, 1, titles)
        .with_screen(1, "00001", 2)
        .with_screen(2, "*****", 1)
        .with_screen(3, "00009", 4)
        .with_screen(4, "00001", 0);
    let files = bdj_vm::MemoryVfs::new();
    let index = "<fontdirectory><font><name>Menu</name><filename>00001.otf</filename></font></fontdirectory>";
    files.insert("/bd/BDMV/AUXDATA/dvb.fontindex", index.into());
    files.insert("/bd/BDMV/AUXDATA/00001.otf", MONO.to_vec());
    let mut w = World::new(disc);
    w.harness.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(files))));
    w.harness.machine.set_property("bluray.vfs.root".to_string(), "/bd".to_string());
    for (title, line) in [
        (1, "a:1280x720 1280x720 Menu"),
        (2, "b:1920x1080 1920x1080 Dialog"),
        (3, "c:720x576 720x576 Dialog"),
        (4, "d:1920x1080 1920x1080 Menu"),
    ] {
        w.harness.session.request_title(title, true);
        w.run_until_settled(title, &[(title as u32, STARTED)]);
        w.run_until_printed(line);
    }
    w.close();
}

/// Each application has its own class loader, so an interface both know is two classes.
#[test]
fn applications_trade_remote_objects_and_copies() {
    let server = || habit("s", 9, DISC_BOUND, "binds");
    let titles = vec![Entry::Apps(vec![server()]), Entry::Apps(vec![server(), habit("b", 2, TITLE_BOUND, "trades")])];
    let mut w = World::started(FakeDisc::new(1, 1, titles), 1);
    w.run_until_settled(1, &[(9, STARTED)]);
    w.harness.session.request_title(2, true);
    w.run_until_printed("b:ready");
    let printed = w.lines();
    let of_b: Vec<&str> = printed.iter().filter_map(|l| l.strip_prefix("b:")).collect();
    let expected = ["start", "returned 1 true", "added 15 5", "asked 42 43", "refused not today", "ready"];
    assert_eq!(of_b, expected);
    w.close();
}

#[test]
fn a_held_remote_object_fails_once_its_app_has_ended() {
    for (habit_of_b, next_title) in [("outlives", Some(2)), ("sees-off", None)] {
        let holder = || habit("b", 2, DISC_BOUND, habit_of_b);
        let titles =
            vec![Entry::Apps(vec![habit("s", 9, TITLE_BOUND, "binds"), holder()]), Entry::Apps(vec![holder()])];
        let mut w = World::started(FakeDisc::new(1, 1, titles), 1);
        w.run_until_printed("b:holds 1 2");
        if let Some(title) = next_title {
            w.harness.session.request_title(title, true);
        }
        w.run_until("both calls ended", |w| {
            w.lines().iter().filter(|l| l.starts_with("b:call") || l.starts_with("b:answered")).count() == 2
        });
        let printed = w.lines();
        let of_b: Vec<&str> = printed.iter().skip_while(|l| *l != "b:holds 1 2").map(String::as_str).collect();
        let of_b: Vec<&str> = of_b.into_iter().filter(|l| l.starts_with("b:")).skip(1).collect();
        let refused = "b:call threw java.rmi.RemoteException";
        assert_eq!(of_b, ["b:not bound", refused, refused], "{habit_of_b}");
        w.close();
    }
}

#[test]
fn shared_objects_live_as_long_as_the_app_that_bound_them() {
    for (binding, line) in [
        (DISC_BOUND, "b:counted 1 2"),
        (TITLE_BOUND, "b:lookup threw java.rmi.NotBoundException"),
    ] {
        let server = || habit("s", 9, binding, "binds");
        let mut second = vec![habit("b", 2, TITLE_BOUND, "looks-up")];
        if binding == DISC_BOUND {
            second.insert(0, server());
        }
        let disc = FakeDisc::new(1, 1, vec![Entry::Apps(vec![server()]), Entry::Apps(second)]);
        let mut w = World::started(disc, 1);
        w.run_until_settled(1, &[(9, STARTED)]);
        w.harness.session.request_title(2, true);
        w.run_until_printed(line);
        w.close();
    }
}
