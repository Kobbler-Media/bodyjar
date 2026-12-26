//! Builds method bodies for generated classes, with labels for branches. Constant pool indexes come
//! from [`ClassBuilder`][bdj_corelib::emitter::ClassBuilder].

use bdj_corelib::emitter::CodeBody;
use std::collections::HashMap;

const ACONST_NULL: u8 = 0x01;
const ICONST_0: u8 = 0x03;
const LCONST_0: u8 = 0x09;
const ILOAD_0: u8 = 0x1a;
const ILOAD_1: u8 = 0x1b;
const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const ISTORE_1: u8 = 0x3c;
const ASTORE_2: u8 = 0x4d;
const POP: u8 = 0x57;
const DUP: u8 = 0x59;
const IFEQ: u8 = 0x99;
const IF_ICMPLT: u8 = 0xa1;
const GOTO: u8 = 0xa7;
const GETSTATIC: u8 = 0xb2;
const GETFIELD: u8 = 0xb4;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const NEW: u8 = 0xbb;
const AATHROW: u8 = 0xbf;
const LDC: u8 = 0x12;
const LDC_W: u8 = 0x13;
const IRETURN: u8 = 0xac;
const RETURN: u8 = 0xb1;

#[derive(Default)]
pub struct Body {
    bytes: Vec<u8>,
    labels: HashMap<String, usize>,
    /// The position of a branch opcode and the label it goes to.
    pending: Vec<(usize, String)>,
}

impl Body {
    pub fn new() -> Body {
        Body::default()
    }

    pub fn op(&mut self, b: u8) -> &mut Body {
        self.bytes.push(b);
        self
    }

    pub fn u16(&mut self, v: u16) -> &mut Body {
        self.bytes.extend_from_slice(&v.to_be_bytes());
        self
    }

    pub fn u8(&mut self, v: u8) -> &mut Body {
        self.bytes.push(v);
        self
    }

    pub fn label(&mut self, name: &str) -> &mut Body {
        self.labels.insert(name.to_string(), self.bytes.len());
        self
    }

    /// `ldc`, or `ldc_w` for an index above 255.
    pub fn ldc(&mut self, idx: u16) -> &mut Body {
        if idx <= 0xff {
            self.bytes.push(LDC);
            self.bytes.push(idx as u8);
        } else {
            self.op(LDC_W).u16(idx);
        }
        self
    }

    pub fn aconst_null(&mut self) -> &mut Body {
        self.op(ACONST_NULL)
    }
    pub fn dup(&mut self) -> &mut Body {
        self.op(DUP)
    }
    pub fn pop(&mut self) -> &mut Body {
        self.op(POP)
    }
    pub fn iconst_0(&mut self) -> &mut Body {
        self.op(ICONST_0)
    }
    pub fn lconst_0(&mut self) -> &mut Body {
        self.op(LCONST_0)
    }
    pub fn ireturn(&mut self) -> &mut Body {
        self.op(IRETURN)
    }
    pub fn ret(&mut self) -> &mut Body {
        self.op(RETURN)
    }

    pub fn athrow(&mut self) -> &mut Body {
        self.op(AATHROW)
    }
    pub fn aload_0(&mut self) -> &mut Body {
        self.op(ALOAD_0)
    }
    pub fn aload_1(&mut self) -> &mut Body {
        self.op(ALOAD_1)
    }
    pub fn aload_2(&mut self) -> &mut Body {
        self.op(ALOAD_2)
    }
    pub fn astore_2(&mut self) -> &mut Body {
        self.op(ASTORE_2)
    }
    pub fn istore_1(&mut self) -> &mut Body {
        self.op(ISTORE_1)
    }
    pub fn iload_0(&mut self) -> &mut Body {
        self.op(ILOAD_0)
    }
    pub fn iload_1(&mut self) -> &mut Body {
        self.op(ILOAD_1)
    }

    /// `new`, named so because [`Body::new`] is the constructor.
    pub fn op_new(&mut self, class_idx: u16) -> &mut Body {
        self.op(NEW).u16(class_idx)
    }

    pub fn getstatic(&mut self, idx: u16) -> &mut Body {
        self.op(GETSTATIC).u16(idx)
    }
    pub fn getfield(&mut self, idx: u16) -> &mut Body {
        self.op(GETFIELD).u16(idx)
    }
    pub fn invokevirtual(&mut self, idx: u16) -> &mut Body {
        self.op(INVOKEVIRTUAL).u16(idx)
    }
    pub fn invokespecial(&mut self, idx: u16) -> &mut Body {
        self.op(INVOKESPECIAL).u16(idx)
    }
    pub fn invokestatic(&mut self, idx: u16) -> &mut Body {
        self.op(INVOKESTATIC).u16(idx)
    }

    pub fn goto(&mut self, label: &str) -> &mut Body {
        let at = self.bytes.len();
        self.op(GOTO).u16(0);
        self.pending.push((at, label.to_string()));
        self
    }

    fn branch(&mut self, opcode: u8, label: &str) -> &mut Body {
        let at = self.bytes.len();
        self.op(opcode).u16(0);
        self.pending.push((at, label.to_string()));
        self
    }

    pub fn ifeq(&mut self, label: &str) -> &mut Body {
        self.branch(IFEQ, label)
    }
    pub fn if_icmplt(&mut self, label: &str) -> &mut Body {
        self.branch(IF_ICMPLT, label)
    }

    /// Resolve the labels. Panics when a branch names an unknown label.
    pub fn build(self, max_stack: u16, max_locals: u16) -> CodeBody {
        let mut bytes = self.bytes;
        for (at, label) in &self.pending {
            let target = *self
                .labels
                .get(label)
                .unwrap_or_else(|| panic!("unresolved label {label}"));
            // A branch offset counts from the opcode, not from its operand.
            let offset = (target as i32 - *at as i32) as i16;
            bytes[*at + 1..*at + 3].copy_from_slice(&offset.to_be_bytes());
        }
        CodeBody::new(bytes, max_stack, max_locals)
    }

    /// The current position, as used in exception table rows.
    pub fn pos(&self) -> u16 {
        self.bytes.len() as u16
    }
}