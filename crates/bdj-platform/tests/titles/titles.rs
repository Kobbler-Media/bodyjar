//! The title manager over compiled fixture xlets: what runs after a
//! title change, what was stopped, and what is left behind.

#[allow(dead_code)]
mod disc;
mod world;

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use bdj_platform::navigator::{NavCall, Reg};
use bdj_disc::bdmv::BdjoApp;
use bdj_platform::titles::{ClassFiles, TITLE_FIRST_PLAY, TITLE_TOP_MENU};
use bdj_platform::{BdjEvent, Navigator};
use bdj_vm::resolve::ClassEntry;
use bdj_vm::Value;
use disc::{app, Entry, FakeDisc, DISC_BOUND, TITLE_BOUND};
use world::{two_titles, World, INVALID, STARTED, WATCHDOG};

#[test]
fn start_runs_the_title_its_object_leads_to() {
    let direct = || two_titles(&[], &[]).with_direct_first_play(1);
    for (case, disc, param, title, aid) in [
        ("first play through a movie object", two_titles(&[], &[]), TITLE_FIRST_PLAY, 1, 1),
        ("first play as a BD-J object", direct(), TITLE_FIRST_PLAY, TITLE_FIRST_PLAY, 1),
        ("top menu", two_titles(&[], &[]), TITLE_TOP_MENU, 2, 2),
        ("a numbered title", two_titles(&[], &[]), 2, 2, 2),
    ] {
        println!("{case}");
        let mut w = World::started(disc, param);
        w.run_until_settled(title, &[(aid, STARTED)]);
        assert_eq!(w.nav.lock().unwrap().read_reg(Reg::Psr, 4), title);
        w.close();
    }
}

