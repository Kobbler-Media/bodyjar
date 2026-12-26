//! Field and method descriptors parsed into types.

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// `V`, valid only as a return type. The parser also accepts it elsewhere.
    Void,
    /// `Z`
    Boolean,
    Char,
    Byte,
    Short,
    Int,
    Float,
    Long,
    /// `D`
    Double,
    /// `Lsome/pkg/Class;`
    Object {
        /// The full descriptor, including the `L` and `;`.
        descriptor: String,
    },
    /// An array, such as `[I` for `int[]`.
    Array {
        component: Box<Type>,
    },
}

impl Type {
    pub fn parse(descriptor: &str) -> Result<Self> {
        let bytes = descriptor.as_bytes();
        if bytes.is_empty() {
            return Err(Error::InvalidDescriptor {
                descriptor: descriptor.to_string(),
                reason: "empty descriptor",
            });
        }
        let mut depth = 0usize;
        while depth < bytes.len() && bytes[depth] == b'[' {
            depth += 1;
        }
        if depth == bytes.len() {
            return Err(Error::InvalidDescriptor {
                descriptor: descriptor.to_string(),
                reason: "array descriptor with no component type",
            });
        }
        let base = match bytes[depth] {
            b'V' => Type::Void,
            b'Z' => Type::Boolean,
            b'C' => Type::Char,
            b'B' => Type::Byte,
            b'S' => Type::Short,
            b'I' => Type::Int,
            b'F' => Type::Float,
            b'J' => Type::Long,
            b'D' => Type::Double,
            b'L' => {
                let rest = &descriptor[depth..];
                let end = rest.find(';').ok_or_else(|| Error::InvalidDescriptor {
                    descriptor: descriptor.to_string(),
                    reason: "object descriptor missing ';'",
                })?;
                if end + 1 != rest.len() {
                    return Err(Error::InvalidDescriptor {
                        descriptor: descriptor.to_string(),
                        reason: "trailing characters after object type",
                    });
                }
                Type::Object {
                    descriptor: rest.to_string(),
                }
            }
            b'(' => {
                return Err(Error::InvalidDescriptor {
                    descriptor: descriptor.to_string(),
                    reason: "field descriptor must not be a method descriptor",
                })
            }
            _ => {
                return Err(Error::InvalidDescriptor {
                    descriptor: descriptor.to_string(),
                    reason: "unknown base type character",
                })
            }
        };
        let mut ty = base;
        for _ in 0..depth {
            ty = Type::Array {
                component: Box::new(ty),
            };
        }
        Ok(ty)
    }

    /// Appends this type's descriptor to `out`.
    pub fn to_descriptor(&self, out: &mut String) {
        match self {
            Type::Void => out.push('V'),
            Type::Boolean => out.push('Z'),
            Type::Char => out.push('C'),
            Type::Byte => out.push('B'),
            Type::Short => out.push('S'),
            Type::Int => out.push('I'),
            Type::Float => out.push('F'),
            Type::Long => out.push('J'),
            Type::Double => out.push('D'),
            Type::Object { descriptor } => out.push_str(descriptor),
            Type::Array { component } => {
                out.push('[');
                component.to_descriptor(out);
            }
        }
    }

    pub fn descriptor_string(&self) -> String {
        let mut s = String::new();
        self.to_descriptor(&mut s);
        s
    }

