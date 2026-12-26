use super::dict::small_int;
use super::index::Index;
use super::path::{Segment, Subpath};
use super::variations::Variations;
use super::{Version, MAX_CFF2_STACK};
use crate::font::sfnt::{i16_at, u32_at, FontError};

/// Adobe TN 5177, Appendix B.
const MAX_CFF1_STACK: usize = 48;
const MAX_SUBR_DEPTH: usize = 10;
/// Bounds nested subroutine calls, whose work grows exponentially with depth.
const MAX_TOKENS: usize = 1 << 18;

pub struct Scope<'t> {
    pub version: Version,
    pub table: &'t [u8],
    pub char_strings: Index,
    pub global_subrs: Index,
    pub local_subrs: Index,
    pub variations: &'t Variations,
    /// The variation data entry in force until `vsindex` names another.
    pub variation_entry: usize,
    /// Resolves a `seac` StandardEncoding code to a glyph index.
    pub seac_glyph: &'t dyn Fn(u8) -> Result<usize, FontError>,
}

/// Runs glyph `gid`'s charstring and returns its subpaths in font units.
pub fn interpret(scope: &Scope<'_>, gid: usize) -> Result<Vec<Subpath>, FontError> {
    let mut machine = Machine {
        scope,
        stack: Vec::with_capacity(MAX_CFF1_STACK),
        subpaths: Vec::new(),
        x: 0.0,
        y: 0.0,
        open: false,
        // CFF2 charstrings carry no width.
        width_seen: scope.version == Version::Cff2,
        stems: 0,
        tokens: 0,
        in_seac: false,
        variation_entry: scope.variation_entry,
    };
    machine.glyph(gid)?;
    Ok(machine.subpaths)
}

#[derive(PartialEq)]
enum Flow {
    Return,
    EndChar,
}

struct Machine<'s> {
    scope: &'s Scope<'s>,
    stack: Vec<f64>,
    subpaths: Vec<Subpath>,
    x: f64,
    y: f64,
    open: bool,
    width_seen: bool,
    stems: usize,
    tokens: usize,
    in_seac: bool,
    variation_entry: usize,
}

fn operands(operator: &str) -> FontError {
    FontError(format!("CFF {operator} operand count"))
}

