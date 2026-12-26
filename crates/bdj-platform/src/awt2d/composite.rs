//! Porter-Duff compositing over spans of non-premultiplied ARGB.

use bdj_graphics::{quotient, source_over};

/// Pixels classified together; small enough that sprite edges stay cheap.
const LANES: usize = 16;
/// Pixels whose alpha is pre-scaled at a time on the stack.
const BLOCK: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Clear,
    Src,
    SrcOver,
    DstOver,
    SrcIn,
    DstIn,
    SrcOut,
    DstOut,
    SrcAtop,
    DstAtop,
    Xor,
    Dst,
}

impl Rule {
    pub fn from_awt(value: i32) -> Option<Rule> {
        Some(match value {
            1 => Rule::Clear,
            2 => Rule::Src,
            3 => Rule::SrcOver,
            4 => Rule::DstOver,
            5 => Rule::SrcIn,
            6 => Rule::DstIn,
            7 => Rule::SrcOut,
            8 => Rule::DstOut,
            9 => Rule::Dst,
            10 => Rule::SrcAtop,
            11 => Rule::DstAtop,
            12 => Rule::Xor,
            _ => return None,
        })
    }
}

/// A rule plus the extra alpha multiplied into the source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composite {
    pub rule: Rule,
    /// Clamped to `0.0..=1.0`.
    pub alpha: f32,
}

impl Default for Composite {
    fn default() -> Composite {
        Composite {
            rule: Rule::SrcOver,
            alpha: 1.0,
        }
    }
}

impl Composite {
    /// Moves the extra alpha into `color`, leaving a unit-alpha composite.
    pub(super) fn fold(self, color: i32) -> (i32, Composite) {
        let folded = with_alpha(color, scaled(alpha_of(color), self.alpha));
        (
            folded,
            Composite {
                rule: self.rule,
                alpha: 1.0,
            },
        )
    }
}

pub fn fill_span(dst: &mut [i32], color: i32, comp: Composite) {
    let (color, _) = comp.fold(color);
    match comp.rule {
        Rule::Clear => dst.fill(0),
        Rule::Src => dst.fill(color),
        Rule::SrcOver if alpha_of(color) == 255 => dst.fill(color),
        Rule::SrcOver => {
            let src = [color; LANES];
            let (chunks, rest) = dst.as_chunks_mut();
            for d in chunks {
                over_lanes(d, &src);
            }
            for d in rest {
                *d = source_over(color, *d);
            }
        }
        rule => porter_duff(rule, dst, std::iter::repeat(color)),
    }
}

/// Composites `src` over `dst` pixel by pixel, up to the shorter length.
pub fn blend_span(dst: &mut [i32], src: &[i32], comp: Composite) {
    Blender::new(comp).span(dst, src);
}

/// Composites one colour through an 8-bit coverage mask; zero coverage leaves
/// the destination alone.
pub fn cover_span(dst: &mut [i32], color: i32, coverage: &[u8], comp: Composite) {
    let (color, _) = comp.fold(color);
    let chunks = dst.chunks_mut(LANES).zip(coverage.chunks(LANES));
    if comp.rule == Rule::SrcOver {
        chunks.for_each(|(d, c)| cover_over(d, color, c));
        return;
    }
    for (d, c) in chunks {
        let mut full = [0; LANES];
        let full = &mut full[..d.len()];
        full.copy_from_slice(d);
        fill_span(
            full,
            color,
            Composite {
                rule: comp.rule,
                alpha: 1.0,
            },
        );
        for ((d, &f), &c) in d.iter_mut().zip(full.iter()).zip(c) {
            let c = u32::from(c);
            if c != 0 {
                *d = weigh(
                    f as u32,
                    alpha_of(f) * c,
                    *d as u32,
                    alpha_of(*d) * (255 - c),
                );
            }
        }
    }
}

/// A composite prepared once per operation, so spans need no float work.
pub(super) struct Blender {
    rule: Rule,
    alphas: Option<[u8; 256]>,
}

