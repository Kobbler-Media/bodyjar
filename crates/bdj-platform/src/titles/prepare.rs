//! Resolving a title request to the apps it runs. This is all disc I/O
//! and parsing, so it runs on its own thread and never on the pump's.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use bdj_disc::bdmv::{BdjoApp, BdjoFile, ObjectRef};
use bdj_hdmv::registers::GPR_COUNT;
use bdj_hdmv::vm::{HdmvRunOutcome, HdmvVm};

use super::home::home;
use super::request::{TITLE_FIRST_PLAY, TITLE_TOP_MENU};
use super::source::{ClassFiles, TitleSource};
use crate::lifecycle::AppSpec;

const APP_TYPE_BDJ: u8 = 1;
const CONTROL_AUTOSTART: u8 = 1;
/// The BDJO binding bit of an app that belongs to one title.
const BINDING_TITLE: u8 = 0x02;

/// An app's identity across titles. Discs reuse one application id for
/// different programs, so the class is part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AppKey {
    pub oid: u32,
    pub aid: u32,
    pub xlet_class: String,
}

pub(super) struct TitleApp {
    pub key: AppKey,
    pub spec: AppSpec,
    pub autostart: bool,
    pub priority: u8,
    /// Already running, and allowed to continue into this title.
    pub survives: bool,
    pub classes: ClassFiles,
}

/// A BD-J title, ready to launch.
pub(super) struct BdjTitle {
    pub title: i32,
    pub bdjo: BdjoFile,
    pub apps: Vec<TitleApp>,
    /// Registers the movie object that led here left for the title.
    pub gprs: Vec<(i32, i32)>,
}

/// Where a title request leads.
pub(super) enum Destination {
    Bdj(Box<BdjTitle>),
    /// An HDMV title: the host plays it.
    Hdmv(i32),
}

pub(super) struct Prepared {
    pub destination: Destination,
    pub notes: Vec<String>,
}

pub(super) struct PrepareJob {
    result: Receiver<Result<Prepared, String>>,
}

impl PrepareJob {
    pub fn spawn(
        source: &Arc<dyn TitleSource>,
        title: i32,
        restart: bool,
        running: Vec<AppKey>,
    ) -> PrepareJob {
        let (tx, result) = channel();
        let worker = {
            let (source, running, tx) = (Arc::clone(source), running.clone(), tx.clone());
            move || {
                let _ = tx.send(prepare(&*source, title, restart, &running));
            }
        };
        let spawned = std::thread::Builder::new()
            .name("bdj-title".to_string())
            .spawn(worker);
        if spawned.is_err() {
            // Targets without threads (wasm) have no choice but to read here.
            let _ = tx.send(prepare(&**source, title, restart, &running));
        }
        PrepareJob { result }
    }

    pub fn poll(&self) -> Option<Result<Prepared, String>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("the title could not be read (the reader panicked)".to_string()))
            }
        }
    }
}

fn prepare(
    source: &dyn TitleSource,
    title: i32,
    restart: bool,
    running: &[AppKey],
) -> Result<Prepared, String> {
    let mut notes = Vec::new();
    let Some((title, bdjo_name, gprs)) = resolve(source, title, &mut notes)? else {
        return Ok(Prepared {
            destination: Destination::Hdmv(title),
            notes,
        });
    };
    let bdjo = source
        .bdjo(&bdjo_name)
        .map_err(|e| format!("BDJO {bdjo_name}: {e}"))?;
    let apps = bdjo
        .apps
        .iter()
        .filter(|app| app.app_type == APP_TYPE_BDJ)
        .map(|app| title_app(source, app, restart, running, &mut notes))
        .collect();
    Ok(Prepared {
        destination: Destination::Bdj(Box::new(BdjTitle {
            title,
            bdjo,
            apps,
            gprs,
        })),
        notes,
    })
}

type Landing = (i32, String, Vec<(i32, i32)>);

/// The BD-J title a request lands on, or `None` for the host's HDMV
/// player. First Playback and Top Menu are often movie objects that only
/// compute a jump to a BD-J title, so those run here.
fn resolve(
    source: &dyn TitleSource,
    title: i32,
    notes: &mut Vec<String>,
) -> Result<Option<Landing>, String> {
    let index = source.index();
    let object = match title {
        TITLE_TOP_MENU => &index.top_menu.object,
        TITLE_FIRST_PLAY => &index.first_play.object,
        n => {
            let row = usize::try_from(n - 1).ok().and_then(|i| index.titles.get(i));
            &row.ok_or_else(|| format!("title {n} is not on the disc"))?.object
        }
    };
    if let ObjectRef::Bdj(bdj) = object {
        return Ok(Some((title, bdj.name.clone(), Vec::new())));
    }
    if title != TITLE_TOP_MENU && title != TITLE_FIRST_PLAY {
        return Ok(None);
    }
    let movie = source.movie_objects()?;
    let registers = source.registers();
    let before = registers.snapshot();
    let mut vm = HdmvVm::with_registers(index.clone(), movie, registers);
    let outcome = match title {
        TITLE_TOP_MENU => vm.enter_top_menu(),
        _ => vm.enter_first_play(),
    }
    .and_then(|()| vm.run());
    match outcome {
        Ok(HdmvRunOutcome::LandedBdjo { title: landed, bdjo_name }) => {
            let gprs = (0..GPR_COUNT as u32)
                .filter(|&n| vm.gpr(n) != before.gpr_read(n))
                .map(|n| (n as i32, vm.gpr(n) as i32))
                .collect();
            Ok(Some((landed as i32, bdjo_name, gprs)))
        }
        Ok(other) => {
            notes.push(format!("title {title} is an HDMV title ({other:?})"));
            Ok(None)
        }
        Err(e) => {
            notes.push(format!("title {title} needs the HDMV player: {e}"));
            Ok(None)
        }
    }
}

fn title_app(
    source: &dyn TitleSource,
    app: &BdjoApp,
    restart: bool,
    running: &[AppKey],
    notes: &mut Vec<String>,
) -> TitleApp {
    let spec = AppSpec {
        oid: app.org_id,
        aid: u32::from(app.app_id),
        xlet_class: app.initial_class.replace('.', "/"),
        home: home(&app.base_dir),
        args: app.params.clone(),
        scope: None,
    };
    let key = AppKey {
        oid: spec.oid,
        aid: spec.aid,
        xlet_class: spec.xlet_class.clone(),
    };
    let title_bound = app.binding & BINDING_TITLE != 0;
    let survives = running.contains(&key) && !(restart && title_bound);
    let mut classes = Vec::new();
    if !survives {
        for entry in classpath(app) {
            match source.class_files(&entry) {
                Ok(files) => classes.extend(files),
                Err(e) => notes.push(format!("{}: classpath: {e}", app.initial_class)),
            }
        }
    }
    TitleApp {
        key,
        spec,
        autostart: app.control_code == CONTROL_AUTOSTART,
        priority: app.priority,
        survives,
        classes,
    }
}

/// The `BDMV/JAR` entries an app loads classes from, least specific
/// first: a scope resolves the most recently added name first, so the
/// app's own archive goes last.
fn classpath(app: &BdjoApp) -> Vec<String> {
    let base = app.base_dir.trim_matches('/');
    let mut entries: Vec<String> = Vec::new();
    let extensions = app
        .classpath_extension
        .split(';')
        .filter(|part| !part.is_empty())
        .map(|part| part.strip_prefix('/').unwrap_or(base));
    for path in std::iter::once(base).chain(extensions) {
        let entry = path.split('/').next().unwrap_or_default().to_string();
        if !entry.is_empty() && !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    entries.reverse();
    entries
}
