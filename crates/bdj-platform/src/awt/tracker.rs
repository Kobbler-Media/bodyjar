//! `java.awt.MediaTracker`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::gui::pixels::Pixels;
use crate::gui::GuiState;
use crate::natutil::{fget_ref, fset, int_arg, long_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, ClassDef, Ret};

use super::{image, list};

const LOADING: i32 = 1;
const ERRORED: i32 = 4;
const COMPLETE: i32 = 8;

pub static CLASSES: [ClassDef; 1] = [ClassDef::class("java/awt/MediaTracker", "java/lang/Object")
    .implements(&["java/io/Serializable"])
    .fields(&[
        int("LOADING", LOADING),
        int("ABORTED", 2),
        int("ERRORED", ERRORED),
        int("COMPLETE", COMPLETE),
        field("images", "[Ljava/lang/Object;"),
        field("ids", "[I"),
    ])
    .methods(&[
        m("<init>", "(Ljava/awt/Component;)V", |a, c, _| {
            store(c, recv(a, "MediaTracker.<init>")?, &[])?;
            Ok(None)
        }),
        m("addImage", "(Ljava/awt/Image;I)V", add),
        m("addImage", "(Ljava/awt/Image;III)V", add),
        m("removeImage", "(Ljava/awt/Image;)V", |a, c, _| remove(a, c, None)),
        m("removeImage", "(Ljava/awt/Image;I)V", |a, c, _| remove(a, c, Some(int_arg(a, 2)))),
        m("removeImage", "(Ljava/awt/Image;III)V", |a, c, _| remove(a, c, Some(int_arg(a, 2)))),
        m("checkAll", "()Z", |a, c, s| check(a, c, s, None, false)),
        m("checkAll", "(Z)Z", |a, c, s| check(a, c, s, None, int_arg(a, 1) != 0)),
        m("checkID", "(I)Z", |a, c, s| check(a, c, s, Some(int_arg(a, 1)), false)),
        m("checkID", "(IZ)Z", |a, c, s| check(a, c, s, Some(int_arg(a, 1)), int_arg(a, 2) != 0)),
        m("waitForAll", "()V", |a, c, s| {
            wait(a, c, s, None, None)?;
            Ok(None)
        }),
        m("waitForAll", "(J)Z", |a, c, s| wait(a, c, s, None, Some(long_arg(a, 1)))),
        m("waitForID", "(I)V", |a, c, s| {
            wait(a, c, s, Some(int_arg(a, 1)), None)?;
            Ok(None)
        }),
        m("waitForID", "(IJ)Z", |a, c, s| wait(a, c, s, Some(int_arg(a, 1)), Some(long_arg(a, 2)))),
        m("statusAll", "(Z)I", |a, c, s| status(a, c, s, None, int_arg(a, 1) != 0)),
        m("statusID", "(IZ)I", |a, c, s| status(a, c, s, Some(int_arg(a, 1)), int_arg(a, 2) != 0)),
        m("isErrorAny", "()Z", |a, c, s| {
            let bad = selected(a, c, s, None)?.iter().any(|(_, p)| p.failed());
            Ok(Some(Value::Int(bad as i32)))
        }),
        m("isErrorID", "(I)Z", |a, c, s| {
            let bad = selected(a, c, s, Some(int_arg(a, 1)))?.iter().any(|(_, p)| p.failed());
            Ok(Some(Value::Int(bad as i32)))
        }),
        m("getErrorsAny", "()[Ljava/lang/Object;", |a, c, s| errors(a, c, s, None)),
        m("getErrorsID", "(I)[Ljava/lang/Object;", |a, c, s| errors(a, c, s, Some(int_arg(a, 1)))),
    ])];

