//! The fast tier's instruction format: fixed 16-byte register operations.
//!
//! `a`, `b`, `c` name registers unless a comment says otherwise; `imm` holds a constant, a branch,
//! an inline cache or a pointer, depending on the opcode. Resolution rewrites `code` and `imm` in
//! place.

/// Suffixes: `K` = right operand is a constant; `I/L/F/D` = operand type.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[repr(u16)]
pub(super) enum Opc {
    // a = b
    Mov,
    // a = imm
    Const,

    // a = b op c
    AddI, SubI, MulI, DivI, RemI, AndI, OrI, XorI, ShlI, ShrI, UshrI,
    AddL, SubL, MulL, DivL, RemL, AndL, OrL, XorL, ShlL, ShrL, UshrL,
    AddF, SubF, MulF, DivF, RemF,
    AddD, SubD, MulD, DivD, RemD,
    CmpL,
    // imm = result for an unordered pair
    CmpF, CmpD,

    // a = b op imm (division constants are non-zero)
    AddIK, MulIK, DivIK, RemIK, AndIK, OrIK, XorIK, ShlIK, ShrIK, UshrIK,
    AddLK, MulLK, DivLK, RemLK, AndLK, OrLK, XorLK, ShlLK, ShrLK, UshrLK,
    AddFK, SubFK, MulFK, DivFK,
    AddDK, SubDK, MulDK, DivDK,

    // a = op b
    NegI, NegL, NegF, NegD,
    I2L, I2F, I2D, L2I, L2F, L2D, F2I, F2L, F2D, D2I, D2L, D2F, I2B, I2C, I2S,

    // imm = Jump
    Jmp,
    // compare a with b (int, or two references)
    JEq, JNe, JLt, JGe, JGt, JLe,
    // compare a with the i16 in c
    JEqK, JNeK, JLtK, JGeK, JGtK, JLeK,
    // compare longs a and b
    JEqL, JNeL, JLtL, JGeL, JGtL, JLeL,
    // compare a and b; c = FloatTest
    JF, JD,
    // a = key, imm = switch table index
    Switch,

    // a = b[c]; imm = expected array class id
    LoadI, LoadL, LoadB, LoadZ, LoadC, LoadS, LoadA,
    // b[c] = a; imm = expected array class id (StoreA: and value class id)
    StoreI, StoreL, StoreB, StoreZ, StoreC, StoreS, StoreA,
    // a = b.length; imm = last seen array class id
    ArrLen,

    // a = b.field or b.field = a; c = constant-pool index, imm = (class id, offset)
    Get32, Get64, Put32, Put64,
    // unresolved statics: a = register, c = constant-pool index
    GetStatic, PutStatic,
    // resolved: imm = cell pointer
    GetCell, PutCell, GetCellRef, PutCellRef,

    // Calls: a = result register, b = argument count, c = constant-pool index;
    // CallArgs words follow. imm = Callee pointer once resolved.
    InvokeVirtual, InvokeSpecial, InvokeStatic, InvokeInterface,
    // resolved: fixed target / target valid for the class id in CallArgs
    CallFixed, CallCached,

    RetVoid,
    // return a
    Ret,

    // a = new object; c = constant-pool index
    New,
    // imm = NewClass pointer
    NewFast,
    // a = new array of b elements; c = element type code or constant-pool index
    NewArray, ANewArray,
    // a = new multi-dimensional array; b = dimensions, c = constant-pool index, imm = first
    // register
    MultiNewArray,

    // a = b, checked; c = constant-pool index, imm = last accepted class id
    CheckCast,
    // a = b instanceof; c = constant-pool index, imm = (last yes, last no) class ids
    InstanceOf,

    // a = string or class constant; c = constant-pool index
    Ldc,
    // operand in a
    Throw, MonitorEnter, MonitorExit,
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
pub(super) struct Op {
    /// An [`Opc`], except in the argument words after a call.
    code: u16,
    pub(super) a: u16,
    pub(super) b: u16,
    pub(super) c: u16,
    pub(super) imm: u64,
}

impl Op {
    pub(super) fn new(code: Opc, a: u16, b: u16, c: u16, imm: u64) -> Op {
        Op { code: code as u16, a, b, c, imm }
    }

