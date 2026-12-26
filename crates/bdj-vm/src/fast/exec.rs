//! The dispatch loop.
//!
//! Loop state lives in locals: `ip`, `fp` (the frame's registers), `base` (the heap
//! arena) and `fuel`. `fuel` counts source instructions down to the next poll; every
//! control transfer charges the whole straight-line segment it enters, so nothing
//! is counted per op. `sync!` writes the state back before anything that can
//! observe or replace it, `reload!` picks up changes afterwards.
#![allow(unsafe_code)] // See the module docs of `fast` for the invariants.

use std::sync::atomic::{AtomicU64, Ordering};

use super::body::{Callee, FastFrame, NewClass};
use super::call::Entered;
use super::op::{arg_words, pair, CallArgs, FloatTest, Jump, Op, Opc};
use super::resolve::Resolved;
use crate::error::{JavaFault, VmError};
use crate::interp::Machine;
use crate::mem::heap::HEADER_LEN;
use crate::mem::objmodel::{PRIM_ARRAY_DATA_OFF, REF_ARRAY_SLOTS_OFF};
use crate::mem::JRef;

/// Offset of both array kinds' length word.
const LEN_OFF: usize = HEADER_LEN as usize;
const PRIM_OFF: usize = PRIM_ARRAY_DATA_OFF as usize;
const REF_OFF: usize = REF_ARRAY_SLOTS_OFF as usize;

/// Copy a call's arguments into the callee's first registers.
///
/// # Safety
/// `call` is a call op of the frame at `fp`; `to` has room for its arguments.
#[inline(always)]
pub(super) unsafe fn copy_args(call: *const Op, fp: *const u64, to: *mut u64) {
    let regs = (&raw const (*call.add(1).cast::<CallArgs>()).regs).cast::<u16>();
    for i in 0..usize::from((*call).b) {
        *to.add(i) = *fp.add(usize::from(*regs.add(i)));
    }
}

