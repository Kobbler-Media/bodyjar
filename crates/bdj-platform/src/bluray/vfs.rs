//! The filesystem applications see: a writable overlay over the read-only disc, merged.
//! Also `org.bluray.vfs.VirtualFileSystem`, which reaches both sides.

use std::sync::Arc;

use bdj_corelib::emitter::{
    ClassBuilder, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC,
};
use bdj_vm::native::NativeCtx;
use bdj_vm::vfs::{MemoryVfs, Vfs, VfsError};
use bdj_vm::mem::JRef;
use bdj_vm::{Machine, JavaFault, Value};

use bdj_disc::JarFile;

use crate::bluray::nav;
use crate::bluray::storedjar::StoredJars;
use crate::discvfs::{map_disc_err, DiscVfs};
use crate::session::Session;
use crate::natutil;

/// The root of the local store, which lasts as long as the session.
pub const LOCAL_ROOT: &str = "/LOCAL";

pub const PERSISTENT_ROOT: &str = "/PERSISTENT";

/// `org/bluray/vfs/VirtualFileSystem`, a class of bodyjar's own.
pub const VIRTUAL_FILE_SYSTEM: &str = "org/bluray/vfs/VirtualFileSystem";

const OBJECT: &str = "java/lang/Object";

/// A writable overlay over the disc. A written file hides the disc's file of the same path, and
/// listings merge both sides.
pub struct PlatformVfs {
    disc: Arc<dyn Vfs>,
    overlay: MemoryVfs,
    /// What backs [`PERSISTENT_ROOT`] instead of the overlay, if the host
    /// keeps files between sessions. Its paths are relative to that root.
    persistent: Option<Arc<dyn Vfs>>,
    stored_jars: StoredJars,
}

impl PlatformVfs {
    pub fn new(disc: Arc<dyn Vfs>) -> PlatformVfs {
        PlatformVfs {
            disc,
            overlay: MemoryVfs::new(),
            persistent: None,
            stored_jars: StoredJars::default(),
        }
    }

    pub fn with_persistent_store(self, store: Arc<dyn Vfs>) -> PlatformVfs {
        PlatformVfs { persistent: Some(store), ..self }
    }

    pub fn disc(&self) -> &Arc<dyn Vfs> {
        &self.disc
    }

    /// The writable overlay, without the persistent store.
    pub fn overlay(&self) -> &MemoryVfs {
        &self.overlay
    }

    /// The archive in the writable side that a path leads into, and the entry's name.
    fn stored_jar<'p>(&self, path: &'p str) -> Option<(Result<Arc<JarFile>, VfsError>, &'p str)> {
        let (writable, inside) = self.writable(path);
        self.stored_jars.find(writable, inside)
    }

    /// The writable side a path belongs to, and the path there.
    fn writable<'p>(&self, path: &'p str) -> (&dyn Vfs, &'p str) {
        let stored = self.persistent.as_deref().zip(path.strip_prefix(PERSISTENT_ROOT));
        match stored {
            Some((store, rest)) if rest.is_empty() || rest.starts_with('/') => (store, rest),
            _ => (&self.overlay, path),
        }
    }
}

impl Vfs for PlatformVfs {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, VfsError> {
        if let Some((jar, entry)) = self.stored_jar(path) {
            return jar?.read(entry).map_err(map_disc_err);
        }
        let (writable, inside) = self.writable(path);
        match writable.read_file(inside) {
            Err(VfsError::NotFound) => self.disc.read_file(path),
            result => result,
        }
    }

    fn exists(&self, path: &str) -> bool {
        if let Some((jar, entry)) = self.stored_jar(path) {
            return jar.is_ok_and(|jar| DiscVfs::jar_has(&jar, entry));
        }
        let (writable, inside) = self.writable(path);
        writable.exists(inside) || self.disc.exists(path)
    }