    /// Two argument words' worth of register numbers after a call.
    pub(super) fn words(w: [u16; 8]) -> Op {
        let tail = [w[4], w[5], w[6], w[7]];
        Op { code: w[0], a: w[1], b: w[2], c: w[3], imm: u64::from_ne_bytes(bytes_of(tail)) }
    }

    /// # Safety
    /// `self` must be an instruction, not an argument word: only those hold an
    /// `Opc` discriminant in `code`.
    #[inline(always)]
    #[allow(unsafe_code)]
    pub(super) unsafe fn opc(&self) -> Opc {
        std::mem::transmute::<u16, Opc>(self.code)
    }

    pub(super) fn is(&self, code: Opc) -> bool {
        self.code == code as u16
    }

    pub(super) fn set(&mut self, code: Opc, imm: u64) {
        self.code = code as u16;
        self.imm = imm;
    }

    #[inline(always)]
    pub(super) fn lo(&self) -> u32 {
        self.imm as u32
    }

    #[inline(always)]
    pub(super) fn hi(&self) -> u32 {
        (self.imm >> 32) as u32
    }
}

fn bytes_of(w: [u16; 4]) -> [u8; 8] {
    let mut out = [0; 8];
    for (o, v) in out.as_chunks_mut::<2>().0.iter_mut().zip(w) {
        *o = v.to_ne_bytes();
    }
    out
}

pub(super) fn pair(lo: u32, hi: u32) -> u64 {
    u64::from(lo) | u64::from(hi) << 32
}

/// The words after a call: the class id an inline cache is valid for, then the
/// argument registers, running on into further words as needed.
#[repr(C)]
pub(super) struct CallArgs {
    pub(super) class: u32,
    pub(super) regs: [u16; 6],
}

/// Instruction words following a call with `n` arguments.
#[inline(always)]
pub(super) const fn arg_words(n: usize) -> usize {
    (n + 9) / 8
}

/// A branch packed into `imm`: relative target plus the source instructions charged on each edge
/// (see `Template::entry_cost`).
#[derive(Copy, Clone)]
pub(super) struct Jump(pub(super) u64);

impl Jump {
    pub(super) fn new(rel: i32, taken: u16, fall: u16) -> Jump {
        Jump(u64::from(rel as u32) | u64::from(taken) << 32 | u64::from(fall) << 48)
    }

    #[inline(always)]
    pub(super) fn rel(self) -> isize {
        self.0 as i32 as isize
    }

    #[inline(always)]
    pub(super) fn taken(self) -> i64 {
        (self.0 >> 32 & 0xffff) as i64
    }

    #[inline(always)]
    pub(super) fn fall(self) -> i64 {
        (self.0 >> 48) as i64
    }
}

/// A fused `fcmp/dcmp` + `if`: which orderings take the branch.
#[derive(Copy, Clone)]
pub(super) struct FloatTest(pub(super) u16);

impl FloatTest {
    const LESS: u16 = 1;
    const EQUAL: u16 = 2;
    const GREATER: u16 = 4;
    const UNORDERED: u16 = 8;

    /// `cond` applied to a comparison that yields `nan` when unordered.
    pub(super) fn new(cond: crate::decoder::Cond, nan: i32) -> FloatTest {
        use crate::decoder::Cond;
        let holds = |v: i32| match cond {
            Cond::Eq => v == 0,
            Cond::Ne => v != 0,
            Cond::Lt => v < 0,
            Cond::Ge => v >= 0,
            Cond::Gt => v > 0,
            Cond::Le => v <= 0,
        };
        let bit = |v, b| if holds(v) { b } else { 0 };
        FloatTest(
            bit(-1, FloatTest::LESS)
                | bit(0, FloatTest::EQUAL)
                | bit(1, FloatTest::GREATER)
                | bit(nan, FloatTest::UNORDERED),
        )
    }

    pub(super) fn negate(self) -> FloatTest {
        FloatTest(self.0 ^ 15)
    }

    #[inline(always)]
    pub(super) fn holds<T: PartialOrd>(self, a: T, b: T) -> bool {
        let is = if a < b {
            FloatTest::LESS
        } else if a > b {
            FloatTest::GREATER
        } else if a == b {
            FloatTest::EQUAL
        } else {
            FloatTest::UNORDERED
        };
        self.0 & is != 0
    }
}

const _: () = assert!(size_of::<Op>() == 16 && size_of::<CallArgs>() == 16);