fn entries(c: &mut NativeCtx<'_>, this: JRef) -> Result<Vec<(JRef, i32)>, JavaFault> {
    let images = list::items(c.machine(), this, "images");
    let ids = fget_ref(c.machine(), this, "ids")?;
    let ids = list::read_ints(c.machine(), ids, 0, images.len() as i32)?;
    Ok(images.into_iter().zip(ids).collect())
}

fn store(c: &mut NativeCtx<'_>, this: JRef, e: &[(JRef, i32)]) -> Result<(), JavaFault> {
    let images: Vec<JRef> = e.iter().map(|e| e.0).collect();
    let ids: Vec<i32> = e.iter().map(|e| e.1).collect();
    let ids = list::new_int_array(c.machine(), &ids)?;
    fset(c.machine(), this, "ids", "[I", Value::Ref(ids))?;
    list::set(c.machine(), this, "images", &images)
}

fn add(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "MediaTracker.addImage")?;
    let mut e = entries(c, this)?;
    if !ref_arg(a, 1).is_null() {
        e.push((ref_arg(a, 1), int_arg(a, 2)));
    }
    // Lower ids load first.
    e.sort_by_key(|e| e.1);
    store(c, this, &e)?;
    Ok(None)
}

fn remove(a: &[Value], c: &mut NativeCtx<'_>, id: Option<i32>) -> Ret {
    let this = recv(a, "MediaTracker.removeImage")?;
    let mut e = entries(c, this)?;
    e.retain(|e| e.0 != ref_arg(a, 1) || id.is_some_and(|id| id != e.1));
    store(c, this, &e)?;
    Ok(None)
}

type Tracked = Vec<(JRef, Arc<Pixels>)>;

fn selected(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    id: Option<i32>,
) -> Result<Tracked, JavaFault> {
    let mut out = Vec::new();
    for (img, i) in entries(c, recv(a, "MediaTracker")?)? {
        if id.is_none_or(|id| id == i) {
            if let Some(p) = image::pixels(c.machine(), s, img)? {
                out.push((img, p));
            }
        }
    }
    Ok(out)
}

fn load(s: &Session, tracked: &Tracked) {
    let decoder = GuiState::lock(s).decoder();
    for (_, p) in tracked {
        decoder.request(p);
    }
}

fn check(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, id: Option<i32>, start: bool) -> Ret {
    let tracked = selected(a, c, s, id)?;
    if start {
        load(s, &tracked);
    }
    Ok(Some(Value::Int(tracked.iter().all(|(_, p)| p.settled()) as i32)))
}

fn wait(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    id: Option<i32>,
    timeout_ms: Option<i64>,
) -> Ret {
    let tracked = selected(a, c, s, id)?;
    load(s, &tracked);
    let deadline = timeout_ms.filter(|t| *t > 0).map(|t| Instant::now() + Duration::from_millis(t as u64));
    let decoder = GuiState::lock(s).decoder();
    for (_, p) in &tracked {
        if !p.wait(c.machine(), &decoder, deadline) {
            return Ok(Some(Value::Int(0)));
        }
    }
    Ok(Some(Value::Int(tracked.iter().all(|(_, p)| !p.failed()) as i32)))
}

fn status(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, id: Option<i32>, start: bool) -> Ret {
    let tracked = selected(a, c, s, id)?;
    if start {
        load(s, &tracked);
    }
    let flags = tracked.iter().fold(0, |f, (_, p)| {
        f | match (p.failed(), p.settled()) {
            (true, _) => ERRORED,
            (_, true) => COMPLETE,
            _ => LOADING,
        }
    });
    Ok(Some(Value::Int(flags)))
}

fn errors(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, id: Option<i32>) -> Ret {
    let bad: Vec<JRef> =
        selected(a, c, s, id)?.into_iter().filter(|(_, p)| p.failed()).map(|(i, _)| i).collect();
    if bad.is_empty() {
        return Ok(Some(Value::Ref(JRef::NULL)));
    }
    Ok(Some(Value::Ref(list::new_array(c.machine(), "java/lang/Object", &bad)?)))
}
