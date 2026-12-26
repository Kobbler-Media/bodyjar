//! Serves a file by byte ranges over HTTP, and can stop answering.

#![allow(dead_code)]

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct RangeServer {
    address: SocketAddr,
    state: Arc<State>,
}

struct State {
    path: PathBuf,
    stalled: AtomicBool,
    /// Requests that get no answer.
    waiting: AtomicUsize,
}

impl RangeServer {
    pub fn start(path: &Path) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (stalled, waiting) = Default::default();
        let state = Arc::new(State { path: path.into(), stalled, waiting });
        let shared = state.clone();
        std::thread::spawn(move || {
            for connection in listener.incoming() {
                let state = shared.clone();
                std::thread::spawn(move || state.serve(connection.unwrap()));
            }
        });
        Self { address, state }
    }

    pub fn url(&self) -> String {
        format!("http://{}/disc.iso", self.address)
    }

    /// Answers no more requests.
    pub fn stall(&self) {
        self.state.stalled.store(true, Ordering::SeqCst);
    }

    pub fn is_waited_for(&self) -> bool {
        self.state.waiting.load(Ordering::SeqCst) > 0
    }
}

impl State {
    /// Ends when the client hangs up.
    fn serve(&self, mut to: TcpStream) -> Option<()> {
        let mut file = File::open(&self.path).ok()?;
        let len = file.metadata().ok()?.len();
        let mut lines = BufReader::new(to.try_clone().ok()?).lines();
        loop {
            let request = lines.next()?.ok()?;
            let headers = lines.by_ref().map_while(|l| l.ok().filter(|l| !l.is_empty()));
            let range = headers.filter_map(|l| range(&l, len)).last();
            if self.stalled.load(Ordering::SeqCst) {
                self.waiting.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_secs(30));
                return None;
            }
            let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
            let (first, last) = range.unwrap_or((0, len - 1));
            let count = last + 1 - first;
            write!(
                to,
                "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\nContent-Length: {count}\r\n\
                 Content-Range: bytes {first}-{last}/{len}\r\n\r\n"
            )
            .ok()?;
            if !request.starts_with("HEAD") {
                file.seek(SeekFrom::Start(first)).ok()?;
                std::io::copy(&mut (&file).take(count), &mut to).ok()?;
            }
        }
    }
}

/// The first and last byte a `Range` header asks for.
fn range(header: &str, len: u64) -> Option<(u64, u64)> {
    let header = header.to_ascii_lowercase();
    let (first, last) = header.strip_prefix("range: bytes=")?.split_once('-')?;
    Some((first.parse().ok()?, last.parse().unwrap_or(len - 1).min(len - 1)))
}
