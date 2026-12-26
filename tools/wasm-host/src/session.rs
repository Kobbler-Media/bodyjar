//! A disc's runtime on the host's single thread and clock.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bdj_disc::{Bdmv, DiscSource, UdfImage};
use bdj_platform::bluray::vfs::PlatformVfs;
use bdj_platform::harness::Harness;
use bdj_platform::navigator::Navigator;
use bdj_platform::playback::disc::DiscStructure;
use bdj_platform::playback::drain_emissions;
use bdj_platform::titles::{DiscTitles, TitleManager};
use bdj_platform::{ClockPlayer, DiscVfs};

pub struct Session {
    harness: Harness,
    player: Arc<Mutex<ClockPlayer>>,
    titles: Option<TitleManager>,
}

impl Session {
    pub fn new() -> Self {
        let harness = Harness::new(Vec::new());
        let player = Arc::new(Mutex::new(ClockPlayer::default()));
        harness.session.open(player.clone());
        Self { harness, player, titles: None }
    }

    pub fn load(&mut self, source: Arc<dyn DiscSource>) -> bdj_disc::Result<()> {
        let udf = Arc::new(UdfImage::open(source)?);
        let bdmv = Bdmv::new(&udf);
        let structure = DiscStructure::from_bdmv(&bdmv)?;
        let index = bdmv.index()?;
        *self.lock_player() = ClockPlayer::open(structure, &index);
        let files = PlatformVfs::new(Arc::new(DiscVfs::over(udf.clone())));
        self.harness.set_platform_vfs(Arc::new(files));
        let titles = DiscTitles::with_index(udf, index);
        self.titles = Some(TitleManager::attach(&self.harness.session, Arc::new(titles)));
        Ok(())
    }

    /// Selects a playlist and starts it at normal speed.
    pub fn play(&mut self, playlist: i32) -> bool {
        let mut player = self.lock_player();
        player.select_playlist(playlist, -1, -1, 0) && player.select_rate(1.0, 1)
    }

    fn lock_player(&self) -> MutexGuard<'_, ClockPlayer> {
        self.player.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets the title live through the time that passed since the last call.
    pub fn advance(&mut self, elapsed_ms: i64) {
        self.lock_player().advance(elapsed_ms.max(0) as u64);
        let navigator: Arc<Mutex<dyn Navigator + Send>> = self.player.clone();
        let Harness { machine, session, .. } = &mut self.harness;
        drain_emissions(machine, session, &navigator);
        if let Some(titles) = &mut self.titles {
            titles.poll(machine, session);
        }
    }

    /// What happened, such as `EndOfPlaylist(800)`.
    pub fn drain(&mut self) -> Vec<String> {
        let events = self.harness.session.drain_media_events();
        events.into_iter().map(|r| format!("{:?}({})", r.event, r.param)).collect()
    }

    pub fn close(mut self) {
        if let Some(titles) = &mut self.titles {
            titles.shutdown(&mut self.harness.machine, &self.harness.session);
        }
        let _ = self.harness.shutdown();
    }
}
