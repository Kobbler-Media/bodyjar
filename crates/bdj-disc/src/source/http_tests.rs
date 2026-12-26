use super::{with_retries, DiscSource, HttpRangeSource, HTTP_MAX_ATTEMPTS};
use crate::error::Error;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
enum Behavior {
    StallResponse,
    StallBody,
    FailFirstThenRespond,
    MatchingNonzeroRange,
    WrongContentRangeOffset,
    WrongContentRangeLength,
    MalformedContentRange,
}

struct TestServer {
    addr: SocketAddr,
    requests: Arc<AtomicUsize>,
    stopped: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl TestServer {
    fn start(behavior: Behavior) -> Self {
        // Blocking: on macOS a connection inherits its listener's non-blocking mode.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let stopped = Arc::new(AtomicBool::new(false));
        let accept_thread = thread::spawn({
            let (requests, stopped) = (Arc::clone(&requests), Arc::clone(&stopped));
            move || {
                for stream in listener.incoming().map_while(Result::ok) {
                    if stopped.load(Ordering::SeqCst) {
                        break;
                    }
                    let requests = Arc::clone(&requests);
                    thread::spawn(move || handle_connection(stream, &requests, behavior));
                }
            }
        });
        Self {
            addr,
            requests,
            stopped,
            accept_thread: Some(accept_thread),
        }
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        // Wakes the accept loop.
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(mut stream: TcpStream, requests: &AtomicUsize, behavior: Behavior) {
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                request.extend_from_slice(&chunk[..n]);
                if request.len() > 8192 {
                    return;
                }
            }
        }
    }

