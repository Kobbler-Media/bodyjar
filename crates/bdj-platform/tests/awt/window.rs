use std::sync::{Arc, Mutex};

use bdj_platform::{MockNavigator, NavCall};

use crate::driver::{self, call, expect, launch};
use crate::support::harness;

const XLET: &str = "awt/WindowXlet";

#[test]
fn a_scene_takes_the_focus_only_while_active() {
    let mut h = driver::start(harness(), XLET, "scene");
    for line in ["opaque false", "filled true", "shortcuts false true", "gained f"] {
        expect(&mut h, line);
    }
    call(&mut h, XLET, "refuse");
    for line in ["deactivated true", "owner null", "lost f"] {
        expect(&mut h, line);
    }
    assert!(!h.inject_key(39), "keys have nowhere to go");
    call(&mut h, XLET, "accept");
    expect(&mut h, "gained f");
}

#[test]
fn scene_templates_place_scenes() {
    let h = driver::start(harness(), XLET, "templates");
    let want = "best java.awt.Dimension[width=960,height=270]\nscreen 0.5\nconfig true\n\
        scene 100,50 960x270 true\nmoved 1440,972 480x108\nlargest 1440,972 480x108\n\
        disposed\nanother true\nready\n";
    assert_eq!(h.captured(), want);
}

#[test]
fn video_components_and_devices_know_where_the_film_is() {
    let mut h = harness();
    h.open(Arc::new(Mutex::new(MockNavigator::with_synthetic_app(0, 0, "none"))));
    launch(&mut h, XLET, "video", 2);
    let want = "film at 17 true\nfilm at 27 true\nfilm at 127 true\nidle null null\n\
        busy bd://PLAYLIST:00001 true\nclosed null\nready\n";
    assert_eq!(h.captured(), want);
}

#[test]
fn sounds_start_over_and_loop() {
    let mut h = harness();
    let mut mock = MockNavigator::with_synthetic_app(0, 0, "none");
    mock.sound_ok = true;
    let mock = Arc::new(Mutex::new(mock));
    h.open(mock.clone());
    launch(&mut h, XLET, "sound", 2);
    assert_eq!(h.captured(), "missing\nnot a sound\nready\n");
    let played = || {
        let calls = &mock.lock().expect("mock").calls;
        calls.iter().filter(|c| **c == NavCall::SoundEffect { id: 1 }).count()
    };
    assert_eq!(played(), 3);
    call(&mut h, XLET, "loop");
    assert!(h.wait_for(|_| played() >= 6, driver::WAIT), "{} plays", played());
    call(&mut h, XLET, "silence");
}
