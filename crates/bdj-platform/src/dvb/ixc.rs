//! `org.dvb.io.ixc.IxcRegistry`.
//!
//! Applications share one VM and heap here. `lookup` returns the bound object itself to an
//! application of the same class loader, and a proxy to any other.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::list;
use crate::bean::{illegal, non_null, text_of, throw};
use crate::natutil::{self, jf, ref_arg};
use crate::session::Session;
use crate::table::{m, nop, stat, ClassDef, Ret};
use crate::app::context;

const REMOTE_CALL: &str = "org/bodyjar/RemoteCall";
const LEND: &str = "(Ljava/rmi/Remote;)Ljava/rmi/Remote;";
const NOT_BOUND: &str = "java/rmi/NotBoundException";
const ALREADY_BOUND: &str = "java/rmi/AlreadyBoundException";

pub static CLASSES: [ClassDef; 1] = [
    ClassDef::class("org/dvb/io/ixc/IxcRegistry", "java/lang/Object").methods(&[
        m("<init>", "()V", nop),
        stat("lookup", "(Ljavax/tv/xlet/XletContext;Ljava/lang/String;)Ljava/rmi/Remote;", lookup),
        stat("bind", BIND, |a, c, s| bind(a, c, s, false)),
        stat("rebind", BIND, |a, c, s| bind(a, c, s, true)),
        stat("unbind", "(Ljavax/tv/xlet/XletContext;Ljava/lang/String;)V", |a, c, s| {
            let key = own_key(a, c)?;
            match s.exchange().take(&key) {
                Some(old) => {
                    s.release(old);
                    Ok(None)
                }
                None => throw(c, NOT_BOUND),
            }
        }),
        stat("list", "(Ljavax/tv/xlet/XletContext;)[Ljava/lang/String;", |_, c, s| {
            drop_ended(c, s);
            let mut names = Vec::new();
            for key in s.exchange().keys() {
                names.push(c.new_string(&key)?);
            }
            Ok(Some(Value::Ref(list::new_array(c.machine(), "java/lang/String", &names)?)))
        }),
        stat("unbindAll", "(Ljavax/tv/xlet/XletContext;)V", |a, _, s| {
            forget_context(s, non_null(a, 0)?);
            Ok(None)
        }),
        stat("shutdown", "()V", |_, _, s| {
            s.exchange().drop_where(s, |_| true);
            Ok(None)
        }),
    ]),
];

const BIND: &str = "(Ljavax/tv/xlet/XletContext;Ljava/lang/String;Ljava/rmi/Remote;)V";

struct Bound {
    object: JRef,
    owner: JRef,
}

/// A session's bound objects, by `/organisation/application/name`.
#[derive(Default)]
pub struct Exchange(Mutex<BTreeMap<String, Bound>>);

impl Exchange {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Bound>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn get(&self, key: &str) -> Option<JRef> {
        self.lock().get(key).map(|b| b.object)
    }

    fn take(&self, key: &str) -> Option<JRef> {
        self.lock().remove(key).map(|b| b.object)
    }

    fn keys(&self) -> Vec<String> {
        self.lock().keys().cloned().collect()
    }

    fn drop_where(&self, s: &Session, gone: impl Fn(&Bound) -> bool) {
        let mut released = Vec::new();
        self.lock().retain(|_, b| {
            let keep = !gone(b);
            if !keep {
                released.push(b.object);
            }
            keep
        });
        for r in released {
            s.release(r);
        }
    }
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    machine.with_natives(move |reg| {
        reg.register(REMOTE_CALL, "ended", "(Ljava/rmi/Remote;)Z", move |a, c| {
            let target = non_null(a, 0)?;
            let ended = match app_of(c.machine(), &session, target)? {
                Some(app) => context::has_ended(c.machine(), &session, app),
                None => true,
            };
            Ok(Some(Value::Int(ended.into())))
        });
    });
}

