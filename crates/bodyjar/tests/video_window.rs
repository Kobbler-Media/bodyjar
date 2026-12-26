//! BD-J titles that show the film in part of the screen.

mod common;

use std::time::Duration;

use bodyjar::{Area, Event, VideoWindow};
use common::{disc_image, Host};

#[test]
#[ignore = "needs the built test discs"]
fn a_shrunk_film_reaches_the_host_and_ends_with_its_title() {
    let mut host = Host::open(&disc_image("bdj-scaled"), Duration::ZERO);
    assert_eq!(host.player.video_window(), VideoWindow::default());
    host.player.play().unwrap();
    assert!(host.run_until(Duration::from_secs(20), |e| matches!(e, Event::VideoWindow(_))));
    let window = host.player.video_window();
    let Area { x, y, w, h } = window.destination;
    let pixels = [x * 1920.0, y * 1080.0, w * 1920.0, h * 1080.0].map(f32::round);
    assert_eq!((window.source, pixels), (Area::WHOLE, [1200.0, 120.0, 640.0, 360.0]));

    host.take_events();
    host.player.stop();
    assert_eq!(host.player.video_window(), VideoWindow::default());
    let told = std::iter::from_fn(|| host.player.next_event());
    assert_eq!(told.filter(|e| matches!(e, Event::VideoWindow(_))).last(), Some(Event::VideoWindow(VideoWindow::default())));
}
