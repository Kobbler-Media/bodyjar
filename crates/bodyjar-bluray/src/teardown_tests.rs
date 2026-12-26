//! Closing while a host reads on another thread.

use std::ffi::CString;
use std::path::Path;
use std::ptr::null;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::handle::Bluray;
use crate::lifecycle::{bd_close, bd_open};
use crate::menus::bd_play;
use crate::playback::bd_read_ext;
use crate::types::Event;

#[path = "../../bdj-disc/tests/common/range_server.rs"]
mod range_server;
use range_server::RangeServer;

const PROMPT: Duration = Duration::from_millis(500);
const SESSIONS: usize = 100;
/// What the allocator and lazily filled tables may add.
const SOME: usize = 256 << 10;

struct Shared(*mut Bluray);

// SAFETY: a handle may be used from several threads.
unsafe impl Send for Shared {}

#[cfg(target_env = "gnu")]
#[test]
#[ignore = "needs the built test discs"]
fn a_hundred_sessions_give_back_their_memory() {
    let discs = ["bdj-titles", "hdmv-popup", "bdj-threads", "bdj-media"]
        .map(|id| CString::new(disc_image(id)).unwrap());
    let session = |n: usize| {
        // SAFETY: the reader stops at the first error, which closing causes,
        // and `bd_close` waits for the call in progress.
        unsafe {
            let bd = bd_open(discs[n % discs.len()].as_ptr(), null());
            assert!(!bd.is_null(), "{:?}", discs[n % discs.len()]);
            assert_eq!(bd_play(bd), 1);
            let closing = Mutex::new(false);
            std::thread::scope(|threads| {
                let (shared, closing) = (Shared(bd), &closing);
                threads.spawn(move || {
                    let Shared(bd) = { shared };
                    let (mut buf, mut event) = ([0; 6144], Event { event: 0, param: 0 });
                    loop {
                        let closing = closing.lock().unwrap();
                        if *closing || bd_read_ext(bd, buf.as_mut_ptr(), 6144, &mut event) < 0 {
                            break;
                        }
                    }
                });
                std::thread::sleep(Duration::from_millis((n as u64 * 37) % 500));
                *closing.lock().unwrap() = true;
                bd_close(bd);
            });
        }
    };
    (0..20).for_each(session);
    let before = live_memory();
    (0..SESSIONS).for_each(session);
    let after = live_memory();
    println!("{before} bytes, then {after}");
    assert!(after < before + SOME, "{before} bytes became {after}");
}

#[cfg(target_env = "gnu")]
fn live_memory() -> usize {
    // Runtimes told to end may need a moment.
    std::thread::sleep(Duration::from_millis(500));
    // SAFETY: only reads the allocator's counters.
    let info = unsafe { libc::mallinfo2() };
    info.uordblks + info.hblkhd
}

#[test]
#[ignore = "needs the built test discs"]
fn closing_ends_a_read_the_server_does_not_answer() {
    let server = RangeServer::start(Path::new(&disc_image("hdmv-popup")));
    let url = CString::new(server.url()).unwrap();
    // SAFETY: the reader's only call that can overlap `bd_close` is in
    // progress when it starts.
    unsafe {
        let bd = bd_open(url.as_ptr(), null());
        assert!(!bd.is_null());
        assert_eq!(bd_play(bd), 1);
        server.stall();
        let shared = Shared(bd);
        let reader = std::thread::spawn(move || {
            let Shared(bd) = { shared };
            let (mut buf, mut event) = ([0; 6144], Event { event: 0, param: 0 });
            while bd_read_ext(bd, buf.as_mut_ptr(), 6144, &mut event) >= 0 {}
        });
        while !server.is_waited_for() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let start = Instant::now();
        bd_close(bd);
        assert!(start.elapsed() < PROMPT, "closing took {:?}", start.elapsed());
        reader.join().unwrap();
    }
}

pub fn disc_image(id: &str) -> String {
    let folder = std::env::var("BODYJAR_TEST_DISCS").unwrap_or_else(|_| {
        format!("{}/.cache/bodyjar-scratch/test-discs", std::env::var("HOME").unwrap())
    });
    format!("{folder}/discs/{id}.iso")
}