    /// Slots a value takes on the operand stack: 2 for `long` and `double`, otherwise 1.
    pub fn stack_slots(&self) -> u8 {
        match self {
            Type::Long | Type::Double => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDescriptor {
    params: Vec<Type>,
    ret: Type,
}

impl MethodDescriptor {
    /// Parses a method descriptor such as `(IJ[Ljava/lang/Object;)V`.
    pub fn parse(descriptor: &str) -> Result<MemberDescriptor> {
        if !descriptor.starts_with('(') {
            return Err(Error::InvalidDescriptor {
                descriptor: descriptor.to_string(),
                reason: "method descriptor must start with '('",
            });
        }
        let bytes = descriptor.as_bytes();
        let close = find_close_paren(descriptor).ok_or_else(|| Error::InvalidDescriptor {
            descriptor: descriptor.to_string(),
            reason: "method descriptor missing ')'",
        })?;
        let ret = Type::parse(&descriptor[close + 1..])?;

        let mut params = Vec::new();
        let mut i = 1usize;
        while i < close {
            let mut j = i;
            let mut depth = 0usize;
            while j < close && bytes[j] == b'[' {
                depth += 1;
                j += 1;
            }
            if j >= close {
                return Err(Error::InvalidDescriptor {
                    descriptor: descriptor.to_string(),
                    reason: "trailing '[' in parameter list",
                });
            }
            let t = if bytes[j] == b'L' {
                let rest = &descriptor[j..];
                let end = rest
                    .find(';')
                    .ok_or_else(|| Error::InvalidDescriptor {
                        descriptor: descriptor.to_string(),
                        reason: "object parameter missing ';'",
                    })?;
                if j + end >= close {
                    return Err(Error::InvalidDescriptor {
                        descriptor: descriptor.to_string(),
                        reason: "object parameter runs past ')'",
                    });
                }
                let mut t = Type::parse(&descriptor[j..j + end + 1])?;
                for _ in 0..depth {
                    t = Type::Array { component: Box::new(t) };
                }
                i = j + end + 1;
                t
            } else if matches!(
                bytes[j],
                b'V' | b'Z' | b'C' | b'B' | b'S' | b'I' | b'F' | b'J' | b'D'
            ) {
                let mut t = Type::parse(&descriptor[j..j + 1])?;
                for _ in 0..depth {
                    t = Type::Array { component: Box::new(t) };
                }
                i = j + 1;
                t
            } else {
                return Err(Error::InvalidDescriptor {
                    descriptor: descriptor.to_string(),
                    reason: "unknown parameter base type character",
                });
            };
            params.push(t);
        }
        Ok(MemberDescriptor::Method(MethodDescriptor { params, ret }))
    }

    pub fn params(&self) -> &[Type] {
        &self.params
    }

    pub fn ret(&self) -> &Type {
        &self.ret
    }

    /// Slots the parameters take, without the receiver. A malformed class can exceed the 255 that
    /// the JVMS allows.
    pub fn param_slots(&self) -> usize {
        self.params
            .iter()
            .map(|t| usize::from(t.stack_slots()))
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberDescriptor {
    Field(Type),
    Method(MethodDescriptor),
}

impl MemberDescriptor {
    /// Parses a descriptor as a method when it starts with `(`, otherwise as a field.
    pub fn parse(descriptor: &str) -> Result<Self> {
        if descriptor.starts_with('(') {
            MethodDescriptor::parse(descriptor)
        } else {
            Type::parse(descriptor).map(MemberDescriptor::Field)
        }
    }
}

/// Skips class names, which may contain a `)`.
fn find_close_paren(descriptor: &str) -> Option<usize> {
    let mut in_object = false;
    for (i, &b) in descriptor.as_bytes().iter().enumerate() {
        match b {
            b'L' => in_object = true,
            b';' => in_object = false,
            b')' if !in_object => return Some(i),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives() {
        assert_eq!(Type::parse("I").unwrap(), Type::Int);
        assert_eq!(Type::parse("V").unwrap(), Type::Void);
        assert_eq!(
            Type::parse("Ljava/lang/String;").unwrap(),
            Type::Object {
                descriptor: "Ljava/lang/String;".into()
            }
        );
    }

    #[test]
    fn arrays() {
        assert_eq!(
            Type::parse("[I").unwrap(),
            Type::Array {
                component: Box::new(Type::Int)
            }
        );
        assert_eq!(
            Type::parse("[[Ljava/lang/Object;").unwrap(),
            Type::Array {
                component: Box::new(Type::Array {
                    component: Box::new(Type::Object {
                        descriptor: "Ljava/lang/Object;".into()
                    })
                })
            }
        );
        assert!(Type::parse("[[[").is_err());
    }

    #[test]
    fn bad_descriptors() {
        assert!(Type::parse("").is_err());
        assert!(Type::parse("Q").is_err());
        assert!(Type::parse("(I)V").is_err());
        assert!(Type::parse("Lfoo").is_err());
        assert!(Type::parse("LFoo;)V").is_err());
    }

    #[test]
    fn method_descriptors() {
        let md = match MethodDescriptor::parse("()V").unwrap() {
            MemberDescriptor::Method(md) => md,
            _ => panic!("expected method"),
        };
        assert!(md.params().is_empty());
        assert_eq!(*md.ret(), Type::Void);

        let md = match MethodDescriptor::parse("([IJ[Ljava/lang/String;D)Z").unwrap() {
            MemberDescriptor::Method(md) => md,
            _ => panic!("expected method"),
        };
        assert_eq!(
            md.params(),
            &[
                Type::Array {
                    component: Box::new(Type::Int)
                },
                Type::Long,
                Type::Array {
                    component: Box::new(Type::Object {
                        descriptor: "Ljava/lang/String;".into()
                    })
                },
                Type::Double,
            ]
        );
        assert_eq!(*md.ret(), Type::Boolean);
        assert_eq!(md.param_slots(), 6);

        assert!(MethodDescriptor::parse("I)V").is_err());
        assert!(MethodDescriptor::parse("(I").is_err());
        assert!(MethodDescriptor::parse("([").is_err());
        assert!(MethodDescriptor::parse("()").is_err());
    }

    #[test]
    fn param_slots_no_u8_overflow() {
        let d = format!("({})V", "J".repeat(128));
        match MethodDescriptor::parse(&d).unwrap() {
            MemberDescriptor::Method(md) => {
                assert_eq!(md.params().len(), 128);
                assert_eq!(md.param_slots(), 256);
            }
            _ => panic!("expected method"),
        }
        let mut d = String::from("(");
        for _ in 0..100 {
            d.push('J');
        }
        for _ in 0..100 {
            d.push('I');
        }
        d.push_str(")V");
        match MethodDescriptor::parse(&d).unwrap() {
            MemberDescriptor::Method(md) => assert_eq!(md.param_slots(), 300),
            _ => panic!("expected method"),
        }
    }

    #[test]
    fn descriptor_string_roundtrip() {
        for d in ["I", "[I", "[[Ljava/lang/Object;", "Ljava/lang/String;"] {
            assert_eq!(Type::parse(d).unwrap().descriptor_string(), d);
        }
    }

    #[test]
    fn member_classification() {
        assert!(matches!(
            MemberDescriptor::parse("I").unwrap(),
            MemberDescriptor::Field(Type::Int)
        ));
        assert!(matches!(
            MemberDescriptor::parse("()V").unwrap(),
            MemberDescriptor::Method(_)
        ));
    }
}