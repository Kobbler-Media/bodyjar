use std::collections::VecDeque;
use std::ops::Range;

/// Sequential readers followed at once: main video, sub-paths, jar files.
const MAX_STREAMS: usize = 8;

/// Spots sequential readers and queues the blocks they will want next.
pub(super) struct ReadAhead {
    max_window: u64,
    blocks: u64,
    /// Most recently active last.
    streams: Vec<Stream>,
    queue: VecDeque<Range<u64>>,
}

struct Stream {
    last: u64,
    window: u64,
    queued_to: u64,
}

impl ReadAhead {
    pub fn new(max_window: u64, blocks: u64) -> Self {
        Self {
            max_window,
            blocks,
            streams: Vec::new(),
            queue: VecDeque::new(),
        }
    }

    /// Note a read of `index`; true when there is new work queued.
    pub fn touch(&mut self, index: u64) -> bool {
        if self.max_window == 0 {
            return false;
        }
        let found = self
            .streams
            .iter()
            .position(|s| index == s.last || index == s.last + 1);
        let Some(position) = found else {
            if self.streams.len() == MAX_STREAMS {
                self.streams.remove(0);
            }
            self.streams.push(Stream {
                last: index,
                window: 0,
                queued_to: index + 1,
            });
            return false;
        };
        let mut stream = self.streams.remove(position);
        let mut queued = false;
        if index == stream.last + 1 {
            stream.last = index;
            // Doubling keeps short sequential runs from fetching far past
            // what they need.
            stream.window = (stream.window * 2).clamp(1, self.max_window);
            let from = stream.queued_to.max(index + 1);
            let to = (index + 1 + stream.window).min(self.blocks);
            if from < to && (from - index - 1) * 2 <= stream.window {
                self.queue.push_back(from..to);
                stream.queued_to = to;
                queued = true;
            }
        }
        self.streams.push(stream);
        queued
    }

    pub fn is_streaming(&self, index: u64) -> bool {
        self.streams.iter().any(|s| s.last == index && s.window > 0)
    }

    /// Up to `max` blocks to fetch, skipping work for readers that left.
    pub fn next(&mut self, max: u64) -> Option<Range<u64>> {
        while let Some(range) = self.queue.pop_front() {
            let wanted = self
                .streams
                .iter()
                .any(|s| s.last < range.end && range.end <= s.queued_to);
            if !wanted {
                continue;
            }
            let end = range.end.min(range.start + max);
            self.put_back(end..range.end);
            return Some(range.start..end);
        }
        None
    }

    pub fn put_back(&mut self, range: Range<u64>) {
        if !range.is_empty() {
            self.queue.push_front(range);
        }
    }
}