#[test]
fn a_title_configures_the_player() {
    let mut w = World::started(two_titles(&[], &[]), TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    let mut nav = w.nav.lock().unwrap();
    assert_eq!(nav.read_reg(Reg::Gpr, 3), 7, "the first play object's register");
    assert!(nav.calls.contains(&NavCall::SetUoMask { menu_call: false, title_search: true }));
    assert!(nav.calls.contains(&NavCall::SetKeyInterest { mask: 2 }));
    drop(nav);
    w.close();
}

#[test]
fn an_app_switches_titles_from_its_own_threads() {
    for how in ["start=2", "select=2", "start-here=2"] {
        let mut w = World::started(two_titles(&[how], &[]), TITLE_FIRST_PLAY);
        w.run_until_settled(2, &[(2, STARTED)]);
        assert!(w.position("a:start") < w.position("a:destroy"), "{how}");
        assert!(w.position("a:destroy") < w.position("b:init"), "{how}");
        assert_eq!(w.harness.live_threads_in("7fff0001.00000001"), 0, "{how}");
        if how != "start-here=2" {
            assert!(w.position("a:returned") < w.position("b:init"), "{how}");
        }
        assert_eq!(w.nav.lock().unwrap().read_reg(Reg::Psr, 4), 2, "{how}");
        w.close();
    }
}

#[test]
fn an_app_in_both_tables_survives_when_it_is_not_title_bound() {
    for (binding, inits, destroys) in [(DISC_BOUND, 1, 0), (TITLE_BOUND, 2, 1)] {
        let disc = FakeDisc::new(
            1,
            1,
            vec![
                Entry::Apps(vec![app("s", 5, binding, &["listen"]), app("a", 1, TITLE_BOUND, &["start=2"])]),
                Entry::Apps(vec![app("s", 5, binding, &["listen"]), app("b", 2, TITLE_BOUND, &[])]),
            ],
        );
        let mut w = World::started(disc, TITLE_FIRST_PLAY);
        w.run_until_settled(2, &[(5, STARTED), (2, STARTED)]);
        assert_eq!(w.count("s:init"), inits, "binding {binding}");
        assert_eq!(w.count("s:destroy"), destroys, "binding {binding}");
        assert_eq!(w.count("a:destroy"), 1);
        if binding == DISC_BOUND {
            w.run_until("its listener hears of the new title", |w| w.count("s:normal true") >= 1);
        }
        w.close();
    }
}

#[test]
fn a_reused_id_with_another_class_is_another_app() {
    let mut second = app("b", 1, DISC_BOUND, &[]);
    second.initial_class = "fx.Missing".to_string();
    let disc = FakeDisc::new(
        1,
        1,
        vec![
            Entry::Apps(vec![app("a", 1, DISC_BOUND, &["start=2"])]),
            Entry::Apps(vec![second]),
        ],
    );
    let mut w = World::started(disc, TITLE_FIRST_PLAY);
    w.run_until_settled(2, &[(1, INVALID)]);
    assert_eq!(w.count("a:destroy"), 1);
    w.close();
}

#[test]
fn quick_jumps_end_at_the_last_one() {
    let disc = FakeDisc::new(
        1,
        1,
        vec![
            Entry::Apps(vec![app("a", 1, TITLE_BOUND, &["start-twice=23"])]),
            Entry::Apps(vec![app("b", 2, TITLE_BOUND, &["start=1"])]),
            Entry::Apps(vec![app("c", 3, TITLE_BOUND, &[])]),
        ],
    );
    let mut w = World::started(disc, TITLE_FIRST_PLAY);
    w.run_until_settled(3, &[(3, STARTED)]);
    assert_eq!(w.count("a:init"), 1);
    assert_eq!(w.count("b:start"), 0);
    w.close();
}

#[test]
fn a_jump_during_a_teardown_replaces_the_one_that_caused_it() {
    let mut w = World::started(two_titles(&["never-destroyed"], &[]), TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    w.harness.session.request_title(2, true);
    w.run_until_printed("a:destroy");
    w.harness.session.request_title(1, true);
    w.run_until_settled(1, &[(1, STARTED)]);
    assert_eq!(w.count("b:init"), 0);
    w.close();
}

#[test]
fn a_misbehaving_app_does_not_hold_up_the_next_title() {
    for (behaviour, state, abandoned) in [
        ("throw-in-init", INVALID, 0),
        ("throw-in-destroy", STARTED, 0),
        ("never-destroyed", STARTED, 1),
    ] {
        let mut w = World::started(two_titles(&[behaviour], &[]), TITLE_FIRST_PLAY);
        w.run_until_settled(1, &[(1, state)]);
        w.harness.session.request_title(2, true);
        if behaviour == "never-destroyed" {
            w.run_until_printed("a:destroy");
            let status = w.manager.status(&mut w.harness.machine, &w.harness.session);
            assert!(status.switching && status.abandoned == 0, "a poll waited for the app");
        }
        w.run_until_settled(2, &[(2, STARTED)]);
        let status = w.manager.status(&mut w.harness.machine, &w.harness.session);
        assert_eq!(status.abandoned, abandoned, "{behaviour}");
        w.close();
    }
}

#[test]
fn closing_the_disc_does_not_wait_long_for_an_app_that_refuses() {
    let mut w = World::started(two_titles(&["never-destroyed"], &[]), TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    let start = Instant::now();
    w.close();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(4), "took {took:?}");
}

#[test]
fn twenty_jumps_leave_nothing_behind() {
    let mut w = World::started(two_titles(&["hold-everything", "listen"], &["hold-everything"]), 1);
    let mut baseline = None;
    let mut ended: Vec<Weak<ClassEntry>> = Vec::new();
    for jump in 0..=20 {
        let title = 1 + jump % 2;
        w.run_until_settled(title, &[(title as u32, STARTED)]);
        let interrupted = if title == 1 { "a:interrupted" } else { "b:interrupted" };
        let before = w.count(interrupted);
        let context = w.harness.session.load_order()[0];
        let scope = w.harness.session.context(context).expect("the app's context").scope;
        let xlet = Arc::downgrade(&w.harness.machine.load_class_in(scope, "fx/TitleXlet").unwrap());
        w.run_until("the classes of ended titles are gone", |w| {
            let args = [Value::Int(1000)];
            w.harness.machine.invoke_static_in(scope, "fx/TitleXlet", "spin", "(I)I", &args).unwrap();
            ended.iter().all(|c| c.strong_count() == 0)
        });

        w.harness.session.request_title_stop(false);
        w.run_until("everything stopped", |w| {
            let status = w.manager.status(&mut w.harness.machine, &w.harness.session);
            !status.switching && status.apps.is_empty()
        });
        assert_eq!(w.count(interrupted), before + 1, "the app's own thread was interrupted");
        assert!(w.harness.session.ue_items(&w.harness.machine).is_empty());
        assert!(w.harness.session.players().is_empty());
        assert!(w.harness.session.load_order().is_empty());
        ended.push(xlet);

        w.run_until("timer threads gone", |w| w.threads(Some("system")) == 0);
        let (threads, roots, globals) = *baseline.get_or_insert_with(|| w.footprint());
        w.run_until("back to the first round's footprint", |w| {
            let now = w.footprint();
            now.0 <= threads && now.1 <= roots && now.2 <= globals
        });
        w.harness.session.request_title(1 + (jump + 1) % 2, true);
    }
    w.close();
}

#[test]
fn a_title_the_host_plays_gets_no_apps() {
    let disc = FakeDisc::new(
        1,
        1,
        vec![
            Entry::Apps(vec![app("a", 1, DISC_BOUND, &["start=2"])]),
            Entry::MovieObject(0),
        ],
    );
    let mut w = World::started(disc, TITLE_FIRST_PLAY);
    w.run_until("the hand-over", |w| w.manager.take_host_title() == Some(2));
    assert_eq!(w.count("a:destroy"), 1);
    assert!(w.harness.session.load_order().is_empty());
    assert!(w.nav.lock().unwrap().calls.contains(&NavCall::SelectTitle { title: 2 }));
    w.close();
}

#[test]
fn an_unreadable_title_stops_the_apps_and_can_be_left() {
    let disc = two_titles(&[], &[]).without_bdjo(2);
    let mut w = World::started(disc, TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    w.harness.session.request_title(2, true);
    w.run_until_printed("a:destroy");
    w.harness.session.request_title(1, true);
    w.run_until("the first title is back", |w| w.count("a:start") == 2);
    w.close();
}

#[test]
fn the_autostart_playlist_plays_until_the_title_ends() {
    let disc = two_titles(&[], &[]).with_autostart_playlist(1, "00001");
    let mut w = World::started(disc, TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    assert_eq!(w.harness.session.players().len(), 1);
    w.harness.session.request_title(2, true);
    w.run_until_settled(2, &[(2, STARTED)]);
    assert!(w.harness.session.players().is_empty());
    let selected: Vec<i32> = w
        .nav
        .lock()
        .unwrap()
        .calls
        .iter()
        .filter_map(|call| match call {
            NavCall::SelectPlaylist { playlist, .. } => Some(*playlist),
            _ => None,
        })
        .collect();
    assert_eq!(selected, [1, -1]);
    w.close();
}

#[test]
fn the_host_calls_the_top_menu_and_stops_the_title() {
    let mut w = World::started(two_titles(&["listen"], &["listen"]), TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    let np = w.np;
    let root_menu = bdj_platform::dispatch::BD_VK_ROOT_MENU as i32;
    assert_eq!(w.harness.process_event(np, BdjEvent::VkKey, root_menu, &[]), Ok(true));
    w.run_until_settled(2, &[(2, STARTED)]);

    assert_eq!(w.harness.process_event(np, BdjEvent::Stop, 0, &[]), Ok(true));
    w.run_until_printed("b:destroy");
    w.run_until("nothing is running", |w| w.harness.session.load_order().is_empty());
    w.close();
}

#[test]
fn a_masked_menu_call_is_refused() {
    let mut w = World::started(two_titles(&[], &[]), TITLE_FIRST_PLAY);
    w.run_until_settled(1, &[(1, STARTED)]);
    w.nav.lock().unwrap().uo_mask = 1;
    let np = w.np;
    let root_menu = bdj_platform::dispatch::BD_VK_ROOT_MENU as i32;
    assert_eq!(w.harness.process_event(np, BdjEvent::VkKey, root_menu, &[]), Ok(false));
    w.run_until_settled(1, &[(1, STARTED)]);
    w.close();
}

#[test]
fn an_unknown_title_is_refused() {
    let mut w = World::new(two_titles(&[], &[]));
    let np = w.np;
    assert_eq!(w.harness.process_event(np, BdjEvent::Start, 9, &[]), Ok(false));
    w.close();
}

#[test]
fn close_returns_after_a_command_could_not_be_queued() {
    let mut w = World::new(two_titles(&[], &[]));
    let list = "java/util/AbstractSequentialList";
    let abstract_class = 0x0421;
    let without_state = bdj_corelib::emitter::ClassBuilder::new()
        .build(list, Some("java/util/AbstractCollection"), abstract_class);
    w.harness.machine.add_host_classes([(list, without_state)]);
    w.harness.session.request_title(1, true);
    w.run_until("the launch failed", |w| {
        w.harness.drain_log().iter().any(|l| l.msg.starts_with("autostart failed"))
    });

    let (closed, on_closed) = std::sync::mpsc::channel();
    w.harness.machine.detach_current_thread();
    std::thread::spawn(move || {
        w.harness.machine.attach_current_thread("closer");
        w.manager.shutdown(&mut w.harness.machine, &w.harness.session);
        closed.send(()).unwrap();
    });
    on_closed.recv_timeout(WATCHDOG).expect("the close waits for a lock nobody releases");
}

#[test]
fn opening_a_disc_leaves_the_general_registers_clear() {
    let disc = two_titles(&[], &[]);
    let index = bdj_platform::titles::TitleSource::index(&disc);
    let player = bdj_platform::ClockPlayer::open(Default::default(), index);
    let set: Vec<u32> = (0..4096).filter(|n| player.registers.gpr_read(*n) != 0).collect();
    assert_eq!(set, []);
}

/// Three archives define classes `hj` and `ai`, each answering its own numbers.
fn colliding_apps() -> FakeDisc {
    let classes = |name: &str, xlet: &str| -> ClassFiles {
        ["hj", "ai", xlet]
            .into_iter()
            .map(|class| {
                let path = format!(
                    "{}/tests/titles/scoped/{name}-{class}.class",
                    env!("CARGO_MANIFEST_DIR")
                );
                (class.to_string(), std::fs::read(path).expect("a committed fixture"))
            })
            .collect()
    };
    let apps = [("alpha", "AlphaXlet"), ("beta", "BetaXlet"), ("gamma", "GammaXlet")];
    let table = apps
        .iter()
        .zip(1..)
        .map(|((name, xlet), id)| BdjoApp {
            base_dir: name.to_string(),
            initial_class: xlet.to_string(),
            priority: id as u8,
            ..app(name, id, TITLE_BOUND, &[])
        })
        .collect();
    apps.iter().fold(FakeDisc::new(1, 1, vec![Entry::Apps(table)]), |disc, (name, xlet)| {
        disc.with_jar(name, classes(name, xlet))
    })
}

#[test]
fn each_app_sees_only_its_own_archives_classes() {
    let mut w = World::started(colliding_apps(), 1);
    w.run_until_settled(1, &[(1, STARTED), (2, STARTED), (3, STARTED)]);
    w.close();
    for (name, hj, ai) in [("alpha", 0xa1, 0xe0), ("beta", 0xb2, 0xe1), ("gamma", 0xc3, 0xe2)] {
        let own: Vec<String> =
            w.lines().into_iter().filter(|l| l.starts_with(name)).collect();
        let want = [
            format!("{name}-hj={hj}"),
            format!("{name}-ai={ai}"),
            format!("{name}-start={hj}"),
            format!("{name}-start-ai={ai}"),
            format!("{name}-destroy={hj}"),
            format!("{name}-destroy-ai={ai}"),
        ];
        assert_eq!(own, want);
    }
}
