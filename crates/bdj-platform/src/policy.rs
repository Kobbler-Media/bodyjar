//! What an application may do, given the player profile, its signature and its permission file.
//!
//! Covers hidden packages, the network and storage. Without a policy everything is allowed.

use std::sync::Arc;

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::permissions::{DiscPolicy, PERMISSION_LOGGER};
use crate::session::{CtxRecord, Session};
use crate::signing::SignatureStatus;

/// The profile generation in PSR31: 2 when the bit for profile 2.0 is set, otherwise 1.
/// This is libbluray's test, which also gives 1 for UHD. A disc's index tells UHD apart.
pub fn profile_family_from_psr31(psr31: i32) -> u16 {
    let code = ((psr31 >> 16) & 0xff) as u16;
    if code & 0x02 != 0 {
        2
    } else {
        1
    }
}

impl DiscPolicy {
    /// Works out the policy of one application. Network access needs a valid signature.
    /// Persistent storage needs profile 2.0 or later.
    pub fn derive(profile_family: u16, status: SignatureStatus, prf: &[String]) -> Self {
        DiscPolicy {
            gated: gated_vocabulary(profile_family),
            require_valid_signature: true,
            profile_family,
            network_available: status == SignatureStatus::Valid,
            local_store: true,
            persistent_store: profile_family >= 2,
            hidden_packages: hidden_packages(profile_family),
            requested: prf.to_vec(),
        }
    }
}

/// The permissions that are checked, the same for every profile.
pub fn gated_vocabulary(_profile_family: u16) -> Vec<String> {
    vec![
        crate::permissions::SELECT_PERMISSION.to_string(),
        crate::permissions::SERVICE_CONTEXT_PERMISSION.to_string(),
        crate::permissions::MEDIA_SELECT_PERMISSION.to_string(),
        crate::permissions::APPS_CONTROL_PERMISSION.to_string(),
    ]
}

/// The packages a profile must not see, in dotted form. Only UHD players have `org.blurayx.uhd`.
pub fn hidden_packages(profile_family: u16) -> Vec<String> {
    if profile_family >= 3 {
        Vec::new()
    } else {
        vec!["org.blurayx.uhd".to_string()]
    }
}

pub fn network_denial_message(member: &str) -> String {
    format!("bdj network denied: {member}")
}

pub fn storage_denial_message(root: &str) -> String {
    format!("bdj storage denied: {root}")
}

pub fn package_denial_message(pkg: &str) -> String {
    format!("bdj package denied: {pkg}")
}

fn ident(rec: &CtxRecord) -> String {
    format!("{} {}", rec.group_name, rec.xlet_class)
}

/// The hidden package that a class (named with slashes) is in, if any.
pub fn hidden_match(policy: &DiscPolicy, internal: &str) -> Option<String> {
    for pkg in &policy.hidden_packages {
        let prefix = pkg.replace('.', "/");
        if internal == prefix || internal.starts_with(&format!("{prefix}/")) {
            return Some(pkg.clone());
        }
    }
    None
}

/// Fails with a `SecurityException` when a class is in a hidden package.
pub fn check_visibility(
    session: &Session,
    rec: &CtxRecord,
    internal: &str,
) -> Result<(), JavaFault> {
    let denied = match session.disc_policy() {
        None => None,
        Some(policy) => hidden_match(&policy, internal),
    };
    let pkg = match internal.rfind('/') {
        Some(i) => internal[..i].replace('/', "."),
        None => internal.to_string(),
    };
    match denied {
        None => {
            session.log(
                "info",
                PERMISSION_LOGGER,
                &format!("package exposed: {pkg} ({})", ident(rec)),
            );
            Ok(())
        }
        Some(hidden) => {
            session.log(
                "warn",
                PERMISSION_LOGGER,
                &format!("package denied: {hidden} ({})", ident(rec)),
            );
            Err(JavaFault::SecurityException {
                what: package_denial_message(&hidden),
            })
        }
    }
}

