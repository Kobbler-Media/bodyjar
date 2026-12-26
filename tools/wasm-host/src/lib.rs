//! Plays a disc on one thread, with a clock and a disc that the host provides.

mod fetch;
mod session;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fetch::FetchDiscSource;
use session::Session;

const TICK: Duration = Duration::from_millis(50);
const WATCHDOG: Duration = Duration::from_secs(20);

/// Plays playlist 800 of the disc `make-disc` writes to its end, on the timer
/// of the caller. The last line starts with `PASS` or `FAIL`.
pub fn play_to_the_end(disc_url: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut session = Session::new();
    let loaded = FetchDiscSource::new(disc_url).and_then(|disc| session.load(Arc::new(disc))).is_ok();
    out.push(format!("disc loaded: {loaded} ({disc_url})"));
    let playing = loaded && session.play(800);
    out.push(format!("playlist 800 started: {playing}"));

    let (begun, mut last, mut ticks) = (Instant::now(), Instant::now(), 0);
    let mut ends: Vec<String> = Vec::new();
    while playing && ends.is_empty() && begun.elapsed() < WATCHDOG {
        std::thread::sleep(TICK);
        let elapsed = last.elapsed();
        last += elapsed;
        session.advance(elapsed.as_millis() as i64);
        ticks += 1;
        ends.extend(session.drain().into_iter().filter(|e| e.starts_with("EndOfPlaylist")));
    }
    session.close();
    out.push(format!("{ticks} ticks, then {ends:?}"));
    let passed = ends == ["EndOfPlaylist(800)"];
    out.push(if passed { "PASS" } else { "FAIL: the playlist did not end once" }.into());
    out
}
