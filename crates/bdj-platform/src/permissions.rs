//! Permissions: what an application asks for in its `xlet.prf`, and the policy that decides.
//!
//! A request never grants anything by itself. Without a policy everything is allowed.


use bdj_vm::JavaFault;
#[allow(unused_imports)]
use bdj_vm::Vfs as _;

use crate::session::{BdjError, CtxRecord, Session};
use crate::signing::SignatureStatus;

pub const PERMISSION_LOGGER: &str = "org.bodyjar.permissions";

/// The permission classes of the platform, and the exception for a refusal by HAVi.
pub const PERMISSION_VOCAB: [&str; 11] = [
    "javax/tv/service/ReadPermission",
    "javax/tv/service/selection/SelectPermission",
    "javax/tv/service/selection/ServiceContextPermission",
    "javax/tv/media/MediaSelectPermission",
    "com/aacsla/bluray/online/EnablePermission",
    "org/bluray/vfs/VFSPermission",
    "org/dvb/application/AppsControlPermission",
    "org/dvb/media/DripFeedPermission",
    "org/dvb/io/persistent/FileAccessPermissions",
    "org/dvb/user/UserPreferencePermission",
    "org/havi/ui/HPermissionDeniedException",
];

#[derive(Clone, Debug)]
pub struct DiscPolicy {
    /// The permission classes, as internal names, that an application must have requested.
    pub gated: Vec<String>,
    /// Whether a gated permission also needs a valid signature.
    pub require_valid_signature: bool,
    /// The player profile the policy is for: 1 for profiles 1.0 and 1.1, 2 for 2.0 and 3D, 3 for
    /// UHD.
    pub profile_family: u16,
    pub network_available: bool,
    /// Whether `/LOCAL` may be used.
    pub local_store: bool,
    /// Whether `/PERSISTENT` may be used.
    pub persistent_store: bool,
    /// The packages applications may not see, with dots.
    pub hidden_packages: Vec<String>,
    /// What the application requested when the policy was made; only for logging.
    pub requested: Vec<String>,
}

impl DiscPolicy {
    pub fn permissive() -> Self {
        DiscPolicy {
            gated: Vec::new(),
            require_valid_signature: false,
            profile_family: 0,
            network_available: true,
            local_store: true,
            persistent_store: true,
            hidden_packages: Vec::new(),
            requested: Vec::new(),
        }
    }

    pub fn gates(&self, permission: &str) -> bool {
        self.gated.iter().any(|g| g == permission)
    }

    pub fn permits(
        &self,
        permission: &str,
        status: SignatureStatus,
        prf: &[String],
    ) -> bool {
        if !self.gates(permission) {
            return true;
        }
        if self.require_valid_signature && status != SignatureStatus::Valid {
            return false;
        }
        prf.iter().any(|p| p == permission)
    }
}

/// The message of the `SecurityException` for a refusal.
pub fn denial_message(permission: &str) -> String {
    format!("bdj permission denied: {permission}")
}

/// Checks a permission for an application and logs the outcome; a refusal is a `SecurityException`.
pub fn check_permission(
    session: &Session,
    rec: &CtxRecord,
    permission: &str,
) -> Result<(), JavaFault> {
    let allowed = match session.disc_policy() {
        None => true,
        Some(policy) => policy.permits(permission, rec.signature, &rec.prf),
    };
    let ident = format!("{} {}", rec.group_name, rec.xlet_class);
    if allowed {
        session.log(
            "info",
            PERMISSION_LOGGER,
            &format!("permission granted: {permission} ({ident})"),
        );
        Ok(())
    } else {
        session.log(
            "warn",
            PERMISSION_LOGGER,
            &format!("permission denied: {permission} ({ident})"),
        );
        Err(JavaFault::SecurityException {
            what: denial_message(permission),
        })
    }
}

pub const PRF_FILE_NAME: &str = "xlet.prf";

pub const MAX_PRF_BYTES: usize = 4096;
/// The most names a request file may hold.
pub const MAX_PRF_LINES: usize = 64;
/// The longest name accepted, in characters.
pub const MAX_PRF_NAME: usize = 256;

