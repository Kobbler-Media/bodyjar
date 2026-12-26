//! Where each host event goes: title start, media events, state changes, keys, and exclusive key
//! reservations between apps.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::BdjEvent;
use bdj_platform::session::MediaRecord;
use bdj_platform::{dispatch, MockNavigator};
use bdj_vm::mem::JRef;
use bdj_vm::Value;

/// `org.dvb.application.AppProxy` states.
const STARTED: i32 = 0;
const PAUSED: i32 = 3;

const XLET: &str = "basics/EventXlet";

const WATCHDOG: Duration = Duration::from_secs(60);

/// Flag bits of the `VkKey` event's parameter, as in `Libbluray.java`.
const VK_PRESSED: i32 = 1 << 31;
const VK_TYPED: i32 = 1 << 30;
const VK_RELEASED: i32 = 1 << 29;
/// `BD_VK` key codes, not AWT ones.
const VK_RIGHT_KEY: i32 = 15;
const VK_LEFT_KEY: i32 = 14;

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "basics/EventXlet",
            include_bytes!("classes/basics/EventXlet.class").to_vec(),
        ),
        (
            "basics/EventXlet$1",
            include_bytes!("classes/basics/EventXlet$1.class").to_vec(),
        ),
    ]
}

fn spec(oid: u32, aid: u32, mode: &str) -> AppSpec {
    AppSpec {
        oid,
        aid,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![mode.to_string()],
        scope: None,
    }
}

/// Starts an EventXlet. Its state listener is added before init, so that it hears every change.
fn start_event_xlet(h: &mut Harness, s: &AppSpec) -> JRef {
    let mode = s.args[0].clone();
    let ctx = h.load_app(s);
    let proxy = h
        .session
        .context(ctx)
        .and_then(|r| r.proxy)
        .expect("loaded context has a proxy");
    let tag = format!("{}", s.aid); // the fixture prints the aid in decimal
    let tag_obj = h
        .machine
        .new_string_obj(&tag)
        .expect("string object");
    let r = h
        .machine
        .invoke_static(
            XLET,
            "makeStateListener",
            "(Ljava/lang/String;)Lorg/dvb/application/AppStateChangeEventListener;",
            &[Value::Ref(tag_obj)],
        )
        .expect("makeStateListener");
    let listener = match r {
        Some(Value::Ref(r)) => r,
        other => panic!("makeStateListener returned {other:?}"),
    };
    h.machine
        .call_method(
            proxy,
            "addAppStateChangeEventListener",
            "(Lorg/dvb/application/AppStateChangeEventListener;)V",
            &[Value::Ref(listener)],
        )
        .expect("addAppStateChangeEventListener");
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &[mode.as_str()]);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    ctx
}

fn count_lines(h: &Harness, prefix: &str) -> usize {
    h.captured()
        .lines()
        .filter(|l| l.starts_with(prefix))
        .count()
}

fn wait_line(h: &mut Harness, line: &str) -> bool {
    h.wait_for(
        |h| h.captured().lines().any(|l| l == line),
        WATCHDOG,
    )
}

