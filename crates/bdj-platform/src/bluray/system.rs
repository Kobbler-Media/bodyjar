//! `org.bluray.system.RegisterAccess`: the player's general and status registers, through the
//! navigator.

use std::sync::Arc;

use bdj_corelib::emitter::{ClassBuilder, ConstVal, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC};
use bdj_vm::native::NativeCtx;
use bdj_vm::{Machine, Value, JavaFault};

use crate::navigator::Reg;
use crate::session::Session;
use crate::{bluray::nav, natutil};

pub const REGISTER_ACCESS: &str = "org/bluray/system/RegisterAccess";

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(REGISTER_ACCESS, register_access_bytes())]
}

const PSR_CONSTS: &[(&str, i32)] = &[
    ("PSR_AUDIO_STN", 1),
    ("PSR_PG_TXTST_STN", 2),
    ("PSR_ANGLE_NR", 3),
    ("PSR_TITLE_NR", 4),
    ("PSR_CHAPTER_NR", 5),
    ("PSR_PLAYLIST_ID", 6),
    ("PSR_PLAYITEM_ID", 7),
    ("PSR_PRES_TIME", 8),
    ("PSR_USER_STYLE_NR", 12),
    ("PSR_PARENTAL_LVL", 13),
    ("PSR_SECONDARY_AUDIO_STN", 14),
    ("PSR_PLAYER_CONFIG_AUDIO", 15),
    ("PSR_LANG_CODE_AUDIO", 16),
    ("PSR_LANG_CODE_PG_TXTST", 17),
    ("PSR_MENU_DESCR_LANG_CODE", 18),
    ("PSR_COUNTRY_CODE", 19),
    ("PSR_REGION_PLAYBACK_CODE", 20),
    ("PSR_VIDEO_CAPABILITY", 29),
    ("PSR_PLAYER_CAP_TXTST", 30),
    ("PSR_PLAYER_PROFILE", 31),
];

pub fn register_access_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, v) in PSR_CONSTS {
        b.field_const(
            ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
            name,
            "I",
            ConstVal::Int(*v),
        );
    }
    let nat_static = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL | ACCESS_NATIVE;
    let nat = ACCESS_PUBLIC | ACCESS_NATIVE;
    b.method(nat_static, "getInstance", "()Lorg/bluray/system/RegisterAccess;");
    b.method(nat, "getGPR", "(I)I");
    b.method(nat, "getPSR", "(I)I");
    b.method(nat, "setGPR", "(II)V");
    b.method(nat, "setPSR", "(II)V");
    b.build(REGISTER_ACCESS, Some("java/lang/Object"), ACCESS_PUBLIC)
}

fn check_reg(kind: Reg, num: i32, max: i32, method: &str, s: &Session) -> Result<(), JavaFault> {
    if (0..=max).contains(&num) {
        return Ok(());
    }
    s.log(
        "error",
        REGISTER_ACCESS,
        &format!("{method}({num}): invalid {kind:?}"),
    );
    let what = format!("{kind:?} {num} is not supported.");
    Err(JavaFault::IllegalArgumentException { what })
}

/// A new object each time; it has no fields.
fn get_instance(
    _args: &[Value],
    ctx: &mut NativeCtx<'_>,
    _s: &Session,
) -> Result<Option<Value>, JavaFault> {
    let entry = ctx.load_class(REGISTER_ACCESS)?;
    let layout = ctx.instance_layout(&entry)?;
    let obj = ctx.machine().alloc_instance_obj(&entry, &layout)?;
    Ok(Some(Value::Ref(obj)))
}

fn get_gpr(args: &[Value], _ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    let num = natutil::int_arg(args, 1);
    check_reg(Reg::Gpr, num, 4095, "getGPR", s)?;
    let Some(nav) = nav(s) else {
        return Ok(Some(Value::Int(0)));
    };
    let v = nav.lock().expect("navigator lock poisoned").read_reg(Reg::Gpr, num);
    if crate::trace::REGISTERS.is_on() {
        s.log("info", REGISTER_ACCESS, &format!("getGPR({num}) -> {v}"));
    }
    Ok(Some(Value::Int(v)))
}

fn get_psr(args: &[Value], _ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    let num = natutil::int_arg(args, 1);
    check_reg(Reg::Psr, num, 127, "getPSR", s)?;
    let Some(nav) = nav(s) else {
        return Ok(Some(Value::Int(0)));
    };
    let v = nav.lock().expect("navigator lock poisoned").read_reg(Reg::Psr, num);
    if crate::trace::REGISTERS.is_on() {
        s.log("info", REGISTER_ACCESS, &format!("getPSR({num}) -> {v}"));
    }
    Ok(Some(Value::Int(v)))
}

fn set_gpr(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    let num = natutil::int_arg(args, 1);
    let value = natutil::int_arg(args, 2);
    check_reg(Reg::Gpr, num, 4095, "setGPR", s)?;
    if crate::trace::REGISTERS.is_on() {
        s.log("info", REGISTER_ACCESS, &format!("setGPR({num}) <- {value}"));
    }
    if let Some(nav) = nav(s) {
        nav.lock()
            .expect("navigator lock poisoned")
            .write_reg(Reg::Gpr, num, value, u32::MAX);
        // Must run after the navigator lock is released: listeners may access registers.
        crate::playback::drain_emissions(ctx.machine(), s, &nav);
    }
    Ok(None)
}

fn set_psr(args: &[Value], ctx: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Value>, JavaFault> {
    let num = natutil::int_arg(args, 1);
    let value = natutil::int_arg(args, 2);
    check_reg(Reg::Psr, num, 127, "setPSR", s)?;
    if crate::trace::REGISTERS.is_on() {
        s.log("info", REGISTER_ACCESS, &format!("setPSR({num}) <- {value}"));
    }
    if let Some(nav) = nav(s) {
        nav.lock()
            .expect("navigator lock poisoned")
            .write_reg(Reg::Psr, num, value, u32::MAX);
        // Must run after the navigator lock is released: listeners may access registers.
        crate::playback::drain_emissions(ctx.machine(), s, &nav);
    }
    Ok(None)
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    let s = Arc::clone(&session);
    machine.with_natives(move |reg| {
        macro_rules! reg {
            ($class:expr, $name:expr, $desc:expr, $body:expr) => {{
                let s = Arc::clone(&s);
                let body = $body;
                reg.register($class, $name, $desc, move |args, ctx| {
                    body(args, ctx, &s)
                });
            }};
        }
        reg!(REGISTER_ACCESS, "getInstance", "()Lorg/bluray/system/RegisterAccess;", get_instance);
        reg!(REGISTER_ACCESS, "getGPR", "(I)I", get_gpr);
        reg!(REGISTER_ACCESS, "getPSR", "(I)I", get_psr);
        reg!(REGISTER_ACCESS, "setGPR", "(II)V", set_gpr);
        reg!(REGISTER_ACCESS, "setPSR", "(II)V", set_psr);
    });
}