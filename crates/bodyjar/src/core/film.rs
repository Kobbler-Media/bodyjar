//! Keeping BD-J's background out of the film's way.

use super::{Core, TitleKind};
use crate::event::VideoWindow;
use crate::java::Film;

/// Titles that loop a film or go on to the next leave a gap this short (90 kHz).
const GAP: i64 = 45_000;

#[derive(Default)]
pub(super) struct FilmWatch {
    /// When a film last played in this title.
    seen: Option<i64>,
    told: Film,
}

impl FilmWatch {
    /// A film counts as on screen until none has played for a moment.
    fn look(&mut self, playing: bool, window: VideoWindow, now: i64) -> Film {
        if playing {
            self.seen = Some(now);
        }
        match self.seen {
            Some(seen) if now - seen < GAP => Film::playing(window),
            _ => Film::Gone,
        }
    }
}

impl Core {
    pub(super) fn follow_film(&mut self, now: i64) {
        let film = if self.kind == TitleKind::Bdj {
            let over = self.ended && self.clock.is_done(now);
            let playing = self.reader.is_some() && !self.prepared && !over;
            match self.film.look(playing, self.video_window, now) {
                Film::Window(_) if !self.host_moves_film => Film::Whole,
                film => film,
            }
        } else {
            self.film.seen = None;
            Film::Whole
        };
        if self.film.told != film {
            self.film.told = film;
            self.java_planes.set_film(film);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_is_gone_once_nothing_followed_it() {
        let mut watch = FilmWatch::default();
        let hidden = VideoWindow { destination: [0.0; 4].into(), ..VideoWindow::default() };
        for (at, playing, window, film) in [
            (0, false, VideoWindow::default(), Film::Gone),
            (1, true, VideoWindow::default(), Film::Whole),
            (GAP, false, VideoWindow::default(), Film::Whole),
            (GAP + 1, false, VideoWindow::default(), Film::Gone),
            (GAP + 2, true, hidden, Film::Gone),
            (GAP + 3, true, VideoWindow::default(), Film::Whole),
        ] {
            assert_eq!(watch.look(playing, window, at), film, "at {at}");
        }
    }
}
