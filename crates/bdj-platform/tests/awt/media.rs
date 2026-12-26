use std::sync::{Arc, Mutex};

use bdj_platform::navigator::BdjEvent;
use bdj_platform::MockNavigator;

use crate::driver::{call, expect, launch};
use crate::support::harness;

#[test]
fn media_values_and_players_behave_as_jmf_says() {
    let mut h = harness();
    h.open(Arc::new(Mutex::new(MockNavigator::with_synthetic_app(0, 0, "none"))));
    launch(&mut h, "awt/MediaXlet", "", 2);
    for line in [
        "time 1500000000 2.5",
        "constants truetrue1",
        "http|//a/b|http://a/b|a",
        "javax.media.DeallocateEvent[source=player,mediaTime=null] 3",
        "javax.media.ConnectionErrorEvent[source=player,reason=gone]",
        "gain true1.00.5true",
        "video.x_mpeg",
        "clock true",
        "player 100 true",
        "source bd true",
        "bd://JAR:00001 javax.media.NoPlayerException",
        "nothing://x javax.media.NoPlayerException",
        "before []",
        "after [fx.media.content.video.x_mpeg.Handler]",
        "sources [fx.media.protocol.http.DataSource]",
    ] {
        expect(&mut h, line);
    }
}

#[test]
fn playback_listeners_hear_marks_and_items_until_removed() {
    let mut h = harness();
    let nav = h.open(Arc::new(Mutex::new(MockNavigator::with_synthetic_app(0, 0, "none"))));
    launch(&mut h, "awt/MediaXlet", "marks", 2);
    h.process_event(nav, BdjEvent::Mark, 3, &[]).expect("mark");
    expect(&mut h, "kept mark 3");
    expect(&mut h, "gone mark 3");
    call(&mut h, "awt/MediaXlet", "forget");
    h.process_event(nav, BdjEvent::Playitem, 1, &[]).expect("item");
    expect(&mut h, "kept item 1");
    assert!(!h.captured().contains("gone item"), "{}", h.captured());
}