impl Blender {
    pub(super) fn new(comp: Composite) -> Blender {
        let alphas = (comp.alpha != 1.0)
            .then(|| std::array::from_fn(|a| scaled(a as u32, comp.alpha) as u8));
        Blender {
            rule: comp.rule,
            alphas,
        }
    }

    pub(super) fn span(&self, dst: &mut [i32], src: &[i32]) {
        let n = dst.len().min(src.len());
        let (dst, src) = (&mut dst[..n], &src[..n]);
        let Some(alphas) = &self.alphas else {
            return blend_unit(self.rule, dst, src);
        };
        let mut block = [0; BLOCK];
        for (d, s) in dst.chunks_mut(BLOCK).zip(src.chunks(BLOCK)) {
            let block = &mut block[..s.len()];
            fade(block, s, alphas);
            blend_unit(self.rule, d, block);
        }
    }
}

/// Copies `src` with its alpha mapped through `alphas`. Menu art is mostly runs
/// of one alpha, which need no lookup per pixel.
fn fade(out: &mut [i32], src: &[i32], alphas: &[u8; 256]) {
    for (out, src) in out.chunks_mut(LANES).zip(src.chunks(LANES)) {
        let first = src[0];
        let mixed = src.iter().fold(0, |any, &p| any | (p ^ first));
        if alpha_of(mixed) == 0 {
            let a = u32::from(alphas[alpha_of(first) as usize]);
            for (o, &p) in out.iter_mut().zip(src) {
                *o = with_alpha(p, a);
            }
        } else {
            for (o, &p) in out.iter_mut().zip(src) {
                *o = with_alpha(p, u32::from(alphas[alpha_of(p) as usize]));
            }
        }
    }
}

fn alpha_of(p: i32) -> u32 {
    p as u32 >> 24
}

fn with_alpha(p: i32, a: u32) -> i32 {
    (p as u32 & 0x00FF_FFFF | a << 24) as i32
}

fn scaled(a: u32, by: f32) -> u32 {
    (a as f32 * by.clamp(0.0, 1.0)) as u32
}

fn blend_unit(rule: Rule, dst: &mut [i32], src: &[i32]) {
    match rule {
        Rule::Clear => dst.fill(0),
        Rule::Src => dst.copy_from_slice(src),
        Rule::SrcOver => {
            let (ds, d_rest) = dst.as_chunks_mut();
            let (ss, s_rest) = src.as_chunks();
            for (d, s) in ds.iter_mut().zip(ss) {
                over_lanes(d, s);
            }
            for (d, &s) in d_rest.iter_mut().zip(s_rest) {
                *d = source_over(s, *d);
            }
        }
        rule => porter_duff(rule, dst, src.iter().copied()),
    }
}

/// `source_over` for a whole chunk, choosing the cheapest exact form.
#[inline]
fn over_lanes(d: &mut [i32; LANES], s: &[i32; LANES]) {
    let (mut s_or, mut s_and, mut d_or, mut d_and) = (0, -1, 0, -1);
    for i in 0..LANES {
        s_or |= s[i];
        s_and &= s[i];
        d_or |= d[i];
        d_and &= d[i];
    }
    if alpha_of(s_and) == 255 {
        d.copy_from_slice(s);
    } else if alpha_of(s_or) == 0 {
        drop_stale_colour(d);
    } else if alpha_of(d_and) == 255 {
        over_opaque(d, s);
    } else if alpha_of(d_or) == 0 {
        for (d, &s) in d.iter_mut().zip(s) {
            *d = if alpha_of(s) == 0 { 0 } else { s };
        }
    } else {
        for (d, &s) in d.iter_mut().zip(s) {
            *d = source_over(s, *d);
        }
    }
}

/// `source_over` turns a transparent pixel with leftover RGB into zero. Such
/// pixels are rare, so look before writing.
#[inline]
fn drop_stale_colour(d: &mut [i32; LANES]) {
    let stale = d
        .iter()
        .fold(false, |any, &p| any | ((alpha_of(p) == 0) & (p != 0)));
    if stale {
        for p in d {
            *p = if alpha_of(*p) == 0 { 0 } else { *p };
        }
    }
}