#[test]
fn dispatch_table_routes_all_18_codes() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);

    // Without a title context, stopping does nothing and still succeeds.
    assert!(
        h.process_event(handle, BdjEvent::Stop, 0, &[]).unwrap(),
        "STOP with no title context routes the reference no-op true"
    );
    assert!(
        h.process_event(handle, BdjEvent::Psr102, 102, &[]).unwrap(),
        "PSR102 with no listeners routes Status.receive true"
    );
    assert!(
        h.session.drain_media_events().is_empty(),
        "STOP/PSR102 must not ride the media ring"
    );

    // No player is registered, so these are recorded but nobody takes them.
    let media: &[(BdjEvent, i32)] = &[
        (BdjEvent::Playlist, 7),
        (BdjEvent::Playitem, 3),
        (BdjEvent::Chapter, 2),
        (BdjEvent::Mark, 4242),
        (BdjEvent::Pts, 98765),
        (BdjEvent::EndOfPlaylist, 0),
        (BdjEvent::Seek, 500),
        (BdjEvent::Rate, 1),
        (BdjEvent::Angle, 1),
        (BdjEvent::AudioStream, 2),
        (BdjEvent::Subtitle, 3),
        (BdjEvent::SecondaryStream, 0),
        (BdjEvent::UoMasked, 31337),
    ];
    for (code, param) in media {
        let ok = h
            .process_event(handle, *code, *param, &[])
            .unwrap_or_else(|e| panic!("process_event({code:?}): {e}"));
        assert!(
            !ok,
            "{code:?} must route the playerless onEvent false"
        );
    }
    let ring = h.session.drain_media_events();
    let want: Vec<MediaRecord> = media
        .iter()
        .map(|(c, p)| MediaRecord {
            event: *c,
            param: *p,
        })
        .collect();
    assert_eq!(
        ring, want,
        "the media ring's routing is wrong (order or param)"
    );

    assert!(!h.process_event(handle, BdjEvent::None, 0, &[]).unwrap());
    assert!(!h.process_event(handle, BdjEvent::Mouse, 0x100, &[]).unwrap());
    assert!(
        h.session.drain_media_events().is_empty(),
        "NONE/MOUSE must not route into the media ring"
    );
    assert!(
        !h.process_event(handle, BdjEvent::VkKey, VK_PRESSED | 99, &[])
            .unwrap(),
        "an unknown VK_KEY param must not deliver"
    );
    let logged = h
        .drain_log()
        .iter()
        .any(|l| l.msg.contains("unknown key param"));
    assert!(logged, "the unknown-key drop must be logged");
    // The harness only takes valid events, so this calls the lifecycle directly.
    assert!(bdj_platform::lifecycle::process_event(
        &mut h.machine, &h.session, handle, 999, 0, &[]
    )
    .is_err());
    assert!(h.process_event(0xdead, BdjEvent::Start, 0, &[]).is_err());
}

#[test]
fn start_title_loads_pending_apps() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let pending = [spec(0x1234, 0x5678, "none")];
    assert!(!h.process_event(handle, BdjEvent::Start, 1, &[]).unwrap());
    assert!(h.process_event(handle, BdjEvent::Start, 1, &pending).unwrap());
    assert_eq!(h.session.load_order().len(), 1);
    assert!(!h
        .process_event(handle, BdjEvent::Start, -1, &[])
        .unwrap());
    h.shutdown().expect("shutdown");
}

#[test]
fn state_change_fanout_and_appid() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let s = spec(0x1234, 0x5678, "none");
    let ctx = start_event_xlet(&mut h, &s);

    assert!(
        wait_line(&mut h, "init:22136:4660"),
        "the AppID property never round-tripped; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "state:22136:2->3:f=false"),
        "init's fan-out never fired; captured:\n{}\nlog:\n{}",
        h.captured(),
        h.drain_log().iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n")
    );
    assert!(
        wait_line(&mut h, "state:22136:3->0:f=false"),
        "start's fan-out never fired; captured:\n{}",
        h.captured()
    );
    h.pause_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "pause did not reach PAUSED"
    );
    assert!(
        wait_line(&mut h, "state:22136:0->3:f=false"),
        "pause's fan-out never fired; captured:\n{}",
        h.captured()
    );
    h.release_app(ctx);
    assert!(
        wait_line(&mut h, "state:22136:3->1:f=false"),
        "the stop's fan-out never fired; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "destroy:22136:true"),
        "destroyXlet never ran; captured:\n{}",
        h.captured()
    );
}

