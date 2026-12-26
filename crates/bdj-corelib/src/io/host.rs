//! `java/io/Host`: the machine's filesystem and console, for the Java classes of `java.io`.

use std::sync::Arc;

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value, Vfs, VfsError};

use super::{arg_int, arg_string, byte_array, bytes_of, bytes_value, str_value};
use crate::charset::Charset;
use crate::raise::throw_new;

const HOST: &str = "java/io/Host";

type Outcome = Result<Option<Value>, JavaFault>;

pub fn register(reg: &mut NativeRegistry) {
    reg.register(HOST, "resolve", "(Ljava/lang/String;)Ljava/lang/String;", resolve);
    reg.register(HOST, "read", "(Ljava/lang/String;)[B", read);
    reg.register(HOST, "write", "(Ljava/lang/String;[BI)V", write);
    reg.register(HOST, "delete", "(Ljava/lang/String;)Z", |args, ctx| {
        ask(args, ctx, |vfs, path| vfs.delete(path).unwrap_or(false))
    });
    reg.register(HOST, "exists", "(Ljava/lang/String;)Z", |args, ctx| {
        ask(args, ctx, |vfs, path| vfs.exists(path))
    });
    reg.register(HOST, "isDirectory", "(Ljava/lang/String;)Z", |args, ctx| {
        ask(args, ctx, |vfs, path| vfs.is_directory(path))
    });
    reg.register(HOST, "writable", "(Ljava/lang/String;)Z", |args, ctx| ask(args, ctx, writable));
    reg.register(HOST, "length", "(Ljava/lang/String;)J", length);
    reg.register(HOST, "list", "(Ljava/lang/String;)[Ljava/lang/String;", list);
    reg.register(HOST, "print", "(Ljava/lang/String;)V", |args, ctx| {
        let text = arg_string(ctx, args, 0, "Host.print")?;
        ctx.emit_output(&text);
        Ok(None)
    });
    reg.register(HOST, "badRange", "(III)V", bad_range);
    reg.register(HOST, "fail", "(Ljava/lang/String;)V", |args, ctx| {
        Err(JavaFault::IOException { what: arg_string(ctx, args, 0, "Host.fail")? })
    });
    reg.register(HOST, "badMode", "(Ljava/lang/String;)V", |args, ctx| {
        let mode = arg_string(ctx, args, 0, "Host.badMode")?;
        Err(JavaFault::IllegalArgumentException {
            what: format!("Illegal mode \"{mode}\" must be one of \"r\", \"rw\", \"rws\", or \"rwd\""),
        })
    });
    reg.register(HOST, "charset", "(Ljava/lang/String;)Ljava/lang/String;", |args, ctx| {
        let name = arg_string(ctx, args, 0, "Host.charset")?;
        match Charset::named(&name) {
            Some(cs) => str_value(ctx, cs.historical_name()).map(Some),
            None => throw_new(ctx, "java/io/UnsupportedEncodingException", Some(&name)),
        }
    });
}

fn vfs(ctx: &NativeCtx<'_>) -> Result<Arc<dyn Vfs>, JavaFault> {
    ctx.get_vfs().ok_or_else(|| JavaFault::IOException {
        what: "no virtual filesystem configured".to_string(),
    })
}

fn vfs_fault(e: VfsError) -> JavaFault {
    JavaFault::IOException {
        what: match e {
            VfsError::NotFound => "not found".to_string(),
            VfsError::Unsupported(what) => what.to_string(),
            VfsError::Io(what) => what,
        },
    }
}

fn path_arg(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<String, JavaFault> {
    let path = arg_string(ctx, args, 0, "java.io path")?;
    Ok(ctx.resolve_xlet_path(&path))
}

fn ask(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    question: impl Fn(&dyn Vfs, &str) -> bool,
) -> Outcome {
    let path = path_arg(args, ctx)?;
    let yes = ctx.get_vfs().is_some_and(|vfs| question(vfs.as_ref(), &path));
    Ok(Some(Value::Int(i32::from(yes))))
}

fn resolve(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let path = path_arg(args, ctx)?;
    str_value(ctx, &path).map(Some)
}

fn read(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let name = arg_string(ctx, args, 0, "Host.read")?;
    if std::env::var_os("BODYJAR_VM_TRACE_FILES").is_some() {
        eprintln!("[file-open] {name}");
    }
    let path = ctx.resolve_xlet_path(&name);
    match vfs(ctx)?.read_file(&path) {
        Ok(bytes) => bytes_value(ctx, &bytes).map(Some),
        Err(VfsError::NotFound) => Err(JavaFault::FileNotFound {
            what: format!("{name} (No such file or directory)"),
        }),
        Err(e) => Err(vfs_fault(e)),
    }
}

fn write(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let path = path_arg(args, ctx)?;
    let count = arg_int(args, 2, "Host.write")?;
    let array = byte_array(ctx, args, 1, "Host.write")?;
    let bytes = bytes_of(ctx, array, 0, count)?;
    vfs(ctx)?.write_file(&path, &bytes).map_err(vfs_fault)?;
    Ok(None)
}

/// The filesystem has no permission query, so this creates and deletes an
/// empty file: the path itself when it is free, else one beside or in it.
fn writable(vfs: &dyn Vfs, path: &str) -> bool {
    let probe = if !vfs.exists(path) {
        path.to_string()
    } else {
        let dir = match path.rsplit_once('/') {
            Some((parent, _)) if !vfs.is_directory(path) => parent,
            _ => path.trim_end_matches('/'),
        };
        format!("{dir}/.bodyjar-probe")
    };
    let created = !vfs.exists(&probe) && vfs.write_file(&probe, &[]).is_ok();
    if created {
        let _ = vfs.delete(&probe);
    }
    created
}

fn length(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let path = path_arg(args, ctx)?;
    let len = ctx
        .get_vfs()
        .and_then(|vfs| vfs.read_file(&path).ok())
        .map_or(0, |bytes| bytes.len() as i64);
    Ok(Some(Value::Long(len)))
}

fn list(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let path = path_arg(args, ctx)?;
    let Some(names) = ctx.get_vfs().and_then(|vfs| vfs.list(&path).ok()) else {
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    let machine = ctx.machine();
    let array_id = machine.class_id("[Ljava/lang/String;");
    let element_id = machine.class_id("java/lang/String");
    let array =
        objmodel::alloc_ref_array(machine.memory_mut(), array_id, element_id, names.len() as i32)
            .map_err(bdj_vm::objects::heap_fault)?;
    for (i, name) in names.iter().enumerate() {
        let name = ctx.new_string(name)?;
        ctx.machine().set_ref_slot(array, i as u32, name)?;
    }
    Ok(Some(Value::Ref(array)))
}

fn bad_range(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Outcome {
    let off = arg_int(args, 0, "Host.badRange")?;
    let len = arg_int(args, 1, "Host.badRange")?;
    let length = arg_int(args, 2, "Host.badRange")?;
    let what = if length < 0 {
        String::new()
    } else {
        format!("Range [{off}, {off} + {len}) out of bounds for length {length}")
    };
    Err(JavaFault::IndexOutOfBoundsMessage { what })
}
