//! Disc reads that can be abandoned, so that closing never waits for a stalled
//! network or drive.

use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use bdj_disc::{DiscSource, Error, Result};

/// Runs the reads of another source on threads of their own.
pub(crate) struct Interruptible {
    shared: Arc<Shared>,
}

struct Shared {
    source: Arc<dyn DiscSource>,
    state: Mutex<State>,
    work: Condvar,
    done: Condvar,
}

#[derive(Default)]
struct State {
    closed: bool,
    next_id: u64,
    jobs: VecDeque<Job>,
    results: HashMap<u64, Result<Vec<u8>>>,
    idle: usize,
}

struct Job {
    id: u64,
    offset: u64,
    len: usize,
}

/// Ends the reads of one [`Interruptible`].
#[derive(Clone)]
pub(crate) struct Interrupter(Arc<Shared>);

impl Interruptible {
    pub fn new(source: Arc<dyn DiscSource>) -> Self {
        Self {
            shared: Arc::new(Shared {
                source,
                state: Mutex::default(),
                work: Condvar::new(),
                done: Condvar::new(),
            }),
        }
    }

    pub fn interrupter(&self) -> Interrupter {
        Interrupter(self.shared.clone())
    }
}

impl Interrupter {
    /// Fails reads in progress and all later ones. A read the system is stuck
    /// in keeps its thread until it returns, but nobody waits for it.
    pub fn interrupt(&self) {
        let mut state = self.0.state();
        state.closed = true;
        state.jobs.clear();
        state.results.clear();
        self.0.work.notify_all();
        self.0.done.notify_all();
    }
}

impl Drop for Interruptible {
    fn drop(&mut self) {
        self.interrupter().interrupt();
    }
}

impl DiscSource for Interruptible {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
        let mut state = self.shared.state();
        if state.closed {
            return Err(interrupted());
        }
        let id = state.next_id;
        state.next_id += 1;
        state.jobs.push_back(Job { id, offset, len: buf.len() });
        if state.idle < state.jobs.len() {
            let shared = self.shared.clone();
            std::thread::Builder::new()
                .name("bodyjar-io".into())
                .spawn(move || shared.work())
                .map_err(Error::Io)?;
        }
        self.shared.work.notify_one();
        loop {
            if state.closed {
                return Err(interrupted());
            }
            if let Some(result) = state.results.remove(&id) {
                buf.copy_from_slice(&result?);
                return Ok(());
            }
            state = self.shared.done.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn len(&self) -> u64 {
        self.shared.source.len()
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        let mut state = self.state();
        while !state.closed {
            let Some(job) = state.jobs.pop_front() else {
                state.idle += 1;
                state = self.work.wait(state).unwrap_or_else(PoisonError::into_inner);
                state.idle -= 1;
                continue;
            };
            drop(state);
            let mut data = vec![0; job.len];
            let result = self.source.read_at(job.offset, &mut data).map(|()| data);
            state = self.state();
            if !state.closed {
                state.results.insert(job.id, result);
                self.done.notify_all();
            }
        }
    }
}

fn interrupted() -> Error {
    Error::Io(std::io::Error::new(ErrorKind::ConnectionAborted, "the player was closed"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};

    /// Blocks each read of offset 9 until the channel closes.
    struct Stuck(Mutex<Receiver<()>>);

    impl DiscSource for Stuck {
        fn read_at(&self, offset: u64, buf: &mut [u8]) -> Result<()> {
            if offset == 9 {
                let _ = self.0.lock().unwrap().recv();
            }
            buf.fill(offset as u8);
            Ok(())
        }

        fn len(&self) -> u64 {
            100
        }
    }

    #[test]
    fn reads_pass_through_and_stuck_ones_can_be_abandoned() {
        let (release, stuck) = channel();
        let source = Arc::new(Interruptible::new(Arc::new(Stuck(Mutex::new(stuck)))));
        let mut buf = [0; 4];
        source.read_at(7, &mut buf).unwrap();
        assert_eq!(buf, [7; 4]);

        let blocked = std::thread::spawn({
            let source = source.clone();
            move || source.read_at(9, &mut [0; 4])
        });
        source.read_at(3, &mut buf).unwrap();
        assert_eq!(buf, [3; 4], "another read does not wait for the stuck one");

        let started = Instant::now();
        source.interrupter().interrupt();
        assert!(blocked.join().unwrap().is_err());
        assert!(source.read_at(7, &mut buf).is_err());
        assert!(started.elapsed() < Duration::from_secs(1));
        drop(release);
    }
}
