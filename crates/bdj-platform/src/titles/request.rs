//! The title requests apps and the host queue for the manager.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, MutexGuard};

use crate::session::Session;

pub const TITLE_TOP_MENU: i32 = 0;
pub const TITLE_FIRST_PLAY: i32 = 0xffff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleRequest {
    Start {
        title: i32,
        /// Restart title-bound apps even when they are in both tables.
        restart: bool,
    },
    Stop {
        /// The title context was destroyed, not only stopped.
        destroy: bool,
    },
}

/// The session's request queue. It takes requests only once a manager
/// has attached; until then title selection stays with the navigator.
#[derive(Debug, Default)]
pub struct TitleRequests {
    title_count: Option<i32>,
    queue: VecDeque<TitleRequest>,
    superseded: usize,
    asked: Arc<AtomicU64>,
}

impl Session {
    fn title_requests(&self) -> MutexGuard<'_, TitleRequests> {
        self.titles.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn attach_titles(&self, title_count: i32) {
        self.title_requests().title_count = Some(title_count);
    }

    /// Whether a title manager consumes this session's requests.
    pub fn titles_managed(&self) -> bool {
        self.title_requests().title_count.is_some()
    }

    /// Whether the managed disc's index carries `title`.
    pub fn title_exists(&self, title: i32) -> bool {
        self.title_requests().title_count.is_some_and(|count| {
            title == TITLE_FIRST_PLAY || (TITLE_TOP_MENU..=count).contains(&title)
        })
    }

    /// Queue a title start and return at once, so an app can call this
    /// from a thread its own teardown will wait for. A start that is
    /// still queued behind this one is superseded.
    pub fn request_title(&self, title: i32, restart: bool) -> bool {
        if !self.title_exists(title) {
            return false;
        }
        let mut requests = self.title_requests();
        while matches!(requests.queue.back(), Some(TitleRequest::Start { .. })) {
            requests.queue.pop_back();
            requests.superseded += 1;
        }
        requests.queue.push_back(TitleRequest::Start { title, restart });
        requests.asked.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// How many titles were asked for so far.
    pub(crate) fn titles_asked(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.title_requests().asked)
    }

    pub fn request_title_stop(&self, destroy: bool) {
        self.title_requests()
            .queue
            .push_back(TitleRequest::Stop { destroy });
    }

    pub(super) fn next_title_request(&self) -> Option<TitleRequest> {
        self.title_requests().queue.pop_front()
    }

    pub(super) fn title_request_pending(&self) -> bool {
        !self.title_requests().queue.is_empty()
    }

    pub(super) fn take_superseded_titles(&self) -> usize {
        std::mem::take(&mut self.title_requests().superseded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_need_an_attached_manager_and_a_known_title() {
        let session = Session::new();
        assert!(!session.request_title(1, true));
        session.attach_titles(2);
        for (title, known) in [
            (TITLE_TOP_MENU, true),
            (1, true),
            (2, true),
            (3, false),
            (-1, false),
            (TITLE_FIRST_PLAY, true),
        ] {
            assert_eq!(session.request_title(title, true), known, "title {title}");
        }
    }

    #[test]
    fn a_later_start_supersedes_queued_starts_but_not_a_stop() {
        let session = Session::new();
        session.attach_titles(3);
        session.request_title(1, true);
        session.request_title_stop(false);
        session.request_title(2, true);
        session.request_title(3, false);

        let drained: Vec<_> = std::iter::from_fn(|| session.next_title_request()).collect();
        assert_eq!(
            drained,
            [
                TitleRequest::Start { title: 1, restart: true },
                TitleRequest::Stop { destroy: false },
                TitleRequest::Start { title: 3, restart: false },
            ]
        );
        assert_eq!(session.take_superseded_titles(), 1);
    }
}