#[derive(Clone, Debug)]
pub struct PrfError {
    /// The line, counted from 1; 0 for the file as a whole.
    pub line: usize,
    pub what: String,
}

impl std::fmt::Display for PrfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed permission request file, line {}: {}", self.line, self.what)
    }
}

impl std::error::Error for PrfError {}

/// The internal form of a class name; `None` when it is not one.
fn normalise_name(line: &str) -> Option<String> {
    let first = line.chars().next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !line
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '$' | '_' | '/'))
    {
        return None;
    }
    if line.starts_with('.')
        || line.ends_with('.')
        || line.starts_with('/')
        || line.ends_with('/')
        || line.contains("..")
        || line.contains("//")
    {
        return None;
    }
    Some(line.replace('.', "/"))
}

/// Reads a request file: UTF-8 with one class name on a line, dotted or with slashes. Blank lines
/// and lines that start with `#` are skipped. Returns internal names without duplicates.
pub fn parse_prf(bytes: &[u8]) -> Result<Vec<String>, PrfError> {
    if bytes.len() > MAX_PRF_BYTES {
        return Err(PrfError {
            line: 0,
            what: format!("file exceeds {MAX_PRF_BYTES} bytes"),
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|e| PrfError {
        line: 0,
        what: format!("not valid UTF-8 ({e})"),
    })?;
    let mut out: Vec<String> = Vec::new();
    let mut content_lines = 0usize;
    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        content_lines += 1;
        if content_lines > MAX_PRF_LINES {
            return Err(PrfError {
                line: i + 1,
                what: format!("more than {MAX_PRF_LINES} content lines"),
            });
        }
        let name = normalise_name(line).ok_or_else(|| PrfError {
            line: i + 1,
            what: format!("not a permission class name: {line:?}"),
        })?;
        if name.len() > MAX_PRF_NAME {
            return Err(PrfError {
                line: i + 1,
                what: format!("name exceeds {MAX_PRF_NAME} characters"),
            });
        }
        if !out.contains(&name) {
            out.push(name);
        }
    }
    Ok(out)
}

pub fn prf_path(home: &str) -> String {
    let home = home.trim_end_matches('/');
    if home.is_empty() {
        format!("/{PRF_FILE_NAME}")
    } else {
        format!("{home}/{PRF_FILE_NAME}")
    }
}

/// Reads an application's request file; a missing one requests nothing, a malformed one is an
/// error.
pub fn load_prf(session: &Session, home: &str) -> Result<Vec<String>, BdjError> {
    let Some(vfs) = session.platform_vfs() else {
        return Ok(Vec::new());
    };
    let path = prf_path(home);
    match vfs.read_file(&path) {
        Ok(bytes) => parse_prf(bytes.as_slice()).map_err(|e| BdjError::Java(format!("prf: {e}"))),
        Err(bdj_vm::vfs::VfsError::NotFound) => Ok(Vec::new()),
        Err(e) => Err(BdjError::Java(format!("prf: {path}: {e}"))),
    }
}

pub const READ_PERMISSION: &str = "javax/tv/service/ReadPermission";
pub const SELECT_PERMISSION: &str = "javax/tv/service/selection/SelectPermission";
pub const SERVICE_CONTEXT_PERMISSION: &str =
    "javax/tv/service/selection/ServiceContextPermission";
pub const MEDIA_SELECT_PERMISSION: &str = "javax/tv/media/MediaSelectPermission";
pub const VFS_PERMISSION: &str = "org/bluray/vfs/VFSPermission";
pub const APPS_CONTROL_PERMISSION: &str = "org/dvb/application/AppsControlPermission";
pub const DRIP_FEED_PERMISSION: &str = "org/dvb/media/DripFeedPermission";
pub const USER_PREFERENCE_PERMISSION: &str = "org/dvb/user/UserPreferencePermission";
pub const H_PERMISSION_DENIED_EXCEPTION: &str = "org/havi/ui/HPermissionDeniedException";
