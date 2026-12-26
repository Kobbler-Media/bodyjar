//! Routes the player's events to titles, media players, keys and the mouse. Also the entry points for
//! remote-control keys and key masks.

use bdj_vm::{Machine, Value};

use crate::navigator::BdjEvent;
use crate::session::{BdjError, Session};

/// Handle one event; the result says whether something took it.
pub fn route(
    machine: &mut Machine,
    session: &Session,
    event: BdjEvent,
    param: i32,
    pending: &[crate::lifecycle::AppSpec],
) -> Result<bool, BdjError> {
    match event {
        BdjEvent::None => {
            session.log(
                "error",
                "bdj",
                &format!("processEvent: NONE (param {param}) — ignored"),
            );
            Ok(false)
        }
        BdjEvent::Start if session.titles_managed() => {
            let queued = session.request_title(param, true);
            if !queued {
                session.log("error", "bdj", &format!("START: the disc has no title {param}"));
            }
            Ok(queued)
        }
        BdjEvent::Stop if session.titles_managed() => {
            session.request_title_stop(false);
            Ok(true)
        }
        BdjEvent::Start => {
            let loaded = crate::lifecycle::process_start(machine, session, pending)
                .map_err(|e| BdjError::Java(e.to_string()))?;
            Ok(loaded && param >= 0)
        }
        BdjEvent::Stop => {
            match session.title_context() {
                Some(tc) => match machine.call_method(tc, "stop", "()V", &[]) {
                    Ok(_) => Ok(true),
                    Err(e) => {
                        session.log(
                            "error",
                            "bdj",
                            &format!("stopTitle() failed: {e}"),
                        );
                        Ok(false)
                    }
                },
                None => {
                    session.log(
                        "info",
                        "bdj",
                        "stopTitle: no live title context",
                    );
                    Ok(true)
                }
            }
        }
        BdjEvent::Psr102 => {
            let delivered =
                crate::bdplus::receive(machine, session, param).map_err(|e| BdjError::Java(e.to_string()))?;
            if delivered == 0 {
                session.log(
                    "debug",
                    "bdj",
                    &format!("Status.receive({param}): no listeners"),
                );
            }
            Ok(true)
        }
        BdjEvent::Playlist | BdjEvent::Playitem
        | BdjEvent::Chapter | BdjEvent::Mark | BdjEvent::Pts | BdjEvent::EndOfPlaylist
        | BdjEvent::Seek | BdjEvent::Rate | BdjEvent::Angle | BdjEvent::AudioStream
        | BdjEvent::Subtitle | BdjEvent::SecondaryStream | BdjEvent::UoMasked => {
            // Recorded even without a player, so that a host or test can see what arrived.
            session.record_media_event(event, param);
            let players = session.players();
            if players.is_empty() {
                return Ok(false);
            }
            let mut handled = false;
            for p in players {
                match machine.call_method(p, "statusEvent", "(II)Z", &[
                    Value::Int(event.wire() as i32),
                    Value::Int(param),
                ]) {
                    Ok(Value::Int(1)) => handled = true,
                    Ok(_) => {}
                    Err(e) => {
                        session.log(
                            "error",
                            "bdj",
                            &format!("onEvent: player statusEvent failed: {e}"),
                        );
                    }
                }
            }
            Ok(handled)
        }
        BdjEvent::VkKey if session.titles_managed() && is_root_menu(param as u32) => {
            menu_call(machine, session, param as u32)
        }
        BdjEvent::VkKey => Ok(crate::dvb::event::receive_key(machine, session, param)),
        BdjEvent::Mouse => {
            let at = (param >> 16 & 0xFFFF, param & 0xFFFF);
            crate::pointer::mouse::moved(machine, session, at).map_err(|e| BdjError::Java(e.to_string()))
        }
    }
}

/// Flag bits of a key parameter.
pub const BD_VK_KEY_PRESSED: u32 = 0x8000_0000;
pub const BD_VK_KEY_TYPED: u32 = 0x4000_0000;
pub const BD_VK_KEY_RELEASED: u32 = 0x2000_0000;
const BD_VK_FLAGS_MASK: u32 = 0xE000_0000;
/// The root menu key, which applications never receive.
pub const BD_VK_ROOT_MENU: u32 = 10;

/// The bit of the user operation mask that forbids the menu call.
const UO_MENU_CALL: u64 = 1;

fn is_root_menu(key: u32) -> bool {
    key & !BD_VK_FLAGS_MASK == BD_VK_ROOT_MENU
}

/// The root menu key starts the disc's Top Menu title, unless the running title masks the menu
/// call.
fn menu_call(machine: &mut Machine, session: &Session, key: u32) -> Result<bool, BdjError> {
    let flags = key & BD_VK_FLAGS_MASK;
    if flags != 0 && flags & BD_VK_KEY_TYPED == 0 {
        return Ok(false);
    }
    let masked = match session.primary_nav() {
        Some(handle) => {
            let nav = session.navigator(handle)?;
            let mask = nav.lock().unwrap_or_else(|e| e.into_inner()).get_uo_mask();
            mask & UO_MENU_CALL != 0
        }
        None => false,
    };
    if masked {
        let position = UO_MENU_CALL.trailing_zeros() as i32;
        route(machine, session, BdjEvent::UoMasked, position, &[])?;
        return Ok(false);
    }
    Ok(session.request_title(crate::titles::TITLE_TOP_MENU, true))
}

/// Handle a remote-control key. One without flag bits counts as pressed, typed and released at once.
/// The root menu key is not passed on to applications.
pub fn user_input(
    machine: &mut Machine,
    session: &Session,
    handle: i64,
    key: u32,
    pending: &[crate::lifecycle::AppSpec],
) -> Result<bool, BdjError> {
    if is_root_menu(key) && !session.titles_managed() {
        session.log(
            "info",
            "bdj",
            &format!(
                "bd_user_input: ROOT_MENU ({key:#x}) intercepted — BD-J never sees it; the player makes the menu call"
            ),
        );
        return Ok(false);
    }
    let mut key = key;
    if key & BD_VK_FLAGS_MASK == 0 {
        key |= BD_VK_KEY_PRESSED | BD_VK_KEY_TYPED | BD_VK_KEY_RELEASED;
    }
    crate::lifecycle::process_event(
        machine,
        session,
        handle,
        BdjEvent::VkKey.wire(),
        key as i32,
        pending,
    )
}

/// Mask the menu call and title search operations; an unknown navigator handle is an error.
pub fn set_uo_mask(
    session: &Session,
    handle: i64,
    menu_call: bool,
    title_search: bool,
) -> Result<(), BdjError> {
    let nav = session.navigator(handle)?;
    let mut nav = nav.lock().expect("navigator lock poisoned");
    nav.set_uo_mask(menu_call, title_search);
    Ok(())
}

/// Set which keys the running title wants; an unknown navigator handle is an error.
pub fn set_key_interest(session: &Session, handle: i64, mask: i32) -> Result<(), BdjError> {
    let nav = session.navigator(handle)?;
    let mut nav = nav.lock().expect("navigator lock poisoned");
    nav.set_key_interest(mask);
    Ok(())
}