//! `org.bodyjar.media.Transport`: the disc's playback as the Java players drive it.

use std::sync::{Arc, Mutex};

use bdj_disc::bdmv::Bdmv;
use bdj_disc::mpls::MplsPlaylist;
use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::objects::heap_fault;
use bdj_vm::{JavaFault, Machine, Value};

use super::facts::files;
use super::sounds;
use crate::natutil::{int_arg, long_arg, ref_arg};
use crate::navigator::{Navigator, Reg};
use crate::playback::drain_emissions;
use crate::session::Session;
use crate::table::Ret;

const CLASS: &str = "org/bodyjar/media/Transport";
const SOUNDS: &str = "BDMV/AUXDATA/sound.bdmv";
/// `Navigator::select_rate`'s "playback starts" mode.
const START: i32 = 1;
const CHANGE: i32 = 0;

type Nav = Arc<Mutex<dyn Navigator + Send>>;

pub fn nav(session: &Session) -> Option<Nav> {
    session.navigator(session.primary_nav()?).ok()
}

/// Ask the navigator for something, then tell the players what it did.
fn with<T>(c: &mut NativeCtx<'_>, s: &Session, ask: impl FnOnce(&mut dyn Navigator) -> T) -> Option<T> {
    let nav = nav(s)?;
    let answer = ask(&mut *nav.lock().unwrap_or_else(|e| e.into_inner()));
    drain_emissions(c.machine(), s, &nav);
    Some(answer)
}

fn truth(answer: Option<bool>) -> Ret {
    Ok(Some(Value::Int(answer.unwrap_or(false).into())))
}

fn numbers_of(list: &MplsPlaylist) -> Vec<i64> {
    let ms = |ticks: u64| (ticks / 45) as i64;
    let mut starts = Vec::with_capacity(list.play_items.len());
    let mut end = 0u64;
    for item in &list.play_items {
        starts.push(end);
        end += u64::from(item.duration());
    }
    let angles = list.play_items.iter().map(|i| i.angle_count).max().unwrap_or(1).max(1);
    let mut numbers = vec![ms(end), list.play_items.len() as i64, i64::from(angles)];
    for mark in &list.marks {
        let item = usize::from(mark.play_item_ref);
        let at = list.play_items.get(item).map_or(end, |i| starts[item] + u64::from(mark.time.saturating_sub(i.in_time)));
        numbers.extend([i64::from(mark.mark_type), ms(at)]);
    }
    numbers
}

fn describe(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let id = int_arg(a, 0);
    let known = with(c, s, |n| n.playlist_info(id)).filter(|info| info.playlist == id);
    let Some(known) = known else { return Ok(Some(Value::Ref(JRef::NULL))) };
    let list = files(c).and_then(|f| Bdmv::new(&f).mpls(&format!("{id:05}")).ok());
    let numbers = list.map_or_else(|| vec![0, i64::from(known.clip_count), 0], |l| numbers_of(&l));
    let machine = c.machine();
    let class = machine.class_id("[J");
    let array = objmodel::alloc_prim_array(machine.memory_mut(), class, numbers.len() as i32).map_err(heap_fault)?;
    machine.set_prim_words(array, 0, &numbers)?;
    Ok(Some(Value::Ref(array)))
}

fn select(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (list, item, mark, time) = (int_arg(a, 0), int_arg(a, 1), int_arg(a, 2), long_arg(a, 3));
    truth(with(c, s, |n| n.select_playlist(list, item, mark, time)))
}

/// Selecting a playlist only cues it.
fn play(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    with(c, s, |n| n.select_rate(1.0, START));
    Ok(None)
}

fn close(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    with(c, s, |n| n.select_playlist(-1, -1, -1, -1));
    Ok(None)
}

fn time(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    Ok(Some(Value::Long(with(c, s, |n| n.tell_time()).unwrap_or(0))))
}

fn seek(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (item, mark, time) = (int_arg(a, 0), int_arg(a, 1), long_arg(a, 2));
    with(c, s, |n| n.seek(item, mark, time));
    Ok(None)
}

fn rate(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let Some(Value::Float(rate)) = a.first() else { return truth(None) };
    truth(with(c, s, |n| n.select_rate(*rate, CHANGE)))
}

fn angle(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    truth(with(c, s, |n| n.select_angle(int_arg(a, 0))))
}

fn masked_operations(_: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    Ok(Some(Value::Long(with(c, s, |n| n.get_uo_mask()).unwrap_or(0) as i64)))
}

fn sound(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    truth(with(c, s, |n| n.sound_effect(int_arg(a, 0))))
}

fn sound_length(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let file = c.get_vfs().and_then(|v| v.read_file(SOUNDS).ok()).unwrap_or_default();
    let length = u8::try_from(int_arg(a, 0)).map_or(0, |id| sounds::length(&file, id));
    Ok(Some(Value::Int(length)))
}

fn register_value(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    Ok(Some(Value::Int(with(c, s, |n| n.read_reg(Reg::Psr, int_arg(a, 0))).unwrap_or(0))))
}

fn set_register(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    with(c, s, |n| n.write_reg(Reg::Psr, int_arg(a, 0), int_arg(a, 1), int_arg(a, 2) as u32));
    Ok(None)
}

fn show_video(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let words = c.machine().prim_words(ref_arg(a, 0), 0, 8)?;
    let part = |at: usize| std::array::from_fn(|i| f32::from_bits(words[at + i] as u32));
    let (source, destination) = (part(0), part(4));
    with(c, s, |n| n.show_video(source, destination));
    Ok(None)
}

fn hold(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    s.register_player(c.machine(), ref_arg(a, 0));
    Ok(None)
}

fn release(a: &[Value], _: &mut NativeCtx<'_>, s: &Session) -> Ret {
    s.unregister_player(ref_arg(a, 0));
    Ok(None)
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    type Body = fn(&[Value], &mut NativeCtx<'_>, &Session) -> Result<Option<Value>, JavaFault>;
    let natives: [(&str, &str, Body); 16] = [
        ("describe", "(I)[J", describe),
        ("select", "(IIIJ)Z", select),
        ("play", "()V", play),
        ("close", "()V", close),
        ("time", "()J", time),
        ("seek", "(IIJ)V", seek),
        ("rate", "(F)Z", rate),
        ("angle", "(I)Z", angle),
        ("maskedOperations", "()J", masked_operations),
        ("sound", "(I)Z", sound),
        ("soundLength", "(I)I", sound_length),
        ("register", "(I)I", register_value),
        ("setRegister", "(III)V", set_register),
        ("showVideo", "([F)V", show_video),
        ("hold", "(Ljavax/media/Player;)V", hold),
        ("release", "(Ljavax/media/Player;)V", release),
    ];
    machine.with_natives(|r| {
        for (name, desc, body) in natives {
            let s = Arc::clone(session);
            r.register(CLASS, name, desc, move |args, ctx| body(args, ctx, &s));
        }
    });
}
