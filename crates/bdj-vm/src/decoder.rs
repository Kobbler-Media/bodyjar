//! Decodes one instruction at a time. The load-time checks in `verify` and both interpreters use
//! it, so they cannot disagree about operand layouts. The `wide` prefix is folded into the
//! instruction it modifies.

use crate::error::Trap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cond {
    Eq,
    Ne,
    Lt,
    Ge,
    Gt,
    Le,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayKind {
    Byte,
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
    Ref,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeKind {
    Virtual,
    Special,
    Static,
    Interface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetKind {
    Void,
    Int,
    Long,
    Float,
    Double,
    Ref,
}

/// One decoded instruction. Branch and switch targets are offsets from the instruction's own start.
#[derive(Debug, Clone, PartialEq)]
pub enum Ins {
    Nop,
    AconstNull,
    Iconst(i32),
    Lconst(i64),
    Fconst(f32),
    Dconst(f64),
    Bipush(i32),
    Sipush(i32),
    Ldc(u16),
    LdcW(u16),
    Ldc2W(u16),
    LoadLocal(u16),
    StoreLocal(u16),
    ArrayLoad(ArrayKind),
    ArrayStore(ArrayKind),
    Pop,
    Pop2,
    Dup,
    DupX1,
    DupX2,
    Dup2,
    Dup2X1,
    Dup2X2,
    Swap,
    IAdd,
    ISub,
    IMul,
    IDiv,
    IRem,
    LAdd,
    LSub,
    LMul,
    LDiv,
    LRem,
    FAdd,
    FSub,
    FMul,
    FDiv,
    FRem,
    DAdd,
    DSub,
    DMul,
    DDiv,
    DRem,
    INeg,
    LNeg,
    FNeg,
    DNeg,
    IShl,
    IShr,
    IUShr,
    LShl,
    LShr,
    LUShr,
    IAnd,
    IOr,
    IXor,
    LAnd,
    LOr,
    LXor,
    Iinc {
        idx: u16,
        inc: i32,
    },
    I2L,
    L2I,
    I2F,
    L2F,
    I2D,
    L2D,
    F2I,
    F2L,
    F2D,
    D2I,
    D2L,
    D2F,
    I2B,
    I2C,
    I2S,
    LCmp,
    FCmpL,
    FCmpG,
    DCmpL,
    DCmpG,
    If {
        cond: Cond,
        target: i32,
    },
    IfICmp {
        cond: Cond,
        target: i32,
    },
    IfAcmp {
        ne: bool,
        target: i32,
    },
    IfNull {
        non: bool,
        target: i32,
    },
    Goto(i32),
    GotoW(i32),
    Jsr(i32),
    JsrW(i32),
    Ret(u16),
    TableSwitch {
        default: i32,
        low: i32,
        targets: Vec<i32>,
    },
    LookupSwitch {
        default: i32,
        pairs: Vec<(i32, i32)>,
    },
    Return(RetKind),
    GetStatic(u16),
    PutStatic(u16),
    GetField(u16),
    PutField(u16),
    Invoke(InvokeKind, u16),
    InvokeDynamic(u16),
    New(u16),
    /// The `atype` code.
    NewArray(u8),
    ANewArray(u16),
    ArrayLength,
    AThrow,
    CheckCast(u16),
    InstanceOf(u16),
    MonitorEnter,
    MonitorExit,
    MultiANewArray {
        index: u16,
        dims: u8,
    },
}

fn u_at(code: &[u8], pc: usize, n: usize, op_start: usize, opcode: u8) -> Result<u32, Trap> {
    if pc + n > code.len() {
        return Err(Trap::TruncatedInstruction {
            pc: op_start,
            opcode,
        });
    }
    let mut v = 0u32;
    for &b in &code[pc..pc + n] {
        v = (v << 8) | u32::from(b);
    }
    Ok(v)
}

/// Every operand reader moves the cursor past the bytes it consumed.
fn s1(code: &[u8], pc: &mut usize, op_start: usize, opcode: u8) -> Result<i32, Trap> {
    let v = u_at(code, *pc, 1, op_start, opcode)?;
    *pc += 1;
    Ok(v as i8 as i32)
}

fn u1(code: &[u8], pc: &mut usize, op_start: usize, opcode: u8) -> Result<u16, Trap> {
    let v = u_at(code, *pc, 1, op_start, opcode)?;
    *pc += 1;
    Ok(v as u16)
}

fn s2(code: &[u8], pc: &mut usize, op_start: usize, opcode: u8) -> Result<i32, Trap> {
    let v = u_at(code, *pc, 2, op_start, opcode)?;
    *pc += 2;
    Ok(v as i16 as i32)
}

fn u2(code: &[u8], pc: &mut usize, op_start: usize, opcode: u8) -> Result<u16, Trap> {
    let v = u_at(code, *pc, 2, op_start, opcode)?;
    *pc += 2;
    Ok(v as u16)
}

fn s4(code: &[u8], pc: &mut usize, op_start: usize, opcode: u8) -> Result<i32, Trap> {
    let v = u_at(code, *pc, 4, op_start, opcode)?;
    *pc += 4;
    Ok(v as i32)
}

/// Switch operands are aligned relative to the start of the code array, not to the opcode.
fn align4(pc: &mut usize) {
    while !pc.is_multiple_of(4) {
        *pc += 1;
    }
}

/// Decode the instruction at `code[pc]`. Returns it and the pc of the next one.
///
/// `major` is the class file's major version: before 49 the reserved byte of `invokeinterface` may
/// hold anything.
pub fn decode(code: &[u8], pc: usize, major: u16) -> Result<(Ins, usize), Trap> {
    let op = *code.get(pc).ok_or(Trap::PcOutOfBounds { pc })?;
    let op_start = pc;
    let mut p = pc + 1;
    let ins = match op {
        0x00 => Ins::Nop,
        0x01 => Ins::AconstNull,
        0x02 => Ins::Iconst(-1),
        0x03 => Ins::Iconst(0),
        0x04 => Ins::Iconst(1),
        0x05 => Ins::Iconst(2),
        0x06 => Ins::Iconst(3),
        0x07 => Ins::Iconst(4),
        0x08 => Ins::Iconst(5),
        0x09 => Ins::Lconst(0),
        0x0a => Ins::Lconst(1),
        0x0b => Ins::Fconst(0.0),
        0x0c => Ins::Fconst(1.0),
        0x0d => Ins::Fconst(2.0),
        0x0e => Ins::Dconst(0.0),
        0x0f => Ins::Dconst(1.0),
        0x10 => Ins::Bipush(s1(code, &mut p, op_start, op)?),
        0x11 => Ins::Sipush(s2(code, &mut p, op_start, op)?),
        0x12 => Ins::Ldc(u1(code, &mut p, op_start, op)?),
        0x13 => Ins::LdcW(u2(code, &mut p, op_start, op)?),
        0x14 => Ins::Ldc2W(u2(code, &mut p, op_start, op)?),
        0x15..=0x19 => Ins::LoadLocal(u1(code, &mut p, op_start, op)?),
        // Four consecutive opcodes per type, one for each of the locals 0 to 3.
        0x1a..=0x2d => Ins::LoadLocal(u16::from((op - 0x1a) & 3)),
        0x2e => Ins::ArrayLoad(ArrayKind::Int),
        0x2f => Ins::ArrayLoad(ArrayKind::Long),
        0x30 => Ins::ArrayLoad(ArrayKind::Float),
        0x31 => Ins::ArrayLoad(ArrayKind::Double),
        0x32 => Ins::ArrayLoad(ArrayKind::Ref),
        0x33 => Ins::ArrayLoad(ArrayKind::Byte),
        0x34 => Ins::ArrayLoad(ArrayKind::Char),
        0x35 => Ins::ArrayLoad(ArrayKind::Short),
        0x36..=0x3a => Ins::StoreLocal(u1(code, &mut p, op_start, op)?),
        // Four consecutive opcodes per type, one for each of the locals 0 to 3.
        0x3b..=0x4e => Ins::StoreLocal(u16::from((op - 0x3b) & 3)),
        0x4f => Ins::ArrayStore(ArrayKind::Int),
        0x50 => Ins::ArrayStore(ArrayKind::Long),
        0x51 => Ins::ArrayStore(ArrayKind::Float),
        0x52 => Ins::ArrayStore(ArrayKind::Double),
        0x53 => Ins::ArrayStore(ArrayKind::Ref),
        0x54 => Ins::ArrayStore(ArrayKind::Byte),
        0x55 => Ins::ArrayStore(ArrayKind::Char),
        0x56 => Ins::ArrayStore(ArrayKind::Short),
        0x57 => Ins::Pop,
        0x58 => Ins::Pop2,
        0x59 => Ins::Dup,
        0x5a => Ins::DupX1,
        0x5b => Ins::DupX2,
        0x5c => Ins::Dup2,
        0x5d => Ins::Dup2X1,
        0x5e => Ins::Dup2X2,
        0x5f => Ins::Swap,
        0x60 => Ins::IAdd,
        0x61 => Ins::LAdd,
        0x62 => Ins::FAdd,
        0x63 => Ins::DAdd,
        0x64 => Ins::ISub,
        0x65 => Ins::LSub,
        0x66 => Ins::FSub,
        0x67 => Ins::DSub,
        0x68 => Ins::IMul,
        0x69 => Ins::LMul,
        0x6a => Ins::FMul,
        0x6b => Ins::DMul,
        0x6c => Ins::IDiv,
        0x6d => Ins::LDiv,
        0x6e => Ins::FDiv,
        0x6f => Ins::DDiv,
        0x70 => Ins::IRem,
        0x71 => Ins::LRem,
        0x72 => Ins::FRem,
        0x73 => Ins::DRem,
        0x74 => Ins::INeg,
        0x75 => Ins::LNeg,
        0x76 => Ins::FNeg,
        0x77 => Ins::DNeg,
        0x78 => Ins::IShl,
        0x79 => Ins::LShl,
        0x7a => Ins::IShr,
        0x7b => Ins::LShr,
        0x7c => Ins::IUShr,
        0x7d => Ins::LUShr,
        0x7e => Ins::IAnd,
        0x7f => Ins::LAnd,
        0x80 => Ins::IOr,
        0x81 => Ins::LOr,
        0x82 => Ins::IXor,
        0x83 => Ins::LXor,
        0x84 => {
            let idx = u1(code, &mut p, op_start, op)?;
            // The constant is signed.
            Ins::Iinc {
                idx,
                inc: s1(code, &mut p, op_start, op)?,
            }
        }
        0x85 => Ins::I2L,
        0x86 => Ins::I2F,
        0x87 => Ins::I2D,
        0x88 => Ins::L2I,
        0x89 => Ins::L2F,
        0x8a => Ins::L2D,
        0x8b => Ins::F2I,
        0x8c => Ins::F2L,
        0x8d => Ins::F2D,
        0x8e => Ins::D2I,
        0x8f => Ins::D2L,
        0x90 => Ins::D2F,
        0x91 => Ins::I2B,
        0x92 => Ins::I2C,
        0x93 => Ins::I2S,
        0x94 => Ins::LCmp,
        0x95 => Ins::FCmpL,
        0x96 => Ins::FCmpG,
        0x97 => Ins::DCmpL,
        0x98 => Ins::DCmpG,
        0x99 => Ins::If {
            cond: Cond::Eq,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9a => Ins::If {
            cond: Cond::Ne,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9b => Ins::If {
            cond: Cond::Lt,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9c => Ins::If {
            cond: Cond::Ge,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9d => Ins::If {
            cond: Cond::Gt,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9e => Ins::If {
            cond: Cond::Le,
            target: s2(code, &mut p, op_start, op)?,
        },
        0x9f => Ins::IfICmp {
            cond: Cond::Eq,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa0 => Ins::IfICmp {
            cond: Cond::Ne,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa1 => Ins::IfICmp {
            cond: Cond::Lt,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa2 => Ins::IfICmp {
            cond: Cond::Ge,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa3 => Ins::IfICmp {
            cond: Cond::Gt,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa4 => Ins::IfICmp {
            cond: Cond::Le,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa5 => Ins::IfAcmp {
            ne: false,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa6 => Ins::IfAcmp {
            ne: true,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xa7 => Ins::Goto(s2(code, &mut p, op_start, op)?),
        0xa8 => Ins::Jsr(s2(code, &mut p, op_start, op)?),
        0xa9 => Ins::Ret(u1(code, &mut p, op_start, op)?),
        0xaa => {
            align4(&mut p);
            let default = s4(code, &mut p, op_start, op)?;
            let low = s4(code, &mut p, op_start, op)?;
            let high = s4(code, &mut p, op_start, op)?;
            if high < low {
                return Err(Trap::BadSwitchTable {
                    pc: op_start,
                    reason: "high < low",
                });
            }
            // `high - low` can overflow an `i32`.
            let span = i64::from(high) - i64::from(low) + 1;
            let count = u32::try_from(span).map_err(|_| Trap::BadSwitchTable {
                pc: op_start,
                reason: "table too large",
            })?;
            // Check the count against the code that is left before allocating for it.
            let remaining = code.len().saturating_sub(p);
            if usize::try_from(count).ok() > Some(remaining / 4) {
                return Err(Trap::BadSwitchTable {
                    pc: op_start,
                    reason: "target count overruns code array",
                });
            }
            let mut targets = Vec::with_capacity(count as usize);
            for _ in 0..count {
                targets.push(s4(code, &mut p, op_start, op)?);
            }
            Ins::TableSwitch { default, low, targets }
        }
        0xab => {
            align4(&mut p);
            let default = s4(code, &mut p, op_start, op)?;
            let npairs_i = s4(code, &mut p, op_start, op)?;
            let npairs = u32::try_from(npairs_i).map_err(|_| Trap::BadSwitchTable {
                pc: op_start,
                reason: "negative pair count",
            })?;
            // Check the count against the code that is left before allocating for it.
            let remaining = code.len().saturating_sub(p);
            if usize::try_from(npairs).ok() > Some(remaining / 8) {
                return Err(Trap::BadSwitchTable {
                    pc: op_start,
                    reason: "pair count overruns code array",
                });
            }
            let mut pairs = Vec::with_capacity(npairs as usize);
            for _ in 0..npairs {
                let k = s4(code, &mut p, op_start, op)?;
                let t = s4(code, &mut p, op_start, op)?;
                pairs.push((k, t));
            }
            Ins::LookupSwitch { default, pairs }
        }
        0xc6 => Ins::IfNull {
            non: false,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xc7 => Ins::IfNull {
            non: true,
            target: s2(code, &mut p, op_start, op)?,
        },
        0xc8 => Ins::GotoW(s4(code, &mut p, op_start, op)?),
        0xc9 => Ins::JsrW(s4(code, &mut p, op_start, op)?),
        0xac => Ins::Return(RetKind::Int),
        0xad => Ins::Return(RetKind::Long),
        0xae => Ins::Return(RetKind::Float),
        0xaf => Ins::Return(RetKind::Double),
        0xb0 => Ins::Return(RetKind::Ref),
        0xb1 => Ins::Return(RetKind::Void),
        0xb2 => Ins::GetStatic(u2(code, &mut p, op_start, op)?),
        0xb3 => Ins::PutStatic(u2(code, &mut p, op_start, op)?),
        0xb4 => Ins::GetField(u2(code, &mut p, op_start, op)?),
        0xb5 => Ins::PutField(u2(code, &mut p, op_start, op)?),
        0xb6 => Ins::Invoke(InvokeKind::Virtual, u2(code, &mut p, op_start, op)?),
        0xb7 => Ins::Invoke(InvokeKind::Special, u2(code, &mut p, op_start, op)?),
        0xb8 => Ins::Invoke(InvokeKind::Static, u2(code, &mut p, op_start, op)?),
        0xb9 => {
            let idx = u2(code, &mut p, op_start, op)?;
            let _count = u1(code, &mut p, op_start, op)?;
            let reserved = u1(code, &mut p, op_start, op)?;
            if major >= 49 && reserved != 0 {
                return Err(Trap::TruncatedInstruction {
                    pc: op_start,
                    opcode: op,
                });
            }
            Ins::Invoke(InvokeKind::Interface, idx)
        }
        0xba => {
            let idx = u2(code, &mut p, op_start, op)?;
            if u2(code, &mut p, op_start, op)? != 0 || u2(code, &mut p, op_start, op)? != 0 {
                return Err(Trap::TruncatedInstruction {
                    pc: op_start,
                    opcode: op,
                });
            }
            Ins::InvokeDynamic(idx)
        }
        0xbb => Ins::New(u2(code, &mut p, op_start, op)?),
        0xbc => {
            let at = u1(code, &mut p, op_start, op)?;
            Ins::NewArray(at as u8)
        }
        0xbd => Ins::ANewArray(u2(code, &mut p, op_start, op)?),
        0xbe => Ins::ArrayLength,
        0xbf => Ins::AThrow,
        0xc0 => Ins::CheckCast(u2(code, &mut p, op_start, op)?),
        0xc1 => Ins::InstanceOf(u2(code, &mut p, op_start, op)?),
        0xc2 => Ins::MonitorEnter,
        0xc3 => Ins::MonitorExit,
        0xc5 => {
            let idx = u2(code, &mut p, op_start, op)?;
            let dims = u1(code, &mut p, op_start, op)?;
            if dims == 0 {
                return Err(Trap::TruncatedInstruction {
                    pc: op_start,
                    opcode: op,
                });
            }
            Ins::MultiANewArray { index: idx, dims: dims as u8 }
        }
        0xc4 => {
            let inner = *code
                .get(p)
                .ok_or(Trap::TruncatedInstruction {
                    pc: op_start,
                    opcode: op,
                })?;
            p += 1;
            match inner {
                0x15..=0x19 => Ins::LoadLocal(u2(code, &mut p, op_start, op)?),
                0x36..=0x3a => Ins::StoreLocal(u2(code, &mut p, op_start, op)?),
                0x84 => {
                    let idx = u2(code, &mut p, op_start, op)?;
                    Ins::Iinc {
                        idx,
                        inc: s2(code, &mut p, op_start, op)?,
                    }
                }
                0xa9 => Ins::Ret(u2(code, &mut p, op_start, op)?),
                other => {
                    return Err(Trap::InvalidOpcode {
                        pc: p - 1,
                        opcode: other,
                    })
                }
            }
        }
        _ => return Err(Trap::InvalidOpcode { pc: op_start, opcode: op }),
    };
    if p > code.len() {
        return Err(Trap::TruncatedInstruction {
            pc: op_start,
            opcode: op,
        });
    }
    Ok((ins, p))
}
