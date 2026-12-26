//! One playlist has the disc at a time; the players share it by taking it from each other.

use std::sync::{Arc, Mutex};

use bdj_platform::harness::Harness;
use bdj_platform::jmf::{PREFETCHED, STARTED};
use bdj_platform::navigator::{BdjEvent, NavCall, PlaylistInfoData};
use bdj_platform::{natutil, MockNavigator};
use bdj_vm::mem::JRef;
use bdj_vm::Value;

const REALIZED: i32 = 300;

struct World {
    h: Harness,
    nav: Arc<Mutex<MockNavigator>>,
    handle: i64,
}

impl World {
    fn new(playlists: &[i32]) -> World {
        let mut mock = MockNavigator { select_ok: true, ..MockNavigator::new() };
        for &playlist in playlists {
            mock.playlists.insert(playlist, PlaylistInfoData { playlist, clip_count: 1, mark_count: 0 });
        }
        let nav = Arc::new(Mutex::new(mock));
        let h = Harness::new(vec![]);
        let handle = h.open(nav.clone());
        World { h, nav, handle }
    }

    fn locator(&mut self, class: &str, url: &str) -> JRef {
        let locator = natutil::alloc(&mut self.h.machine, class).unwrap();
        let text = self.h.machine.new_string_obj(url).unwrap();
        self.call(locator, "<init>", "(Ljava/lang/String;)V", &[Value::Ref(text)]);
        locator
    }

    /// The host seam reports a clean return of a void method as an error.
    fn call(&mut self, on: JRef, name: &str, desc: &str, args: &[Value]) -> Option<Value> {
        match self.h.machine.call_method(on, name, desc, args) {
            Ok(value) => Some(value),
            Err(e) if e.to_string().ends_with("returned void") => None,
            Err(e) => panic!("{name}: {e}"),
        }
    }

    fn player(&mut self, url: &str) -> JRef {
        let locator = self.locator("javax/media/MediaLocator", url);
        let made = self.h.machine.invoke_static(
            "javax/media/Manager",
            "createPlayer",
            "(Ljavax/media/MediaLocator;)Ljavax/media/Player;",
            &[Value::Ref(locator)],
        );
        match made {
            Ok(Some(Value::Ref(player))) => player,
            other => panic!("createPlayer: {other:?}"),
        }
    }

    fn control(&mut self, player: JRef, name: &str) -> JRef {
        let text = self.h.machine.new_string_obj(name).unwrap();
        match self.call(player, "getControl", "(Ljava/lang/String;)Ljavax/media/Control;", &[Value::Ref(text)]) {
            Some(Value::Ref(control)) if !control.is_null() => control,
            other => panic!("{name}: {other:?}"),
        }
    }

    fn change(&mut self, player: JRef, url: &str) {
        let control = self.control(player, "org.bluray.media.PlayListChangeControl");
        let to = self.locator("org/bluray/net/BDLocator", url);
        self.call(control, "selectPlayList", "(Lorg/bluray/net/BDLocator;)V", &[Value::Ref(to)]);
    }

    fn state(&mut self, player: JRef) -> i32 {
        match self.call(player, "getState", "()I", &[]) {
            Some(Value::Int(state)) => state,
            other => panic!("getState: {other:?}"),
        }
    }

    fn selected(&self) -> Vec<i32> {
        let calls = &self.nav.lock().unwrap().calls;
        let selects = calls.iter().filter_map(|call| match call {
            NavCall::SelectPlaylist { playlist, .. } => Some(*playlist),
            _ => None,
        });
        selects.collect()
    }
}

#[test]
fn changing_the_playlist_of_an_unstarted_player_selects_nothing_yet() {
    let mut w = World::new(&[0, 11]);
    let player = w.player("bd://PLAYLIST:00011.MARK:00000");
    w.change(player, "bd://PLAYLIST:00011.MARK:00000");
    assert!(w.selected().is_empty());
    w.call(player, "start", "()V", &[]);
    w.call(player, "stop", "()V", &[]);
    w.change(player, "bd://PLAYLIST:00000.MARK:00000");
    w.call(player, "start", "()V", &[]);
    // Stopping closes the playlist (-1) and the change cues its successor: start() must not cue again.
    assert_eq!(w.selected(), [11, -1, 0]);
}

#[test]
fn starting_a_player_takes_the_disc_from_the_one_before() {
    let mut w = World::new(&[4, 9]);
    let (first, second) = (w.player("bd://PLAYLIST:00004"), w.player("bd://PLAYLIST:00009"));
    w.call(first, "start", "()V", &[]);
    assert_eq!(w.state(first), STARTED);
    w.call(second, "start", "()V", &[]);
    assert_eq!((w.state(first), w.state(second)), (REALIZED, STARTED));
    assert_eq!(w.h.session.players().len(), 2);

    for (ended, state) in [(4, STARTED), (9, PREFETCHED)] {
        w.h.process_event(w.handle, BdjEvent::EndOfPlaylist, ended, &[]).unwrap();
        assert_eq!(w.state(second), state, "after the end of {ended}");
    }
    assert_eq!(w.state(first), REALIZED);
    for player in [first, second] {
        w.call(player, "close", "()V", &[]);
    }
    assert!(w.h.session.players().is_empty());
}

#[test]
fn every_control_an_application_may_ask_for_is_there() {
    let mut w = World::new(&[4]);
    let player = w.player("bd://PLAYLIST:00004");
    for name in [
        "javax.media.GainControl",
        "javax.tv.media.AWTVideoSizeControl",
        "javax.tv.media.MediaSelectControl",
        "org.bluray.media.AngleControl",
        "org.bluray.media.AsynchronousPiPControl",
        "org.bluray.media.AudioMetadataControl",
        "org.bluray.media.OverallGainControl",
        "org.bluray.media.PanningControl",
        "org.bluray.media.PiPControl",
        "org.bluray.media.PlaybackControl",
        "org.bluray.media.PlayListChangeControl",
        "org.bluray.media.PrimaryAudioControl",
        "org.bluray.media.PrimaryGainControl",
        "org.bluray.media.SecondaryAudioControl",
        "org.bluray.media.SecondaryGainControl",
        "org.bluray.media.SubtitlingControl",
        "org.bluray.media.UOMaskTableControl",
        "org.davic.media.AudioLanguageControl",
        "org.davic.media.MediaTimePositionControl",
        "org.davic.media.SubtitlingLanguageControl",
        "org.dvb.media.BackgroundVideoPresentationControl",
        "org.dvb.media.SubtitlingEventControl",
        "org.dvb.media.VideoFormatControl",
        "org.dvb.media.VideoPresentationControl",
    ] {
        w.control(player, name);
    }
}