/// `source_over` when every destination pixel is opaque: `(s*a + d*(255-a)) / 255`
/// per channel, two channels per multiply.
#[inline]
fn over_opaque(d: &mut [i32; LANES], s: &[i32; LANES]) {
    const PAIR: u32 = 0x00FF_00FF;
    for (d, &s) in d.iter_mut().zip(s) {
        let (s, t) = (s as u32, *d as u32);
        let a = s >> 24;
        let rb = (s & PAIR) * a + (t & PAIR) * (255 - a);
        let g = ((s >> 8) & 0xFF) * a + ((t >> 8) & 0xFF) * (255 - a);
        *d = (0xFF00_0000 | div255_pair(rb) | div255_pair(g) << 8) as i32;
    }
}

/// Exact `x / 255` in each 16-bit half, for halves up to `255 * 255`.
#[inline]
fn div255_pair(x: u32) -> u32 {
    ((x + 0x0001_0001 + ((x >> 8) & 0x00FF_00FF)) >> 8) & 0x00FF_00FF
}

fn cover_over(d: &mut [i32], color: i32, coverage: &[u8]) {
    if coverage.iter().all(|&c| c == 0) {
        return;
    }
    let alpha = alpha_of(color);
    let mut src = [0; LANES];
    for (s, &c) in src.iter_mut().zip(coverage) {
        *s = with_alpha(color, alpha * u32::from(c) / 255);
    }
    if d.len() == coverage.len() {
        if let Ok(d) = <&mut [i32; LANES]>::try_from(&mut *d) {
            if d.iter().all(|&p| alpha_of(p) == 255) {
                return over_opaque(d, &src);
            }
        }
    }
    for (d, &s) in d.iter_mut().zip(&src[..coverage.len()]) {
        if alpha_of(s) != 0 {
            *d = source_over(s, *d);
        }
    }
}

/// The rules with no dedicated loop, one monomorphised loop per rule.
fn porter_duff(rule: Rule, dst: &mut [i32], src: impl Iterator<Item = i32>) {
    match rule {
        Rule::Dst => {}
        Rule::Clear => weigh_span(dst, src, |_, _| (0, 0)),
        Rule::Src => weigh_span(dst, src, |_, _| (255, 0)),
        Rule::SrcOver => weigh_span(dst, src, |sa, _| (255, 255 - sa)),
        Rule::DstOver => weigh_span(dst, src, |_, da| (255 - da, 255)),
        Rule::SrcIn => weigh_span(dst, src, |_, da| (da, 0)),
        Rule::DstIn => weigh_span(dst, src, |sa, _| (0, sa)),
        Rule::SrcOut => weigh_span(dst, src, |_, da| (255 - da, 0)),
        Rule::DstOut => weigh_span(dst, src, |sa, _| (0, 255 - sa)),
        Rule::SrcAtop => weigh_span(dst, src, |sa, da| (da, 255 - sa)),
        Rule::DstAtop => weigh_span(dst, src, |sa, da| (255 - da, sa)),
        Rule::Xor => weigh_span(dst, src, |sa, da| (255 - da, 255 - sa)),
    }
}

#[inline]
fn weigh_span(
    dst: &mut [i32],
    src: impl Iterator<Item = i32>,
    factors: impl Fn(u32, u32) -> (u32, u32),
) {
    for (d, s) in dst.iter_mut().zip(src) {
        let (sa, da) = (alpha_of(s), alpha_of(*d));
        let (fs, fd) = factors(sa, da);
        *d = weigh(s as u32, sa * fs, *d as u32, da * fd);
    }
}

/// Averages two colours by weights that sum to at most `255 * 255`, truncating
/// the way `source_over` does.
#[inline]
fn weigh(s: u32, ws: u32, d: u32, wd: u32) -> i32 {
    let total = ws + wd;
    let a = total / 255;
    if a == 0 {
        return 0;
    }
    let channel = |shift: u32| {
        let c = quotient((s >> shift & 0xFF) * ws + (d >> shift & 0xFF) * wd, total);
        c << shift
    };
    (a << 24 | channel(16) | channel(8) | channel(0)) as i32
}

#[cfg(test)]
#[path = "composite_tests.rs"]
mod tests;
