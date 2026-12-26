//! Starting a prepared BD-J title's apps.

use bdj_disc::bdmv::{BdjoFile, KeyInterest, TerminalInfo};
use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, Value, VmError};

use super::events::notify_new_database;
use super::manager::LOG;
use super::prepare::{AppKey, BdjTitle, TitleApp};
use crate::awt::font;
use crate::bluray::ti::publish_title;
use crate::havi::modes;
use crate::lifecycle;
use crate::natutil;
use crate::navigator::Reg;
use crate::session::Session;

const PSR_TITLE: i32 = 4;

/// An app the manager loaded and has not started to tear down.
pub(super) struct RunningApp {
    pub key: AppKey,
    pub context: JRef,
    pub scope: ScopeId,
    pub last_state: i32,
}

impl RunningApp {
    pub fn name(&self) -> String {
        format!(
            "{} ({:08x}.{:04x})",
            self.key.xlet_class.replace('/', "."),
            self.key.oid,
            self.key.aid
        )
    }
}

pub(super) struct Launched {
    /// The player of the title's autostart playlist.
    pub player: Option<JRef>,
    /// Apps whose load failed half way and need releasing.
    pub broken: Vec<RunningApp>,
}

/// Run a title: load the apps that are not already in `apps`, then post
/// a start to every autostart app without waiting for any.
pub(super) fn launch(
    machine: &mut Machine,
    session: &Session,
    title: BdjTitle,
    apps: &mut Vec<RunningApp>,
) -> Launched {
    let mut broken = Vec::new();
    configure_player(session, &title);
    if let Err(e) = configure_screen(machine, session, &title.bdjo.terminal_info) {
        session.log("error", LOG, &format!("resolution or default font not set: {e}"));
    }
    if let Err(e) = publish_title(machine, session, Some(title.title)) {
        session.log("error", LOG, &format!("title context not updated: {e}"));
    }

    session.app_table().publish(title.bdjo.apps.clone());
    let mut autostart = Vec::new();
    for app in title.apps {
        let (start, priority) = (app.autostart, app.priority);
        let survivor = apps.iter().find(|a| app.survives && a.key == app.key);
        let context = match survivor {
            Some(running) => {
                session.set_args(running.context, app.spec.args.clone());
                running.context
            }
            None => match load(machine, session, app) {
                Ok(running) => {
                    apps.push(running);
                    apps[apps.len() - 1].context
                }
                Err(partial) => {
                    broken.extend(partial);
                    continue;
                }
            },
        };
        if start {
            autostart.push((priority, context));
        }
    }
    notify_new_database(machine, session);

    let player = autostart_playlist(&title.bdjo).and_then(|playlist| {
        play(machine, session, playlist)
            .map_err(|e| {
                session.log("error", LOG, &format!("autostart playlist {playlist}: {e}"));
            })
            .ok()
    });

    autostart.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
    for (_, context) in autostart {
        if let Err(e) = lifecycle::start(machine, session, context) {
            session.log("error", LOG, &format!("autostart failed: {e}"));
        }
    }
    Launched { player, broken }
}

fn configure_player(session: &Session, title: &BdjTitle) {
    let Some(nav) = session.primary_nav().and_then(|h| session.navigator(h).ok()) else {
        return;
    };
    let mut nav = nav.lock().unwrap_or_else(|e| e.into_inner());
    let terminal = &title.bdjo.terminal_info;
    nav.set_uo_mask(terminal.menu_call_mask, terminal.title_search_mask);
    nav.set_key_interest(key_interest_mask(&title.bdjo.key_interest));
    nav.write_reg(Reg::Psr, PSR_TITLE, title.title, u32::MAX);
    for (register, value) in &title.gprs {
        nav.write_reg(Reg::Gpr, *register, *value, u32::MAX);
    }
}

fn configure_screen(
    machine: &mut Machine,
    session: &Session,
    terminal: &TerminalInfo,
) -> Result<(), JavaFault> {
    let size = match terminal.initial_havi_config_id {
        2 => (1280, 720),
        3 | 5 => (720, 480),
        4 => (720, 576),
        6 => (960, 540),
        _ => (1920, 1080),
    };
    modes::start_with(machine, session, size)?;
    font::set_default(machine, session, &terminal.default_font)
}

fn key_interest_mask(keys: &KeyInterest) -> i32 {
    [
        keys.play,
        keys.stop,
        keys.fast_forward,
        keys.rewind,
        keys.next_track,
        keys.previous_track,
        keys.pause,
        keys.still_off,
        keys.secondary_audio,
        keys.secondary_video,
        keys.subtitles,
    ]
    .iter()
    .enumerate()
    .fold(0, |mask, (bit, wanted)| mask | (i32::from(*wanted) << bit))
}

/// Load one app in a classloader scope of its own. A failure returns the
/// half-loaded app if there is one to release.
fn load(
    machine: &mut Machine,
    session: &Session,
    mut app: TitleApp,
) -> Result<RunningApp, Option<RunningApp>> {
    let scope = machine.open_scope(ScopeId::ROOT);
    machine.add_host_classes_in(scope, app.classes);

    let before = session.load_order();
    app.spec.scope = Some(scope);
    let result = lifecycle::load(machine, session, &app.spec);
    let running = |context| RunningApp {
        key: app.key,
        context,
        scope,
        last_state: -1,
    };
    match result {
        Ok(context) => Ok(running(context)),
        Err(e) => {
            session.log("error", LOG, &format!("{} did not load: {e}", app.spec.xlet_class));
            let partial = session.load_order().into_iter().find(|c| !before.contains(c));
            Err(partial.map(running))
        }
    }
}

fn autostart_playlist(bdjo: &BdjoFile) -> Option<i32> {
    let playlists = &bdjo.accessible_playlists;
    let first = playlists.playlists.first()?;
    if playlists.autostart_first_playlist {
        first.parse().ok()
    } else {
        None
    }
}

fn play(machine: &mut Machine, session: &Session, playlist: i32) -> Result<JRef, VmError> {
    let url = machine.new_string_obj(&format!("bd://PLAYLIST:{playlist:05}"))?;
    let locator = natutil::alloc(machine, crate::jmf::MEDIA_LOCATOR).map_err(VmError::Java)?;
    lifecycle::call_void(
        machine,
        locator,
        "<init>",
        "(Ljava/lang/String;)V",
        &[Value::Ref(url)],
    )?;
    let player = lifecycle::static_ref(
        machine,
        "javax/media/Manager",
        "createPlayer",
        "(Ljavax/media/MediaLocator;)Ljavax/media/Player;",
        &[Value::Ref(locator)],
    )?;
    let player = session.retain(machine, player);
    let started = lifecycle::call_void(machine, player, "start", "()V", &[]);
    if started.is_err() {
        session.release(player);
    }
    started.map(|()| player)
}