#[test]
fn vk_key_routes_to_user_event_queue() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let s = spec(0x1234, 0x5678, "shared");
    let _ctx = start_event_xlet(&mut h, &s);
    assert!(
        wait_line(&mut h, "registered:shared:22136"),
        "the registration never completed; captured:\n{}",
        h.captured()
    );
    h.clear_captured();

    assert!(h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_RIGHT_KEY, &[])
        .unwrap());
    assert!(
        wait_line(&mut h, "ue:22136:401:39"),
        "the pressed event never arrived; captured:\n{}",
        h.captured()
    );
    // libbluray registers a key for pressed and released only, so a typed event has no listener.
    assert!(
        !h.process_event(handle, BdjEvent::VkKey, VK_TYPED | VK_RIGHT_KEY, &[])
            .unwrap(),
        "a typed event must not match a repository's pressed/released keys"
    );
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        count_lines(&h, "ue:22136:400"),
        0,
        "the typed event must not deliver; captured:\n{}",
        h.captured()
    );
    assert!(h
        .process_event(handle, BdjEvent::VkKey, VK_RELEASED | VK_RIGHT_KEY, &[])
        .unwrap());
    assert!(
        wait_line(&mut h, "ue:22136:402:39"),
        "the released event never arrived; captured:\n{}",
        h.captured()
    );

    // With several flags set, pressed is delivered before released.
    h.clear_captured();
    assert!(h
        .process_event(
            handle,
            BdjEvent::VkKey,
            VK_PRESSED | VK_TYPED | VK_RELEASED | VK_RIGHT_KEY,
            &[]
        )
        .unwrap());
    assert!(h.wait_for(
        |h| count_lines(h, "ue:") >= 2,
        WATCHDOG
    ));
    let captured = h.captured();
    let order: Vec<&str> = captured
        .lines()
        .filter(|l| l.starts_with("ue:"))
        .map(|l| l.split(':').nth(2).unwrap())
        .collect();
    assert_eq!(
        order,
        vec!["401", "402"],
        "the flag-bit order is wrong: {order:?}"
    );

    assert!(!h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED, &[])
        .unwrap());
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        count_lines(&h, "ue:"),
        2,
        "an unheld key must not deliver; captured:\n{}",
        h.captured()
    );
}

#[test]
fn interlock_accept_releases_the_first_holder() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let a1 = spec(0x1111, 0xaaaa, "exclusive");
    let _c1 = start_event_xlet(&mut h, &a1);
    assert!(
        wait_line(&mut h, "registered:exclusive:43690:true"),
        "app1's exclusive registration never completed; captured:\n{}",
        h.captured()
    );
    h.clear_captured();

    let a2 = spec(0x2222, 0xbbbb, "exclusive");
    let _c2 = start_event_xlet(&mut h, &a2);
    assert!(
        wait_line(&mut h, "registered:exclusive:48059:true"),
        "app2's exclusive registration never completed; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "request-release:43690"),
        "the interlock never asked app1's client; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "status:48059:available"),
        "the available fan-out never fired; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "status:48059:unavailable"),
        "the unavailable fan-out never fired; captured:\n{}",
        h.captured()
    );

    h.clear_captured();
    assert!(h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_RIGHT_KEY, &[])
        .unwrap());
    assert!(
        wait_line(&mut h, "ue:48059:401:39"),
        "the key never reached the new holder; captured:\n{}",
        h.captured()
    );
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(
        count_lines(&h, "ue:43690"),
        0,
        "the released holder must not receive; captured:\n{}",
        h.captured()
    );
}

#[test]
fn interlock_refuse_keeps_the_first_holder() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let a1 = spec(0x1111, 0xaaaa, "exclusive");
    let _c1 = start_event_xlet(&mut h, &a1);
    assert!(
        wait_line(&mut h, "registered:exclusive:43690:true"),
        "app1's exclusive registration never completed; captured:\n{}",
        h.captured()
    );

    h.machine
        .invoke_static(
            XLET,
            "setReleaseAccept",
            "(Z)V",
            &[Value::Int(0)],
        )
        .expect("setReleaseAccept");
    h.clear_captured();
    let a2 = spec(0x2222, 0xbbbb, "exclusive");
    let _c2 = start_event_xlet(&mut h, &a2);
    assert!(
        wait_line(&mut h, "registered:exclusive:48059:false"),
        "app2's refused registration never reported; captured:\n{}",
        h.captured()
    );
    assert!(
        wait_line(&mut h, "request-release:43690"),
        "the interlock never asked app1's client; captured:\n{}",
        h.captured()
    );
    // Time for a line that must not come.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        count_lines(&h, "status:48059:unavailable"),
        0,
        "a refused registration must not fan out unavailable; captured:\n{}",
        h.captured()
    );

    h.clear_captured();
    assert!(h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_RIGHT_KEY, &[])
        .unwrap());
    assert!(
        wait_line(&mut h, "ue:43690:401:39"),
        "the surviving holder never received; captured:\n{}",
        h.captured()
    );
}