    let attempt = requests.fetch_add(1, Ordering::SeqCst) + 1;
    match behavior {
        Behavior::StallResponse => {
            // Wait for the client to give up.
            let _ = stream.read(&mut chunk);
        }
        Behavior::StallBody => {
            let headers = b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 0-3/4\r\nConnection: close\r\n\r\n";
            if stream.write_all(headers).is_err() {
                return;
            }
            let _ = stream.flush();
            // Wait for the client to give up.
            let _ = stream.read(&mut chunk);
        }
        Behavior::FailFirstThenRespond => {
            if attempt == 1 {
                let _ = stream.write_all(
                    b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                return;
            }
            write_range_response(&mut stream, &request);
        }
        Behavior::MatchingNonzeroRange => {
            write_fixed_range_response(&mut stream, "bytes 2-5/10", b"2345");
        }
        Behavior::WrongContentRangeOffset => {
            write_fixed_range_response(&mut stream, "bytes 1-4/5", b"bcde");
        }
        Behavior::WrongContentRangeLength => {
            write_fixed_range_response(&mut stream, "bytes 0-2/4", b"tes");
        }
        Behavior::MalformedContentRange => {
            write_fixed_range_response(&mut stream, "not-a-content-range", b"test");
        }
    }
}

fn write_range_response(stream: &mut TcpStream, request: &[u8]) {
    let is_probe = String::from_utf8_lossy(request).contains("bytes=0-0");
    let (body, content_range): (&[u8], &str) = if is_probe {
        (b"t", "bytes 0-0/4")
    } else {
        (b"test", "bytes 0-3/4")
    };
    let headers = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: {content_range}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream
        .write_all(headers.as_bytes())
        .and_then(|()| stream.write_all(body));
}

fn write_fixed_range_response(stream: &mut TcpStream, content_range: &str, body: &[u8]) {
    let headers = format!(
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: {content_range}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream
        .write_all(headers.as_bytes())
        .and_then(|()| stream.write_all(body));
}

fn source_with_timeout(server: &TestServer, timeout: Duration) -> HttpRangeSource {
    HttpRangeSource::with_timeouts(&format!("http://{}/disc.iso", server.addr), timeout, timeout).unwrap()
}

/// A slow machine must not turn an answer into a timeout, which would be retried.
fn test_source(server: &TestServer) -> HttpRangeSource {
    source_with_timeout(server, WATCHDOG)
}

fn outlast_stall<T: Send + 'static>(
    behavior: Behavior,
    request: impl FnOnce(HttpRangeSource) -> T + Send + 'static,
) -> T {
    let server = TestServer::start(behavior);
    let source = source_with_timeout(&server, Duration::from_millis(100));
    let (result_tx, result_rx) = mpsc::channel();
    thread::spawn(move || result_tx.send(request(source)));
    let result = result_rx.recv_timeout(WATCHDOG).expect("the request never timed out");
    // A starved client can time out before it has sent anything, so there may be fewer.
    assert!(server.requests.load(Ordering::SeqCst) <= HTTP_MAX_ATTEMPTS);
    result
}

#[test]
fn an_operation_is_attempted_until_it_succeeds_or_the_limit_is_reached() {
    for (succeeds_at, attempts) in [
        (Some(1), 1),
        (Some(2), 2),
        (Some(HTTP_MAX_ATTEMPTS), HTTP_MAX_ATTEMPTS),
        (None, HTTP_MAX_ATTEMPTS),
    ] {
        let mut made = 0;
        let result = with_retries(|| {
            made += 1;
            if Some(made) == succeeds_at { Ok(()) } else { Err(Error::Http("refused".into())) }
        });
        assert_eq!((result.is_ok(), made), (succeeds_at.is_some(), attempts), "{succeeds_at:?}");
    }
}

#[test]
fn a_stalled_range_body_times_out() {
    let result = outlast_stall(Behavior::StallBody, |source| source.read_at(0, &mut [0; 4]));
    assert!(result.is_err());
}

#[test]
fn a_stalled_length_probe_times_out() {
    assert_eq!(outlast_stall(Behavior::StallResponse, |source| source.len()), 0);
}

#[test]
fn range_read_retries_a_failed_attempt() {
    let server = TestServer::start(Behavior::FailFirstThenRespond);
    let source = test_source(&server);
    let mut buf = [0u8; 4];

    source.read_at(0, &mut buf).unwrap();

    assert_eq!(&buf, b"test");
    assert_eq!(server.requests.load(Ordering::SeqCst), 2);
}

#[test]
fn length_probe_retries_a_failed_attempt() {
    let server = TestServer::start(Behavior::FailFirstThenRespond);
    let source = test_source(&server);

    assert_eq!(source.len(), 4);
    assert_eq!(server.requests.load(Ordering::SeqCst), 2);
}

#[test]
fn range_read_accepts_a_matching_nonzero_range() {
    let server = TestServer::start(Behavior::MatchingNonzeroRange);
    let source = test_source(&server);
    let mut buf = [0u8; 4];

    source.read_at(2, &mut buf).unwrap();

    assert_eq!(&buf, b"2345");
}

#[test]
fn length_probe_rejects_content_range_for_another_range() {
    let server = TestServer::start(Behavior::WrongContentRangeOffset);
    let source = test_source(&server);

    assert_eq!(source.len(), 0);
    assert_eq!(server.requests.load(Ordering::SeqCst), HTTP_MAX_ATTEMPTS);
}

#[test]
fn range_read_rejects_content_range_for_a_different_offset() {
    let server = TestServer::start(Behavior::WrongContentRangeOffset);
    let source = test_source(&server);
    let mut buf = [0u8; 4];

    let error = source.read_at(0, &mut buf).unwrap_err();

    assert!(
        error.to_string().contains("does not match requested range"),
        "unexpected error: {error}"
    );
    assert_eq!(&buf, &[0u8; 4], "a mismatched response reached the caller");
}

#[test]
fn range_read_rejects_content_range_with_a_different_length() {
    let server = TestServer::start(Behavior::WrongContentRangeLength);
    let source = test_source(&server);
    let mut buf = [0u8; 4];

    let error = source.read_at(0, &mut buf).unwrap_err();

    assert!(
        error.to_string().contains("does not match requested range"),
        "unexpected error: {error}"
    );
    assert_eq!(&buf, &[0u8; 4], "a mismatched response reached the caller");
}

#[test]
fn range_read_rejects_a_malformed_content_range() {
    let server = TestServer::start(Behavior::MalformedContentRange);
    let source = test_source(&server);
    let mut buf = [0u8; 4];

    let error = source.read_at(0, &mut buf).unwrap_err();

    assert!(
        error.to_string().contains("malformed Content-Range"),
        "unexpected error: {error}"
    );
    assert_eq!(&buf, &[0u8; 4], "a malformed response reached the caller");
}