/// Run the top frame until the frame at index `entry` returns or throws.
///
/// # Safety
/// The frame at `entry` is the top one, fully initialised, and the caller holds the
/// heap for the duration.
pub(super) unsafe fn execute(m: &mut Machine, entry: usize) -> Result<u64, VmError> {
    let entry_cost = (*m.fast.frames.last().expect("a running frame").callee).entry_cost;
    let mut fuel = m.poll_interval() - entry_cost;
    m.steps += entry_cost as u64;
    if fuel < 0 {
        fuel = m.poll()?;
    }
    loop {
        let top = m.fast.frames.last().expect("a running frame");
        let (mut ip, mut fp) = (top.ip, top.fp);
        let mut base = m.mem.arena_base();
        let mut steps_end = m.steps.wrapping_add(fuel as u64);

        macro_rules! sync {
            () => {
                m.fast.frames.last_mut().unwrap_unchecked().ip = ip;
                m.steps = steps_end.wrapping_sub(fuel as u64);
            };
        }
        macro_rules! reload {
            () => {
                fp = m.fast.frames.last().unwrap_unchecked().fp;
                base = m.mem.arena_base();
                fuel = m.clamp_fuel(fuel);
                steps_end = m.steps.wrapping_add(fuel as u64);
            };
        }
        let error: VmError = 'run: loop {
            let op = ip.cast_const();

            macro_rules! r {
                ($reg:expr) => {
                    *fp.add($reg as usize)
                };
            }
            macro_rules! next {
                () => {{
                    ip = ip.add(1);
                    continue 'run;
                }};
            }
            macro_rules! throw {
                ($fault:expr) => {{
                    sync!();
                    break 'run $fault.into();
                }};
            }
            // A slow path: may run Java, collect, or move the register stack.
            macro_rules! slow {
                ($call:expr) => {{
                    sync!();
                    match $call {
                        Ok(v) => {
                            reload!();
                            v
                        }
                        Err(e) => break 'run e,
                    }
                }};
            }
            // Resolution: rewrote the op (run it again) or did its work.
            macro_rules! resolve {
                ($call:expr) => {
                    match slow!($call) {
                        Resolved::Retry => continue 'run,
                        Resolved::Done => next!(),
                    }
                };
            }
            macro_rules! poll {
                () => {
                    if fuel < 0 {
                        sync!();
                        match m.poll() {
                            Ok(f) => fuel = f,
                            Err(e) => break 'run e,
                        }
                        reload!();
                    }
                };
            }
            macro_rules! jump {
                ($cond:expr) => {{
                    let j = Jump((*op).imm);
                    if $cond {
                        ip = ip.offset(j.rel());
                        fuel -= j.taken();
                        poll!();
                    } else {
                        ip = ip.add(1);
                        fuel -= j.fall();
                    }
                    continue 'run;
                }};
            }
            macro_rules! int {
                ($reg:expr) => {
                    r!($reg) as u32 as i32
                };
            }
            macro_rules! set_int {
                ($v:expr) => {{
                    r!((*op).a) = u64::from($v as u32);
                    next!();
                }};
            }
            macro_rules! long {
                ($reg:expr) => {
                    r!($reg) as i64
                };
            }
            macro_rules! set_long {
                ($v:expr) => {{
                    r!((*op).a) = $v as u64;
                    next!();
                }};
            }
            macro_rules! float {
                ($reg:expr) => {
                    f32::from_bits(r!($reg) as u32)
                };
            }
            macro_rules! set_float {
                ($v:expr) => {{
                    r!((*op).a) = u64::from(f32::to_bits($v));
                    next!();
                }};
            }
            macro_rules! double {
                ($reg:expr) => {
                    f64::from_bits(r!($reg))
                };
            }
            macro_rules! set_double {
                ($v:expr) => {{
                    r!((*op).a) = f64::to_bits($v);
                    next!();
                }};
            }
            macro_rules! heap {
                ($addr:expr, $off:expr, $ty:ty) => {
                    base.add($addr as usize + $off as usize).cast::<$ty>()
                };
            }
            // The element pointer for `b[c]` when the class matches and the index is
            // in range; otherwise resolve or fault.
            macro_rules! element {
                ($data:expr, $width:expr, $ty:ty) => {{
                    let arr = r!((*op).b) as u32;
                    let idx = r!((*op).c) as u32;
                    if heap!(arr, 0, u32).read() != (*op).lo() || idx >= heap!(arr, LEN_OFF, u32).read() {
                        resolve!(m.resolve_element(ip));
                    }
                    heap!(arr, $data + idx as usize * $width, $ty)
                }};
            }
            macro_rules! load {
                (|$raw:ident| $value:expr) => {{
                    let $raw = element!(PRIM_OFF, 8, i64).read_unaligned();
                    r!((*op).a) = $value;
                    next!();
                }};
            }
            macro_rules! store {
                (|$v:ident| $raw:expr) => {{
                    let to = element!(PRIM_OFF, 8, i64);
                    let $v = r!((*op).a);
                    to.write_unaligned($raw);
                    next!();
                }};
            }
            macro_rules! field {
                ($ty:ty) => {{
                    let obj = r!((*op).b) as u32;
                    let class = heap!(obj, 0, u32).read();
                    if class != (*op).lo() {
                        match m.fast.site_get(ip, class) {
                            Some(offset) => {
                                (*ip).imm = pair(class, offset as u32);
                                continue 'run;
                            }
                            None => resolve!(m.resolve_field(ip)),
                        }
                    }
                    heap!(obj, (*op).hi(), $ty)
                }};
            }
            macro_rules! call {
                ($callee:expr) => {{
                    let callee: *const Callee = $callee;
                    let c = &*callee;
                    let to = fp.add((*op).c as usize);
                    if c.direct && m.depth < m.max_depth && to.wrapping_add(c.nregs as usize).cast_const() <= m.fast.limit() {
                        copy_args(ip, fp, to);
                        m.fast.frames.last_mut().unwrap_unchecked().ip = ip;
                        m.depth += 1;
                        m.fast.frames.push(FastFrame {
                            callee,
                            ip: c.entry,
                            fp: to,
                            sync: None,
                            handler_entries: 0,
                            is_entry: false,
                            depth: m.depth as u32,
                        });
                        ip = c.entry;
                        fp = to;
                        fuel -= c.entry_cost;
                        poll!();
                        continue 'run;
                    }
                    enter!(callee);
                }};
            }
            macro_rules! enter {
                ($callee:expr) => {
                    match slow!(m.enter($callee, ip, fp)) {
                        Entered::Done => {
                            ip = ip.add(1 + arg_words(usize::from((*op).b)));
                            continue 'run;
                        }
                        Entered::Pushed => {
                            let f = m.fast.frames.last().unwrap_unchecked();
                            ip = f.ip;
                            fuel -= (*f.callee).entry_cost;
                            poll!();
                            continue 'run;
                        }
                    }
                };
            }
            // First call here, or first with this receiver class.
            macro_rules! invoke {
                () => {{
                    let callee = slow!(m.resolve_call(ip));
                    enter!(callee)
                }};
            }
            macro_rules! ret {
                ($v:expr) => {{
                    let v: u64 = $v;
                    let left = m.fast.frames.len() - 1;
                    if m.fast.frames.get_unchecked(left).sync.is_some() {
                        m.leave_method_monitor();
                    }
                    // Without its guard a frame has nothing to drop.
                    m.fast.frames.set_len(left);
                    m.depth -= 1;
                    if left == entry {
                        m.steps = steps_end.wrapping_sub(fuel as u64);
                        return Ok(v);
                    }
                    let caller = m.fast.frames.last().unwrap_unchecked();
                    (ip, fp) = (caller.ip, caller.fp);
                    let call = &*ip;
                    ip = ip.add(1 + arg_words(usize::from(call.b)));
                    v
                }};
            }

            match (*op).opc() {
                Opc::Mov => {
                    r!((*op).a) = r!((*op).b);
                    next!();
                }
                Opc::Const => {
                    r!((*op).a) = (*op).imm;
                    next!();
                }

                Opc::AddI => set_int!(int!((*op).b).wrapping_add(int!((*op).c))),
                Opc::SubI => set_int!(int!((*op).b).wrapping_sub(int!((*op).c))),
                Opc::MulI => set_int!(int!((*op).b).wrapping_mul(int!((*op).c))),
                Opc::DivI => match int!((*op).c) {
                    0 => throw!(JavaFault::ArithmeticByZero),
                    d => set_int!(int!((*op).b).wrapping_div(d)),
                },
                Opc::RemI => match int!((*op).c) {
                    0 => throw!(JavaFault::ArithmeticByZero),
                    d => set_int!(int!((*op).b).wrapping_rem(d)),
                },
                Opc::AndI => set_int!(int!((*op).b) & int!((*op).c)),
                Opc::OrI => set_int!(int!((*op).b) | int!((*op).c)),
                Opc::XorI => set_int!(int!((*op).b) ^ int!((*op).c)),
                Opc::ShlI => set_int!(int!((*op).b).wrapping_shl(r!((*op).c) as u32)),
                Opc::ShrI => set_int!(int!((*op).b).wrapping_shr(r!((*op).c) as u32)),
                Opc::UshrI => set_int!((r!((*op).b) as u32).wrapping_shr(r!((*op).c) as u32)),

                Opc::AddL => set_long!(long!((*op).b).wrapping_add(long!((*op).c))),
                Opc::SubL => set_long!(long!((*op).b).wrapping_sub(long!((*op).c))),
                Opc::MulL => set_long!(long!((*op).b).wrapping_mul(long!((*op).c))),
                Opc::DivL => match long!((*op).c) {
                    0 => throw!(JavaFault::ArithmeticByZero),
                    d => set_long!(long!((*op).b).wrapping_div(d)),
                },
                Opc::RemL => match long!((*op).c) {
                    0 => throw!(JavaFault::ArithmeticByZero),
                    d => set_long!(long!((*op).b).wrapping_rem(d)),
                },
                Opc::AndL => set_long!(long!((*op).b) & long!((*op).c)),
                Opc::OrL => set_long!(long!((*op).b) | long!((*op).c)),
                Opc::XorL => set_long!(long!((*op).b) ^ long!((*op).c)),
                Opc::ShlL => set_long!(long!((*op).b).wrapping_shl(r!((*op).c) as u32)),
                Opc::ShrL => set_long!(long!((*op).b).wrapping_shr(r!((*op).c) as u32)),
                Opc::UshrL => set_long!(r!((*op).b).wrapping_shr(r!((*op).c) as u32)),

                Opc::AddF => set_float!(float!((*op).b) + float!((*op).c)),
                Opc::SubF => set_float!(float!((*op).b) - float!((*op).c)),
                Opc::MulF => set_float!(float!((*op).b) * float!((*op).c)),
                Opc::DivF => set_float!(float!((*op).b) / float!((*op).c)),
                Opc::RemF => set_float!(float!((*op).b) % float!((*op).c)),
                Opc::AddD => set_double!(double!((*op).b) + double!((*op).c)),
                Opc::SubD => set_double!(double!((*op).b) - double!((*op).c)),
                Opc::MulD => set_double!(double!((*op).b) * double!((*op).c)),
                Opc::DivD => set_double!(double!((*op).b) / double!((*op).c)),
                Opc::RemD => set_double!(double!((*op).b) % double!((*op).c)),
                Opc::CmpL => set_int!(long!((*op).b).cmp(&long!((*op).c)) as i32),
                Opc::CmpF => set_int!(float!((*op).b).partial_cmp(&float!((*op).c)).map_or((*op).lo() as i32, |o| o as i32)),
                Opc::CmpD => set_int!(double!((*op).b).partial_cmp(&double!((*op).c)).map_or((*op).lo() as i32, |o| o as i32)),

                Opc::AddIK => set_int!(int!((*op).b).wrapping_add((*op).lo() as i32)),
                Opc::MulIK => set_int!(int!((*op).b).wrapping_mul((*op).lo() as i32)),
                Opc::DivIK => set_int!(int!((*op).b).checked_div((*op).lo() as i32).unwrap_or(i32::MIN)),
                Opc::RemIK => set_int!(int!((*op).b).checked_rem((*op).lo() as i32).unwrap_or(0)),
                Opc::AndIK => set_int!(int!((*op).b) & (*op).lo() as i32),
                Opc::OrIK => set_int!(int!((*op).b) | (*op).lo() as i32),
                Opc::XorIK => set_int!(int!((*op).b) ^ (*op).lo() as i32),
                Opc::ShlIK => set_int!(int!((*op).b).wrapping_shl((*op).lo())),
                Opc::ShrIK => set_int!(int!((*op).b).wrapping_shr((*op).lo())),
                Opc::UshrIK => set_int!((r!((*op).b) as u32).wrapping_shr((*op).lo())),
                Opc::AddLK => set_long!(long!((*op).b).wrapping_add((*op).imm as i64)),
                Opc::MulLK => set_long!(long!((*op).b).wrapping_mul((*op).imm as i64)),
                Opc::DivLK => set_long!(long!((*op).b).checked_div((*op).imm as i64).unwrap_or(i64::MIN)),
                Opc::RemLK => set_long!(long!((*op).b).checked_rem((*op).imm as i64).unwrap_or(0)),
                Opc::AndLK => set_long!(r!((*op).b) & (*op).imm),
                Opc::OrLK => set_long!(r!((*op).b) | (*op).imm),
                Opc::XorLK => set_long!(r!((*op).b) ^ (*op).imm),
                Opc::ShlLK => set_long!(long!((*op).b).wrapping_shl((*op).lo())),
                Opc::ShrLK => set_long!(long!((*op).b).wrapping_shr((*op).lo())),
                Opc::UshrLK => set_long!(r!((*op).b).wrapping_shr((*op).lo())),
                Opc::AddFK => set_float!(float!((*op).b) + f32::from_bits((*op).lo())),
                Opc::SubFK => set_float!(float!((*op).b) - f32::from_bits((*op).lo())),
                Opc::MulFK => set_float!(float!((*op).b) * f32::from_bits((*op).lo())),
                Opc::DivFK => set_float!(float!((*op).b) / f32::from_bits((*op).lo())),
                Opc::AddDK => set_double!(double!((*op).b) + f64::from_bits((*op).imm)),
                Opc::SubDK => set_double!(double!((*op).b) - f64::from_bits((*op).imm)),
                Opc::MulDK => set_double!(double!((*op).b) * f64::from_bits((*op).imm)),
                Opc::DivDK => set_double!(double!((*op).b) / f64::from_bits((*op).imm)),

                Opc::NegI => set_int!(int!((*op).b).wrapping_neg()),
                Opc::NegL => set_long!(long!((*op).b).wrapping_neg()),
                Opc::NegF => set_int!(r!((*op).b) as u32 ^ 1 << 31),
                Opc::NegD => set_long!(r!((*op).b) ^ 1 << 63),
                Opc::I2L => set_long!(i64::from(int!((*op).b))),
                Opc::I2F => set_float!(int!((*op).b) as f32),
                Opc::I2D => set_double!(f64::from(int!((*op).b))),
                Opc::L2I => set_int!(r!((*op).b)),
                Opc::L2F => set_float!(long!((*op).b) as f32),
                Opc::L2D => set_double!(long!((*op).b) as f64),
                Opc::F2I => set_int!(float!((*op).b) as i32),
                Opc::F2L => set_long!(float!((*op).b) as i64),
                Opc::F2D => set_double!(f64::from(float!((*op).b))),
                Opc::D2I => set_int!(double!((*op).b) as i32),
                Opc::D2L => set_long!(double!((*op).b) as i64),
                Opc::D2F => set_float!(double!((*op).b) as f32),
                Opc::I2B => set_int!(i32::from(int!((*op).b) as i8)),
                Opc::I2C => set_int!(int!((*op).b) & 0xffff),
                Opc::I2S => set_int!(i32::from(int!((*op).b) as i16)),

                Opc::Jmp => jump!(true),
                Opc::JEq => jump!(int!((*op).a) == int!((*op).b)),
                Opc::JNe => jump!(int!((*op).a) != int!((*op).b)),
                Opc::JLt => jump!(int!((*op).a) < int!((*op).b)),
                Opc::JGe => jump!(int!((*op).a) >= int!((*op).b)),
                Opc::JGt => jump!(int!((*op).a) > int!((*op).b)),
                Opc::JLe => jump!(int!((*op).a) <= int!((*op).b)),
                Opc::JEqK => jump!(int!((*op).a) == i32::from((*op).c as i16)),
                Opc::JNeK => jump!(int!((*op).a) != i32::from((*op).c as i16)),
                Opc::JLtK => jump!(int!((*op).a) < i32::from((*op).c as i16)),
                Opc::JGeK => jump!(int!((*op).a) >= i32::from((*op).c as i16)),
                Opc::JGtK => jump!(int!((*op).a) > i32::from((*op).c as i16)),
                Opc::JLeK => jump!(int!((*op).a) <= i32::from((*op).c as i16)),
                Opc::JEqL => jump!(long!((*op).a) == long!((*op).b)),
                Opc::JNeL => jump!(long!((*op).a) != long!((*op).b)),
                Opc::JLtL => jump!(long!((*op).a) < long!((*op).b)),
                Opc::JGeL => jump!(long!((*op).a) >= long!((*op).b)),
                Opc::JGtL => jump!(long!((*op).a) > long!((*op).b)),
                Opc::JLeL => jump!(long!((*op).a) <= long!((*op).b)),
                Opc::JF => jump!(FloatTest((*op).c).holds(float!((*op).a), float!((*op).b))),
                Opc::JD => jump!(FloatTest((*op).c).holds(double!((*op).a), double!((*op).b))),
                Opc::Switch => {
                    let callee = &*m.fast.frames.last().unwrap_unchecked().callee;
                    let body = callee.body.as_ref().unwrap_unchecked();
                    let (target, cost) = body.template.switches[(*op).imm as usize].find(int!((*op).a));
                    ip = body.op(target as usize);
                    fuel -= i64::from(cost);
                    poll!();
                    continue 'run;
                }

                Opc::LoadI => load!(|raw| u64::from(raw as u32)),
                Opc::LoadL => load!(|raw| raw as u64),
                Opc::LoadB => load!(|raw| u64::from(i32::from(raw as i8) as u32)),
                Opc::LoadZ => load!(|raw| u64::from(raw != 0)),
                Opc::LoadC => load!(|raw| u64::from(raw as u16)),
                Opc::LoadS => load!(|raw| u64::from(i32::from(raw as i16) as u32)),
                Opc::LoadA => {
                    r!((*op).a) = u64::from(element!(REF_OFF, 4, u32).read());
                    next!();
                }
                Opc::StoreI => store!(|v| i64::from(v as u32 as i32)),
                Opc::StoreL => store!(|v| v as i64),
                Opc::StoreB => store!(|v| i64::from(v as i8)),
                Opc::StoreZ => store!(|v| i64::from(v as u32 != 0)),
                Opc::StoreC => store!(|v| i64::from(v as u16)),
                Opc::StoreS => store!(|v| i64::from(v as i16)),
                Opc::StoreA => {
                    let v = r!((*op).a) as u32;
                    let slot = element!(REF_OFF, 4, u32);
                    if v != 0 && heap!(v, 0, u32).read() != (*op).hi() {
                        resolve!(m.resolve_ref_store(ip));
                    }
                    slot.write(v);
                    next!();
                }
                Opc::ArrLen => {
                    let arr = r!((*op).b) as u32;
                    if heap!(arr, 0, u32).read() != (*op).lo() {
                        resolve!(m.resolve_length(ip));
                    }
                    r!((*op).a) = u64::from(heap!(arr, LEN_OFF, u32).read());
                    next!();
                }

                Opc::Get32 => {
                    r!((*op).a) = u64::from(field!(u32).read());
                    next!();
                }
                Opc::Get64 => {
                    r!((*op).a) = field!(u64).read_unaligned();
                    next!();
                }
                Opc::Put32 => {
                    field!(u32).write(r!((*op).a) as u32);
                    next!();
                }
                Opc::Put64 => {
                    field!(u64).write_unaligned(r!((*op).a));
                    next!();
                }

                Opc::GetStatic | Opc::PutStatic => resolve!(m.resolve_static(ip)),
                Opc::GetCell => {
                    r!((*op).a) = (*((*op).imm as *const AtomicU64)).load(Ordering::Relaxed);
                    next!();
                }
                Opc::PutCell => {
                    (*((*op).imm as *const AtomicU64)).store(r!((*op).a), Ordering::Relaxed);
                    next!();
                }
                Opc::GetCellRef => {
                    let r = JRef((*((*op).imm as *const AtomicU64)).load(Ordering::Relaxed) as u32);
                    r!((*op).a) = u64::from(m.mem.address_or_null(r));
                    next!();
                }
                Opc::PutCellRef => {
                    let r = m.handle_of(r!((*op).a) as u32);
                    (*((*op).imm as *const AtomicU64)).store(u64::from(r.0), Ordering::Relaxed);
                    next!();
                }

                Opc::InvokeVirtual | Opc::InvokeSpecial | Opc::InvokeStatic | Opc::InvokeInterface => invoke!(),
                Opc::CallFixed => call!((*op).imm as *const Callee),
                Opc::CallCached => {
                    let args = &*ip.add(1).cast::<CallArgs>();
                    let class = heap!(r!(args.regs[0]) as u32, 0, u32).read();
                    if class == args.class {
                        call!((*op).imm as *const Callee);
                    }
                    match m.fast.site_get(ip, class) {
                        Some(callee) => call!(callee as *const Callee),
                        None => invoke!(),
                    }
                }

                Opc::RetVoid => {
                    ret!(0);
                }
                Opc::Ret => {
                    let v = ret!(r!((*op).a));
                    // `ip` is past the call now; its result register came with it.
                    let call = &*m.fast.frames.last().unwrap_unchecked().ip;
                    r!(call.a) = v;
                }

                Opc::New => resolve!(m.resolve_new(ip)),
                Opc::NewFast => {
                    let c = &*((*op).imm as *const NewClass);
                    match m.mem.alloc_owned(c.size, c.class, c.map) {
                        Ok(addr) => r!((*op).a) = u64::from(addr),
                        Err(e) => throw!(crate::objects::heap_fault(e)),
                    }
                    next!();
                }
                Opc::NewArray | Opc::ANewArray => {
                    slow!(m.new_array(ip, int!((*op).b)));
                    next!();
                }
                Opc::MultiNewArray => {
                    slow!(m.new_multi_array(ip));
                    next!();
                }

                Opc::CheckCast => {
                    let v = r!((*op).b);
                    let class = heap!(v as u32, 0, u32).read();
                    if class != (*op).lo() && v != 0 && m.fast.site_get(ip, class).is_none() {
                        resolve!(m.resolve_cast(ip));
                    }
                    r!((*op).a) = v;
                    next!();
                }
                Opc::InstanceOf => {
                    let v = r!((*op).b) as u32;
                    let yes = if v == 0 {
                        false
                    } else {
                        let class = heap!(v, 0, u32).read();
                        if class == (*op).lo() {
                            true
                        } else if class == (*op).hi() {
                            false
                        } else {
                            match m.fast.site_get(ip, class) {
                                Some(known) => known != 0,
                                None => resolve!(m.resolve_instanceof(ip)),
                            }
                        }
                    };
                    r!((*op).a) = u64::from(yes);
                    next!();
                }
                Opc::Ldc => resolve!(m.resolve_constant(ip)),

                Opc::Throw => {
                    sync!();
                    break 'run m.throw_object(r!((*op).a) as u32);
                }
                Opc::MonitorEnter => {
                    slow!(m.enter_object_monitor(r!((*op).a) as u32));
                    next!();
                }
                Opc::MonitorExit => {
                    slow!(m.exit_object_monitor(r!((*op).a) as u32));
                    next!();
                }
            }
        };
        // `sync!` ran before every break, so `m.steps` and the frame are current.
        fuel += m.unwind_fast(entry, error)?;
        if fuel < 0 {
            fuel = m.poll()?;
        }
    }
}
