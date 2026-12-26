//! Opens a synthetic disc image through UDF, BDMV and index parsing, runs an application on it and
//! collects what tests check: printed lines, media events, navigator calls and registers.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use bdj_disc::PlayerProfile;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, NavCall, Navigator, Reg};
use bdj_platform::ClockPlayer;
use bdj_platform::recording::RecordingNav;
use bdj_platform::session::MediaRecord;

pub struct DiscOpened {
    /// The disc is attached and its profile registers are written.
    pub control: ClockPlayer,
    pub profile: PlayerProfile,
    /// File names under /BDMV/BDJO, without the extension.
    pub bdjo_names: Vec<String>,
}

impl DiscOpened {
    pub fn psr(&self, num: u32) -> i32 {
        self.control.registers.psr_read(num) as i32
    }
}

/// The profile registers are written before any application loads.
pub fn open_disc(image: &[u8]) -> bdj_disc::Result<DiscOpened> {
    open_disc_source(Arc::new(bdj_disc::MemorySource::new(image.to_vec())))
}

pub fn open_disc_source(image: Arc<dyn bdj_disc::DiscSource>) -> bdj_disc::Result<DiscOpened> {
    let udf = bdj_disc::UdfImage::open(image)?;
    let bdmv = bdj_disc::Bdmv::new(&udf);
    let mut bdjo_names: Vec<String> = udf
        .list("/BDMV/BDJO")
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.name.trim_end_matches(".bdjo").to_string())
        .collect();
    bdjo_names.sort();
    let structure = bdj_platform::playback::disc::DiscStructure::from_bdmv(&bdmv)?;
    let index = bdmv.index()?;
    Ok(DiscOpened {
        control: ClockPlayer::open(structure, &index),
        profile: bdj_disc::player_profile(&index),
        bdjo_names,
    })
}

pub struct ConformanceResult {
    pub lines: Vec<String>,
    pub nav_calls: Option<Vec<NavCall>>,
    pub media_ring: Vec<MediaRecord>,
    pub psr31: i32,
    /// Title number and the playlists it spans.
    pub titles: Vec<(i32, Vec<i32>)>,
    /// Playlist, clip count and mark count, in order of first reference.
    pub playlists: Vec<(i32, i32, i32)>,
    /// File name and the class of its first application.
    pub bdjo_classes: Vec<(String, String)>,
    pub profile: PlayerProfile,
}

pub struct ConformanceHarness {
    pub harness: Harness,
    /// The navigator handle natives receive.
    pub handle: i64,
    nav: Arc<Mutex<dyn Navigator + Send>>,
    /// The same object as `nav`, with its type.
    trace: Arc<Mutex<RecordingNav<ClockPlayer>>>,
    pub profile: PlayerProfile,
    bdjo_names: Vec<String>,
}