    fn is_directory(&self, path: &str) -> bool {
        if let Some((jar, entry)) = self.stored_jar(path) {
            return jar.is_ok_and(|jar| DiscVfs::jar_is_dir(&jar, entry));
        }
        let (writable, inside) = self.writable(path);
        writable.is_directory(inside) || self.disc.is_directory(path)
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, VfsError> {
        if let Some((jar, entry)) = self.stored_jar(dir) {
            let jar = jar?;
            let is_dir = DiscVfs::jar_is_dir(&jar, entry);
            return is_dir.then(|| DiscVfs::jar_children(&jar, entry)).ok_or(VfsError::NotFound);
        }
        let (writable, inside) = self.writable(dir);
        let ovl = writable.list(inside);
        let rom = self.disc.list(dir);
        match (ovl, rom) {
            (Ok(mut o), Ok(r)) => {
                o.extend(r);
                o.sort();
                o.dedup();
                Ok(o)
            }
            (Ok(o), Err(_)) => Ok(o),
            (Err(_), Ok(r)) => Ok(r),
            (Err(e), Err(_)) => Err(e),
        }
    }

    fn write_file(&self, path: &str, data: &[u8]) -> Result<(), VfsError> {
        self.stored_jars.forget();
        let (writable, inside) = self.writable(path);
        writable.write_file(inside, data)
    }

    fn delete(&self, path: &str) -> Result<bool, VfsError> {
        // A file that is only on the disc gives `Ok(false)`, like `java.io.File.delete` on
        // read-only media.
        self.stored_jars.forget();
        let (writable, inside) = self.writable(path);
        writable.delete(inside)
    }
}

/// Join a store-relative `name` to `root`. An empty name, a leading `/` or a `..` is an
/// `IllegalArgumentException`.
pub fn resolve_store_path(root: &str, name: &str) -> Result<String, JavaFault> {
    let bad = || JavaFault::IllegalArgumentException {
        what: format!(
            "{name:?} is not a valid store-relative path (expected a \
             relative name under {root})"
        ),
    };
    if name.is_empty() || name.starts_with('/') {
        return Err(bad());
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in name.split('/') {
        match seg {
            "" | "." => {}
            ".." => return Err(bad()),
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return Err(bad());
    }
    Ok(format!("{root}/{}", parts.join("/")))
}

pub fn virtual_file_system_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL | ACCESS_NATIVE;
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat_static, "getInstance", "()Lorg/bluray/vfs/VirtualFileSystem;");
    b.method(nat, "setVirtualPackage", "(Ljava/lang/String;Z)I");
    b.method(nat, "cacheBdRomFile", "(Ljava/lang/String;Ljava/lang/String;)I");
    b.method(nat, "listBdFiles", "(Ljava/lang/String;Z)[Ljava/lang/String;");
    b.build(VIRTUAL_FILE_SYSTEM, Some(OBJECT), ACCESS_PUBLIC)
}

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(VIRTUAL_FILE_SYSTEM, virtual_file_system_bytes())]
}

/// `None` when the host installed a filesystem of its own; callers then use the machine's.
fn platform_vfs(s: &Session) -> Option<Arc<crate::bluray::vfs::PlatformVfs>> {
    s.platform_vfs()
}

/// Activates a BD-Live virtual package; -1 without a navigator.
fn set_virtual_package(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let path = match natutil::string_arg(_ctx.machine(), args.get(1))? {
        Some(p) => p,
        None => {
            return Err(JavaFault::IllegalArgumentException {
                what: "setVirtualPackage: a path is required".into(),
            })
        }
    };
    let backup = natutil::int_arg(args, 2) != 0;
    let Some(nav) = nav(s) else {
        s.log("error", VIRTUAL_FILE_SYSTEM, "setVirtualPackage: no live navigator");
        return Ok(Some(Value::Int(-1)));
    };
    let code = nav
        .lock()
        .expect("navigator lock poisoned")
        .set_virtual_package(&path, backup);
    Ok(Some(Value::Int(code)))
}