/// The application whose class loader, or one below it, defined the object's class. `None` once its
/// context is gone.
fn app_of(machine: &mut Machine, s: &Session, object: JRef) -> Result<Option<JRef>, JavaFault> {
    let mut scope = machine.runtime_class(object)?.scope;
    while scope != ScopeId::ROOT {
        if let Some(app) = s.context_by_scope(scope) {
            return Ok(Some(app));
        }
        let Some(parent) = machine.scope_parent(scope) else { break };
        scope = parent;
    }
    Ok(None)
}

/// Drops the names of applications that ended without their context being released yet.
fn drop_ended(c: &mut NativeCtx<'_>, s: &Session) {
    let owners: HashSet<JRef> = s.exchange().lock().values().map(|b| b.owner).collect();
    for owner in owners {
        if context::has_ended(c.machine(), s, owner) {
            forget_context(s, owner);
        }
    }
}

pub fn forget_context(s: &Session, owner: JRef) {
    s.exchange().drop_where(s, |b| b.owner == owner);
}

fn property(c: &mut NativeCtx<'_>, xlet: JRef, name: &str) -> Result<String, JavaFault> {
    let name = c.new_string(name)?;
    let desc = "(Ljava/lang/String;)Ljava/lang/Object;";
    match c.call_method(xlet, "getXletProperty", desc, &[Value::Ref(name)])? {
        Value::Ref(r) => text_of(c, r),
        _ => Err(illegal("no application identity")),
    }
}

/// The key of a name in the calling application's own space.
fn own_key(a: &[Value], c: &mut NativeCtx<'_>) -> Result<String, JavaFault> {
    let xlet = non_null(a, 0)?;
    non_null(a, 1)?;
    let name = natutil::string_arg(c.machine(), a.get(1))?.unwrap_or_default();
    let (org, app) = (property(c, xlet, "dvb.org.id")?, property(c, xlet, "dvb.app.id")?);
    Ok(format!("/{org}/{app}/{name}"))
}

/// The normal form of a `/organisation/application/name` path with hexadecimal ids.
fn parse(path: &str) -> Option<String> {
    let mut parts = path.strip_prefix('/')?.splitn(3, '/');
    let mut id = || {
        let v = i32::from_str_radix(parts.next()?, 16).ok()?;
        Some(format!("{v:x}"))
    };
    let (org, app) = (id()?, id()?);
    Some(format!("/{org}/{app}/{}", parts.next()?))
}

fn lookup(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    non_null(a, 1)?;
    let path = natutil::string_arg(c.machine(), a.get(1))?.unwrap_or_default();
    let key = parse(&path).ok_or_else(|| illegal("not an /organisation/application/name path"))?;
    drop_ended(c, s);
    match s.exchange().get(&key) {
        Some(o) => c.machine().invoke_static(REMOTE_CALL, "lend", LEND, &[Value::Ref(o)]).map_err(jf),
        None => throw(c, NOT_BOUND),
    }
}

fn bind(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, replace: bool) -> Ret {
    let object = non_null(a, 2)?;
    let key = own_key(a, c)?;
    // The name disappears with the application that is running, whatever context it passed.
    let owner = context::current(c.machine(), s).unwrap_or_else(|| ref_arg(a, 0));
    drop_ended(c, s);
    s.retain_checked(c.machine(), object)?;
    let displaced = {
        let mut all = s.exchange().lock();
        if all.contains_key(&key) && !replace {
            Some(object)
        } else {
            all.insert(key, Bound { object, owner }).map(|b| b.object)
        }
    };
    if let Some(old) = displaced {
        s.release(old);
        if !replace {
            return throw(c, ALREADY_BOUND);
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn paths_need_two_hexadecimal_ids_and_a_name() {
        for (path, want) in [
            ("/1/2/x", Some("/1/2/x")),
            ("/7FFF000A/00a/deep/name", Some("/7fff000a/a/deep/name")),
            ("/1/2/", Some("/1/2/")),
            ("1/2/x", None),
            ("/1/2", None),
            ("//2/x", None),
            ("/1//x", None),
            ("/zz/2/x", None),
            ("", None),
        ] {
            assert_eq!(parse(path).as_deref(), want, "{path:?}");
        }
    }
}