impl ConformanceHarness {
    pub fn new(
        image: &[u8],
        extra_classes: Vec<(&'static str, Vec<u8>)>,
    ) -> bdj_disc::Result<ConformanceHarness> {
        ConformanceHarness::new_source(
            Arc::new(bdj_disc::MemorySource::new(image.to_vec())),
            extra_classes,
        )
    }

    pub fn new_source(
        image: Arc<dyn bdj_disc::DiscSource>,
        extra_classes: Vec<(&'static str, Vec<u8>)>,
    ) -> bdj_disc::Result<ConformanceHarness> {
        let opened = open_disc_source(image)?;
        let concrete = Arc::new(Mutex::new(RecordingNav::new(opened.control)));
        let harness = Harness::new(extra_classes);
        let handle = harness.open(concrete.clone());
        Ok(ConformanceHarness {
            harness,
            handle,
            nav: concrete.clone(),
            trace: concrete,
            profile: opened.profile,
            bdjo_names: opened.bdjo_names,
        })
    }

    pub fn read_psr(&self, num: i32) -> i32 {
        self.nav
            .lock()
            .expect("navigator lock poisoned")
            .read_reg(Reg::Psr, num)
    }

    /// Emissions are delivered after the navigator lock is released, because delivery calls Java.
    pub fn pump_clock(&mut self, ms: u64) {
        self.trace
            .lock()
            .expect("navigator lock poisoned")
            .inner
            .advance(ms);
        bdj_platform::playback::drain_emissions(&mut self.harness.machine, &self.harness.session, &self.nav);
    }

    pub fn with_control<R>(&self, f: impl FnOnce(&mut ClockPlayer) -> R) -> R {
        let mut nav = self
            .trace
            .lock()
            .expect("navigator lock poisoned");
        f(&mut nav.inner)
    }

    pub fn drain_media(&self) -> Vec<(BdjEvent, i32)> {
        self.harness
            .session
            .drain_media_events()
            .into_iter()
            .map(|r| (r.event, r.param))
            .collect()
    }

    /// Organisation id, application id and class of the first application in a BDJO.
    pub fn disc_app(&self, name: &str) -> Option<(u32, u32, String)> {
        let mut nav = self.nav.lock().expect("navigator lock poisoned");
        let data = nav.bdjo(name)?;
        let app = data.apps.first()?;
        Some((app.oid, app.aid, app.xlet_class.clone()))
    }

    /// Applications may not write PSR31, so tests set it in the player.
    pub fn seed_psr_setting(&mut self, num: u32, value: i32) {
        let trace = self.trace.lock().expect("navigator lock poisoned");
        trace.inner.registers.psr_write(num, value as u32);
    }

    /// Takes the profile from the disc and logs the same line as `Harness::load_app_derived`.
    pub fn load_app_disc_policy(
        &mut self,
        spec: &AppSpec,
        jar_bytes: &[u8],
        trust: &bdj_platform::signing::TrustList,
    ) -> Result<bdj_vm::mem::JRef, bdj_platform::session::BdjError> {
        let ctx = self.harness.load_app_signed(spec, jar_bytes, trust)?;
        let rec: bdj_platform::session::CtxRecord =
            self.harness
                .session
                .context(ctx)
                .ok_or_else(|| bdj_platform::session::BdjError::Java(
                    "load_app_disc_policy: no context record".into(),
                ))?;
        let status = rec.signature;
        let family = self.profile.profile_family();
        let policy = bdj_platform::permissions::DiscPolicy::derive(family, status, &rec.prf);
        let group = bdj_platform::session::CtxRecord::group_name_for(spec.oid, spec.aid);
        let line = format!(
            "policy derived: family {}, status {status}, prf {}, gated {}, \
             network {}, /LOCAL {}, /PERSISTENT {} ({group} {})",
            policy.profile_family,
            policy.requested.len(),
            policy.gated.len(),
            if policy.network_available { "yes" } else { "no" },
            if policy.local_store { "yes" } else { "no" },
            if policy.persistent_store { "yes" } else { "no" },
            spec.xlet_class,
        );
        self.harness
            .session
            .log("info", bdj_platform::permissions::PERMISSION_LOGGER, &line);
        self.harness.install_policy(policy);
        Ok(ctx)
    }

    /// Drains the media events. The call trace is copied before this method's own navigator reads.
    pub fn result(&self) -> ConformanceResult {
        let nav_calls = Some(self.trace.lock().expect("navigator lock poisoned").calls.clone());
        let (titles, playlists, bdjo_classes, psr31) = {
            let mut nav = self.nav.lock().expect("navigator lock poisoned");
            let titles: Vec<(i32, Vec<i32>)> = nav
                .title_infos()
                .into_iter()
                .map(|t| (t.title_number, t.playlists))
                .collect();
            let mut playlists: Vec<(i32, i32, i32)> = Vec::new();
            for (_, pls) in &titles {
                for pl in pls {
                    if !playlists.iter().any(|(n, _, _)| n == pl) {
                        let info = nav.playlist_info(*pl);
                        playlists.push((info.playlist, info.clip_count, info.mark_count));
                    }
                }
            }
            let mut bdjo_classes: Vec<(String, String)> = Vec::new();
            for name in &self.bdjo_names {
                if let Some(d) = nav.bdjo(name) {
                    let class = d
                        .apps
                        .first()
                        .map(|a| a.xlet_class.clone())
                        .unwrap_or_default();
                    bdjo_classes.push((name.clone(), class));
                }
            }
            (titles, playlists, bdjo_classes, nav.read_reg(Reg::Psr, 31))
        };
        ConformanceResult {
            lines: self.harness.captured().lines().map(|l| l.to_string()).collect(),
            nav_calls,
            media_ring: self.harness.session.drain_media_events(),
            psr31,
            titles,
            playlists,
            bdjo_classes,
            profile: self.profile,
        }
    }
}