// One app gives up its key, then another refuses, so the registration fails. The first app was told
// that its key is gone, so it must not get it back.

#[test]
fn interlock_multi_holder_refuse_keeps_earlier_releases() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let a1 = spec(0x1111, 0xaaaa, "exclusive");
    let _c1 = start_event_xlet(&mut h, &a1);
    assert!(
        wait_line(&mut h, "registered:exclusive:43690:true"),
        "app1's exclusive registration never completed; captured:\n{}",
        h.captured()
    );
    // A different key, so the two apps do not conflict.
    let a2 = spec(0x2222, 0xbbbb, "exclusiveLeft");
    let _c2 = start_event_xlet(&mut h, &a2);
    assert!(
        wait_line(&mut h, "registered:exclusiveLeft:48059:true"),
        "app2's exclusive registration never completed; captured:\n{}",
        h.captured()
    );

    // The holder of VK_LEFT refuses; everyone else accepts.
    h.machine
        .invoke_static(
            XLET,
            "setMixedRefuse",
            "(Z)V",
            &[Value::Int(1)],
        )
        .expect("setMixedRefuse");
    h.clear_captured();

    let a3 = spec(0x3333, 0xcccc, "exclusiveBoth");
    let _c3 = start_event_xlet(&mut h, &a3);
    assert!(
        wait_line(&mut h, "registered:exclusiveBoth:52428:false"),
        "app3's registration must fail after the refusal; captured:\n{}",
        h.captured()
    );
    let captured = h.captured();
    let ask1 = captured
        .lines()
        .position(|l| l == "request-release:43690");
    let ask2 = captured
        .lines()
        .position(|l| l == "request-release:48059");
    assert!(
        ask1.is_some() && ask2.is_some() && ask1 < ask2,
        "the cleanup must ask app1 then app2; captured:\n{}",
        captured
    );
    assert!(
        wait_line(&mut h, "status:52428:available"),
        "the released holder's available fan-out never fired; captured:\n{}",
        h.captured()
    );

    assert!(
        !h
            .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_RIGHT_KEY, &[])
            .unwrap(),
        "the released holder must not receive after the failed registration"
    );
    assert!(h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_LEFT_KEY, &[])
        .unwrap());
    assert!(
        wait_line(&mut h, "ue:48059:401:37"),
        "the VK_LEFT holder never received; captured:\n{}",
        h.captured()
    );
    // Time for a line that must not come.
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        count_lines(&h, "ue:43690"),
        0,
        "the released holder must not receive; captured:\n{}",
        h.captured()
    );
}

#[test]
fn remove_listener_stops_delivery() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    let s = spec(0x1234, 0x5678, "remove");
    let _ctx = start_event_xlet(&mut h, &s);
    assert!(
        wait_line(&mut h, "registered:removed:22136"),
        "the add+remove never completed; captured:\n{}",
        h.captured()
    );
    h.clear_captured();

    assert!(!h
        .process_event(handle, BdjEvent::VkKey, VK_PRESSED | VK_RIGHT_KEY, &[])
        .unwrap());
    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(
        count_lines(&h, "ue:"),
        0,
        "a removed listener must not receive; captured:\n{}",
        h.captured()
    );
}

#[test]
fn uo_mask_and_key_interest_seams() {
    let h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let wide: Arc<Mutex<dyn bdj_platform::navigator::Navigator + Send>> = nav.clone();
    let handle = h.open(wide);

    dispatch::set_uo_mask(&h.session, handle, true, false).expect("set_uo_mask");
    dispatch::set_key_interest(&h.session, handle, 0xff).expect("set_key_interest");
    let names = nav.lock().unwrap().call_names();
    assert_eq!(
        names,
        vec!["SetUoMask", "SetKeyInterest"],
        "the seam never reached the navigator: {names:?}"
    );
    assert!(dispatch::set_uo_mask(&h.session, 0xbeef, false, false).is_err());
    assert!(dispatch::set_key_interest(&h.session, 0xbeef, 0).is_err());
}