/// Copies a disc file into the overlay: 0 on success, -1 on failure.
fn cache_bd_rom_file(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let rel = natutil::string_arg(ctx.machine(), args.get(1))?;
    let cache = natutil::string_arg(ctx.machine(), args.get(2))?;
    let (Some(rel), Some(cache)) = (rel, cache) else {
        return Ok(Some(Value::Int(-1)));
    };
    if cache.is_empty() {
        return Ok(Some(Value::Int(-1)));
    }
    if let Some(nav) = nav(s) {
        nav.lock().expect("navigator lock poisoned").cache_bd_rom_file(&rel, &cache);
    }
    // A directory needs no copy.
    if rel.is_empty() || rel.ends_with('/') {
        return Ok(Some(Value::Int(0)));
    }
    let disc_path = format!("/{}", rel.trim_start_matches('/'));
    let src = match platform_vfs(s) {
        Some(pv) => pv.disc().read_file(&disc_path),
        None => match ctx.get_vfs() {
            Some(v) => v.read_file(&disc_path),
            None => Err(VfsError::NotFound),
        },
    };
    let data = match src {
        Ok(d) => d,
        Err(e) => {
            s.log(
                "error",
                VIRTUAL_FILE_SYSTEM,
                &format!("cacheBdRomFile({disc_path}): {e}"),
            );
            return Ok(Some(Value::Int(-1)));
        }
    };
    let dst = match platform_vfs(s) {
        Some(pv) => pv.overlay().write_file(&cache, &data),
        None => match ctx.get_vfs() {
            Some(v) => v.write_file(&cache, &data),
            None => Err(VfsError::Unsupported("write")),
        },
    };
    match dst {
        Ok(()) => Ok(Some(Value::Int(0))),
        Err(e) => {
            s.log(
                "error",
                VIRTUAL_FILE_SYSTEM,
                &format!("cacheBdRomFile(=> {cache}): {e}"),
            );
            Ok(Some(Value::Int(-1)))
        }
    }
}

/// The names in a directory, or null when it cannot be opened.
fn list_bd_files(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let Some(path) = natutil::string_arg(ctx.machine(), args.get(1))? else {
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    let bd_rom_only = natutil::int_arg(args, 2) != 0;
    if let Some(nav) = nav(s) {
        nav.lock()
            .expect("navigator lock poisoned")
            .list_bd_files(&path, bd_rom_only);
    }
    let listing = if bd_rom_only {
        match platform_vfs(s) {
            Some(pv) => pv.disc().list(&path),
            None => match ctx.get_vfs() {
                Some(v) => v.list(&path),
                None => Err(VfsError::NotFound),
            },
        }
    } else {
        match ctx.get_vfs() {
            Some(v) => v.list(&path),
            None => Err(VfsError::NotFound),
        }
    };
    let names = match listing {
        Ok(names) => names,
        Err(_) => return Ok(Some(Value::Ref(JRef::NULL))),
    };
    let arr_cls = ctx.machine().class_id("[Ljava/lang/String;");
    let elem_cls = ctx.machine().class_id("java/lang/String");
    let arr = bdj_vm::mem::objmodel::alloc_ref_array(
        ctx.machine().memory_mut(),
        arr_cls,
        elem_cls,
        names.len() as i32,
    )
    .map_err(bdj_vm::objects::heap_fault)?;
    for (i, name) in names.iter().enumerate() {
        let str_obj = ctx.intern_string(name)?;
        ctx.machine().set_ref_slot(arr, i as u32, str_obj)?;
    }
    Ok(Some(Value::Ref(arr)))
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        macro_rules! reg {
            ($name:expr, $desc:expr, $body:expr) => {{
                let s = Arc::clone(&s);
                let body = $body;
                reg.register(VIRTUAL_FILE_SYSTEM, $name, $desc, move |args, ctx| {
                    body(args, ctx, &s)
                });
            }};
        }
        reg!("getInstance", "()Lorg/bluray/vfs/VirtualFileSystem;", get_instance);
        reg!("setVirtualPackage", "(Ljava/lang/String;Z)I", set_virtual_package);
        reg!("cacheBdRomFile", "(Ljava/lang/String;Ljava/lang/String;)I", cache_bd_rom_file);
        reg!("listBdFiles", "(Ljava/lang/String;Z)[Ljava/lang/String;", list_bd_files);
    });
}

/// A new object each time; it has no fields.
fn get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let entry = ctx.load_class(VIRTUAL_FILE_SYSTEM)?;
    let layout = ctx.instance_layout(&entry)?;
    let obj = ctx.machine().alloc_instance_obj(&entry, &layout)?;
    Ok(Some(Value::Ref(obj)))
}

