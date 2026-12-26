//! A host for tests: demuxes what it reads, shows pictures in real time and
//! reports what is on screen, like a video player.

#![allow(dead_code)]

pub mod screen;
mod video;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bodyjar::{DiscFiles, Event, LogLevel, Player, PlayerOptions, Read};

use screen::Screen;
use video::Video;

const MENU_LANGUAGE: u32 = 18;
const AUDIO_LANGUAGE: u32 = 16;
const SUBTITLE_LANGUAGE: u32 = 17;
const SUBTITLES: u32 = 2;
const ENGLISH: u32 = u32::from_be_bytes(*b"\0eng");

pub struct Host {
    pub player: Arc<Player>,
    pub screen: Screen,
    pub video: Video,
    /// The longest a read kept the host waiting.
    pub slowest_read: Duration,
    events: Vec<Event>,
    printed: Arc<Mutex<Vec<String>>>,
    still_until: Option<Instant>,
}

/// A disc built by `tools/test-discs/build.py`.
pub fn disc_image(id: &str) -> PathBuf {
    let built = std::env::var_os("BODYJAR_TEST_DISCS").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap()).join(".cache/bodyjar-scratch/test-discs")
    });
    let image = built.join(format!("discs/{id}.iso"));
    assert!(image.exists(), "{} is missing: run tools/test-discs/build.py", image.display());
    image
}

impl Host {
    /// Pictures appear `video_delay` after their data.
    pub fn open(image: &std::path::Path, video_delay: Duration) -> Self {
        Self::with_options(image, video_delay, PlayerOptions::default())
    }

    pub fn with_options(image: &std::path::Path, delay: Duration, options: PlayerOptions) -> Self {
        Self::start(delay, options, |options| Player::open_path(image, options))
    }

    pub fn with_files(files: Arc<dyn DiscFiles>) -> Self {
        Self::start(Duration::ZERO, PlayerOptions::default(), |options| Player::open_files(files, options))
    }

    fn start(
        delay: Duration,
        options: PlayerOptions,
        open: impl FnOnce(PlayerOptions) -> bodyjar::Result<Player>,
    ) -> Self {
        let screen = Screen::default();
        let printed: Arc<Mutex<Vec<String>>> = Arc::default();
        let lines = printed.clone();
        let options = PlayerOptions {
            subtitles: true,
            overlay: Some(Box::new(screen.clone())),
            log: Some(Arc::new(move |level, line| {
                if level != LogLevel::Info {
                    lines.lock().unwrap().push(line.into());
                }
            })),
            ..options
        };
        let player = Arc::new(open(options).unwrap());
        for language in [AUDIO_LANGUAGE, SUBTITLE_LANGUAGE, MENU_LANGUAGE] {
            player.write_register(language, ENGLISH, u32::MAX);
        }
        player.write_register(SUBTITLES, 1 << 31, 1 << 31);
        player.expect_positions();
        let video = Video::new(delay);
        Self { player, screen, video, slowest_read: Duration::ZERO, events: Vec::new(), printed, still_until: None }
    }

    pub fn run(&mut self, time: Duration) {
        self.run_until(time, |_| false);
    }

    /// Plays until an event arrives; false if it did not in time.
    pub fn run_until(&mut self, time: Duration, mut wanted: impl FnMut(&Event) -> bool) -> bool {
        let end = Instant::now() + time;
        let mut buf = vec![0; 192 * 32];
        while Instant::now() < end {
            if let Some(pts) = self.video.on_screen(Instant::now()) {
                self.player.set_position(pts);
            }
            let room = if self.video.wants_data() { &mut buf[..] } else { &mut [] };
            let asked = Instant::now();
            let read = self.player.read(room).unwrap();
            self.slowest_read = self.slowest_read.max(asked.elapsed());
            match read {
                Read::Data(n) => self.video.feed(&buf[..n]),
                Read::Event(event) => {
                    self.follow(event);
                    self.events.push(event);
                    if wanted(&event) {
                        return true;
                    }
                }
                Read::Idle => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        false
    }

    fn follow(&mut self, event: Event) {
        match event {
            Event::PlaylistStop | Event::Seek(_) => {
                self.video.flush();
                self.still_until = None;
            }
            Event::PlayItem(_) => self.still_until = None,
            Event::Timestamps { reset: true, .. } => self.video.begin(),
            Event::StillTime(seconds) => {
                std::thread::sleep(Duration::from_millis(5));
                if seconds > 0 && self.video.is_drained() {
                    let hold = Duration::from_secs(seconds.into());
                    let until = *self.still_until.get_or_insert_with(|| Instant::now() + hold);
                    if Instant::now() >= until {
                        self.player.skip_still().unwrap();
                        self.still_until = None;
                    }
                }
            }
            Event::EndOfTitle | Event::Idle { .. } => std::thread::sleep(Duration::from_millis(5)),
            _ => {}
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// What the disc's programs printed, and errors.
    pub fn printed(&self) -> Vec<String> {
        self.printed.lock().unwrap().clone()
    }
}

/// An event as the test disc manifest writes it.
pub fn describe(event: &Event) -> Option<String> {
    let flag = |on: &bool| u32::from(*on);
    let (name, param) = match event {
        Event::Error(_) => ("ERROR", 0),
        Event::ReadError => ("READ_ERROR", 0),
        Event::Encrypted => ("ENCRYPTED", 0),
        Event::Angle(n) => ("ANGLE", *n),
        Event::Title(n) => ("TITLE", *n),
        Event::Playlist(n) => ("PLAYLIST", *n),
        Event::PlayItem(n) => ("PLAYITEM", *n),
        Event::Chapter(n) => ("CHAPTER", *n),
        Event::PlayMark(n) => ("PLAYMARK", *n),
        Event::EndOfTitle => ("END_OF_TITLE", 0),
        Event::AudioStream(n) => ("AUDIO_STREAM", *n),
        Event::InteractiveStream(n) => ("IG_STREAM", *n),
        Event::SubtitleStream(n) => ("PG_TEXTST_STREAM", *n),
        Event::ShowSubtitles(on) => ("PG_TEXTST", flag(on)),
        Event::SecondaryAudioStream(n) => ("SECONDARY_AUDIO_STREAM", *n),
        Event::ShowSecondaryAudio(on) => ("SECONDARY_AUDIO", flag(on)),
        Event::SecondaryVideoStream(n) => ("SECONDARY_VIDEO_STREAM", *n),
        Event::ShowSecondaryVideo(on) => ("SECONDARY_VIDEO", flag(on)),
        Event::SecondaryVideoSize(n) => ("SECONDARY_VIDEO_SIZE", *n),
        Event::PlaylistStop => ("PLAYLIST_STOP", 0),
        Event::Discontinuity { clip_time } => ("DISCONTINUITY", *clip_time),
        Event::Seek(time) => ("SEEK", *time),
        Event::Pause(on) => ("STILL", flag(on)),
        Event::StillTime(seconds) => ("STILL_TIME", *seconds),
        Event::SoundEffect(n) => ("SOUND_EFFECT", (*n).into()),
        Event::Popup(on) => ("POPUP", flag(on)),
        Event::Menu(on) => ("MENU", flag(on)),
        Event::Stereoscopic(on) => ("STEREOSCOPIC_STATUS", flag(on)),
        Event::KeyInterest(keys) => ("KEY_INTEREST_TABLE", *keys),
        Event::UserOperations(mask) => ("UO_MASK_CHANGED", *mask),
        Event::Idle { .. } | Event::Timestamps { .. } | Event::VideoWindow(_) => return None,
    };
    Some(format!("{name} {param}"))
}