impl Machine<'_> {
    fn glyph(&mut self, gid: usize) -> Result<(), FontError> {
        let code = self.scope.char_strings.get(self.scope.table, gid)?;
        match self.run(code, 0)? {
            Flow::EndChar => Ok(()),
            Flow::Return if self.scope.version == Version::Cff2 => Ok(()),
            Flow::Return => Err(FontError("CFF charstring without endchar".into())),
        }
    }

    fn run(&mut self, code: &[u8], depth: usize) -> Result<Flow, FontError> {
        let mut at = 0;
        while let Some(&b0) = code.get(at) {
            self.tokens += 1;
            if self.tokens > MAX_TOKENS {
                return Err(FontError("CFF charstring too long".into()));
            }
            at += 1;
            match b0 {
                28 => {
                    self.push(f64::from(i16_at(code, at)?))?;
                    at += 2;
                }
                255 => {
                    self.push(f64::from(u32_at(code, at)? as i32) / 65536.0)?;
                    at += 4;
                }
                32..=254 => {
                    let (value, len) = small_int(b0, code.get(at).copied())?;
                    self.push(f64::from(value))?;
                    at += len - 1;
                }
                1 | 3 | 18 | 23 => self.count_stems()?,
                19 | 20 => {
                    self.count_stems()?;
                    at += self.stems.div_ceil(8);
                    if at > code.len() {
                        return Err(FontError("CFF hint mask truncated".into()));
                    }
                }
                10 | 29 => {
                    let subrs = match b0 {
                        10 => self.scope.local_subrs,
                        _ => self.scope.global_subrs,
                    };
                    if self.call(subrs, depth)? == Flow::EndChar {
                        return Ok(Flow::EndChar);
                    }
                }
                11 => return Ok(Flow::Return),
                15 | 16 if self.scope.version == Version::Cff2 => self.vary(b0)?,
                14 if self.scope.version == Version::Cff1 => {
                    self.end_char()?;
                    return Ok(Flow::EndChar);
                }
                12 => {
                    let escape = code.get(at).copied();
                    at += 1;
                    self.flex(escape)?;
                }
                _ => self.draw(b0)?,
            }
        }
        Ok(Flow::Return)
    }

    fn push(&mut self, value: f64) -> Result<(), FontError> {
        let limit = match self.scope.version {
            Version::Cff1 => MAX_CFF1_STACK,
            Version::Cff2 => MAX_CFF2_STACK,
        };
        if self.stack.len() == limit {
            return Err(FontError("CFF operand stack overflow".into()));
        }
        self.stack.push(value);
        Ok(())
    }

    /// `vsindex` and `blend`.
    fn vary(&mut self, operator: u8) -> Result<(), FontError> {
        if operator == 16 {
            return self
                .scope
                .variations
                .blend(self.variation_entry, &mut self.stack);
        }
        match std::mem::take(&mut self.stack)[..] {
            [entry] if entry >= 0.0 => self.variation_entry = entry as usize,
            _ => return Err(operands("vsindex")),
        }
        Ok(())
    }

    /// The first stack-clearing operator may carry the glyph width below its
    /// own operands.
    fn take_width(&mut self, present: bool) {
        if present && !self.width_seen {
            self.stack.remove(0);
        }
        self.width_seen = true;
    }

    fn count_stems(&mut self) -> Result<(), FontError> {
        self.take_width(self.stack.len() % 2 == 1);
        if self.stack.len() % 2 == 1 {
            return Err(operands("stem hint"));
        }
        self.stems += self.stack.len() / 2;
        self.stack.clear();
        Ok(())
    }

    fn call(&mut self, subrs: Index, depth: usize) -> Result<Flow, FontError> {
        if depth == MAX_SUBR_DEPTH {
            return Err(FontError("CFF subroutines nested too deeply".into()));
        }
        let bias = match subrs.len() {
            0..=1239 => 107,
            1240..=33899 => 1131,
            _ => 32768,
        };
        let operand = self.stack.pop().ok_or_else(|| operands("callsubr"))?;
        let index = usize::try_from(operand as i64 + bias)
            .map_err(|_| FontError("CFF subroutine index negative".into()))?;
        self.run(subrs.get(self.scope.table, index)?, depth + 1)
    }

    fn end_char(&mut self) -> Result<(), FontError> {
        self.take_width(matches!(self.stack.len(), 1 | 5));
        self.open = false;
        match std::mem::take(&mut self.stack)[..] {
            [] => Ok(()),
            [dx, dy, base, accent] if !self.in_seac => {
                self.in_seac = true;
                self.component(base, 0.0, 0.0)?;
                self.component(accent, dx, dy)
            }
            _ => Err(operands("endchar")),
        }
    }

    fn component(&mut self, code: f64, x: f64, y: f64) -> Result<(), FontError> {
        if !(0.0..=255.0).contains(&code) {
            return Err(FontError(format!("CFF seac code {code}")));
        }
        (self.x, self.y) = (x, y);
        self.width_seen = false;
        self.stems = 0;
        self.glyph((self.scope.seac_glyph)(code as u8)?)
    }

    fn move_to(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
        self.open = true;
        self.subpaths.push(Subpath {
            start: (self.x, self.y),
            segments: Vec::new(),
        });
    }

    fn segment(&mut self, segment: Segment) -> Result<(), FontError> {
        match self.subpaths.last_mut() {
            Some(subpath) if self.open => subpath.segments.push(segment),
            _ => return Err(FontError("CFF path drawn before a moveto".into())),
        }
        Ok(())
    }

    fn advance(&mut self, dx: f64, dy: f64) -> (f64, f64) {
        self.x += dx;
        self.y += dy;
        (self.x, self.y)
    }

    fn line(&mut self, dx: f64, dy: f64) -> Result<(), FontError> {
        let end = self.advance(dx, dy);
        self.segment(Segment::Line(end))
    }

    fn curve(&mut self, d: [f64; 6]) -> Result<(), FontError> {
        let c1 = self.advance(d[0], d[1]);
        let c2 = self.advance(d[2], d[3]);
        let end = self.advance(d[4], d[5]);
        self.segment(Segment::Cubic(c1, c2, end))
    }

    fn lines(&mut self, args: &[f64]) -> Result<(), FontError> {
        args.as_chunks()
            .0
            .iter()
            .try_for_each(|&[dx, dy]| self.line(dx, dy))
    }

    fn curves(&mut self, args: &[f64]) -> Result<(), FontError> {
        args.as_chunks().0.iter().try_for_each(|d| self.curve(*d))
    }

    fn draw(&mut self, operator: u8) -> Result<(), FontError> {
        match operator {
            21 => self.take_width(self.stack.len() == 3),
            4 | 22 => self.take_width(self.stack.len() == 2),
            _ => {}
        }
        let args = std::mem::take(&mut self.stack);
        let n = args.len();
        match operator {
            21 if n == 2 => self.move_to(args[0], args[1]),
            22 if n == 1 => self.move_to(args[0], 0.0),
            4 if n == 1 => self.move_to(0.0, args[0]),
            5 if n >= 2 && n.is_multiple_of(2) => self.lines(&args)?,
            6 | 7 if n >= 1 => {
                for (i, d) in args.iter().enumerate() {
                    if (i % 2 == 0) == (operator == 6) {
                        self.line(*d, 0.0)?;
                    } else {
                        self.line(0.0, *d)?;
                    }
                }
            }
            8 if n >= 6 && n.is_multiple_of(6) => self.curves(&args)?,
            24 if n >= 8 && n % 6 == 2 => {
                self.curves(&args[..n - 2])?;
                self.lines(&args[n - 2..])?;
            }
            25 if n >= 8 && n.is_multiple_of(2) => {
                self.lines(&args[..n - 6])?;
                self.curves(&args[n - 6..])?;
            }
            26 | 27 if n >= 4 && n % 4 <= 1 => {
                let (first, rest) = args.split_at(n % 4);
                let mut cross = first.first().copied().unwrap_or(0.0);
                for d in rest.as_chunks::<4>().0 {
                    if operator == 26 {
                        self.curve([cross, d[0], d[1], d[2], 0.0, d[3]])?;
                    } else {
                        self.curve([d[0], cross, d[1], d[2], d[3], 0.0])?;
                    }
                    cross = 0.0;
                }
            }
            30 | 31 if n >= 4 && n % 4 <= 1 => self.alternating_curves(&args, operator == 31)?,
            _ => {
                return Err(FontError(format!(
                    "CFF operator {operator} with {n} operands"
                )))
            }
        }
        Ok(())
    }

    /// `hvcurveto`/`vhcurveto`: tangents alternate between the axes, and an odd
    /// last operand frees the final end point.
    fn alternating_curves(&mut self, args: &[f64], mut horizontal: bool) -> Result<(), FontError> {
        let groups = args.len() / 4;
        for (i, d) in args.as_chunks::<4>().0.iter().enumerate() {
            let last = if i + 1 == groups && args.len() % 4 == 1 {
                args[args.len() - 1]
            } else {
                0.0
            };
            if horizontal {
                self.curve([d[0], 0.0, d[1], d[2], last, d[3]])?;
            } else {
                self.curve([0.0, d[0], d[1], d[2], d[3], last])?;
            }
            horizontal = !horizontal;
        }
        Ok(())
    }

    fn flex(&mut self, escape: Option<u8>) -> Result<(), FontError> {
        let args = std::mem::take(&mut self.stack);
        let curves = match (escape, &args[..]) {
            (Some(34), &[x1, x2, y2, x3, x4, x5, x6]) => {
                [x1, 0.0, x2, y2, x3, 0.0, x4, 0.0, x5, -y2, x6, 0.0]
            }
            (Some(35), &[ref deltas @ .., _depth]) if deltas.len() == 12 => {
                std::array::from_fn(|i| deltas[i])
            }
            (Some(36), &[x1, y1, x2, y2, x3, x4, x5, y5, x6]) => [
                x1,
                y1,
                x2,
                y2,
                x3,
                0.0,
                x4,
                0.0,
                x5,
                y5,
                x6,
                -(y1 + y2 + y5),
            ],
            (Some(37), &[x1, y1, x2, y2, x3, y3, x4, y4, x5, y5, last]) => {
                let dx = x1 + x2 + x3 + x4 + x5;
                let dy = y1 + y2 + y3 + y4 + y5;
                let (x6, y6) = if dx.abs() > dy.abs() {
                    (last, -dy)
                } else {
                    (-dx, last)
                };
                [x1, y1, x2, y2, x3, y3, x4, y4, x5, y5, x6, y6]
            }
            _ => {
                return Err(FontError(format!(
                    "CFF escape operator {escape:?} unsupported"
                )))
            }
        };
        self.curves(&curves)
    }
}