/// Fails with a `SecurityException` when the application may not use the network.
pub fn check_net(session: &Session, member: &str) -> Result<(), JavaFault> {
    let allowed = match session.disc_policy() {
        None => true,
        Some(policy) => policy.network_available,
    };
    if allowed {
        session.log(
            "info",
            PERMISSION_LOGGER,
            &format!("network gate allowed: {member}"),
        );
        Ok(())
    } else {
        session.log(
            "warn",
            PERMISSION_LOGGER,
            &format!("network gate denied: {member}"),
        );
        Err(JavaFault::SecurityException {
            what: network_denial_message(member),
        })
    }
}

/// Fails with a `SecurityException` when the application may not use a storage root.
pub fn check_storage_root(session: &Session, root: &str) -> Result<(), JavaFault> {
    let available = match session.disc_policy() {
        None => true,
        Some(policy) => {
            if root == crate::bluray::vfs::PERSISTENT_ROOT {
                policy.persistent_store
            } else {
                policy.local_store
            }
        }
    };
    if available {
        session.log(
            "info",
            PERMISSION_LOGGER,
            &format!("storage gate allowed: {root}"),
        );
        Ok(())
    } else {
        session.log(
            "warn",
            PERMISSION_LOGGER,
            &format!("storage gate denied: {root}"),
        );
        Err(JavaFault::SecurityException {
            what: storage_denial_message(root),
        })
    }
}

const CONNECTOR: &str = "javax/microedition/io/Connector";

/// The `Connector` methods that need network access, by name and descriptor.
pub const GATED_CONNECTOR_MEMBERS: &[(&str, &str)] = &[
    (
        "open",
        "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
    ),
    (
        "open",
        "(Ljava/lang/String;I)Ljavax/microedition/io/Connection;",
    ),
    (
        "open",
        "(Ljava/lang/String;IZ)Ljavax/microedition/io/Connection;",
    ),
    (
        "openDataInputStream",
        "(Ljava/lang/String;)Ljava/io/DataInputStream;",
    ),
    (
        "openDataOutputStream",
        "(Ljava/lang/String;)Ljava/io/DataOutputStream;",
    ),
    ("openInputStream", "(Ljava/lang/String;)Ljava/io/InputStream;"),
    ("openOutputStream", "(Ljava/lang/String;)Ljava/io/OutputStream;"),
];

/// There is no network, so a permitted call still fails like the other stubs.
fn gated_connector_call(
    net_member: String,
    fault_member: String,
) -> impl Fn(&[Value], &mut NativeCtx<'_>, &Session) -> Result<Option<Value>, JavaFault>
+ Send
+ Sync {
    move |_args, ctx, s| {
        check_net(s, &net_member)?;
        let spec = crate::stubs::specs()
            .into_iter()
            .find(|sp| sp.name == CONNECTOR)
            .expect("Connector in the tier");
        // Thrown as a Java object, like the bytecode stubs do, so that applications can catch it.
        let msg = spec.fault_message(&fault_member);
        match ctx.machine().materialize_throwable(
            crate::stubs::UNSUPPORTED_OPERATION,
            Some(&msg),
        ) {
            Value::Ref(obj) if !obj.is_null() => {
                Err(bdj_corelib::raise::thrown(crate::stubs::UNSUPPORTED_OPERATION, obj))
            }
            // The class library may be missing.
            _ => Err(JavaFault::UnsupportedOperation { what: msg }),
        }
    }
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        for (name, desc) in GATED_CONNECTOR_MEMBERS {
            let s = Arc::clone(&s);
            let name = *name;
            let desc = *desc;
            let body = gated_connector_call(
                format!("{CONNECTOR}.{name}{desc}"),
                format!("{name}{desc}"),
            );
            reg.register(CONNECTOR, name, desc, move |args, ctx| {
                body(args, ctx, &s)
            });
        }
    });
}

