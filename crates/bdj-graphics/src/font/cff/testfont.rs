//! A minimal OpenType/CFF font writer for tests.

use crate::font::testkit::{be, Sfnt};

const NAMED_OPS: [(&str, &[u8]); 27] = [
    ("hstem", &[1]),
    ("vstem", &[3]),
    ("vmoveto", &[4]),
    ("rlineto", &[5]),
    ("hlineto", &[6]),
    ("vlineto", &[7]),
    ("rrcurveto", &[8]),
    ("callsubr", &[10]),
    ("return", &[11]),
    ("endchar", &[14]),
    ("hstemhm", &[18]),
    ("vsindex", &[15]),
    ("blend", &[16]),
    ("hintmask", &[19]),
    ("cntrmask", &[20]),
    ("rmoveto", &[21]),
    ("hmoveto", &[22]),
    ("vstemhm", &[23]),
    ("rcurveline", &[24]),
    ("rlinecurve", &[25]),
    ("vvcurveto", &[26]),
    ("hhcurveto", &[27]),
    ("callgsubr", &[29]),
    ("vhcurveto", &[30]),
    ("hvcurveto", &[31]),
    ("hflex", &[12, 34]),
    ("flex", &[12, 35]),
];

/// Assembles a charstring: operator names, integers, decimals (16.16) and
/// `#xx` raw hex bytes.
pub fn cs(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for token in text.split_whitespace() {
        if let Some(hex) = token.strip_prefix('#') {
            out.push(u8::from_str_radix(hex, 16).unwrap());
        } else if let Some((_, op)) = NAMED_OPS.iter().find(|(name, _)| *name == token) {
            out.extend_from_slice(op);
        } else if token == "hflex1" {
            out.extend([12, 36]);
        } else if token == "flex1" {
            out.extend([12, 37]);
        } else if token.contains('.') {
            out.push(255);
            out.extend(((token.parse::<f64>().unwrap() * 65536.0) as i32).to_be_bytes());
        } else {
            out.extend(int(token.parse().unwrap()));
        }
    }
    out
}

fn int(v: i32) -> Vec<u8> {
    match v {
        -107..=107 => vec![(v + 139) as u8],
        108..=1131 => vec![((v - 108) / 256 + 247) as u8, ((v - 108) % 256) as u8],
        -1131..=-108 => vec![((-v - 108) / 256 + 251) as u8, ((-v - 108) % 256) as u8],
        _ => {
            let mut out = vec![28];
            out.extend((v as i16).to_be_bytes());
            out
        }
    }
}

/// The fixed-width DICT integer, so offsets do not change the layout.
fn dict_int(v: usize) -> Vec<u8> {
    let mut out = vec![29];
    out.extend((v as i32).to_be_bytes());
    out
}

fn dict_real(text: &str) -> Vec<u8> {
    let mut nibbles: Vec<u8> = text
        .chars()
        .map(|c| match c {
            '.' => 10,
            '-' => 14,
            digit => digit.to_digit(10).unwrap() as u8,
        })
        .collect();
    nibbles.push(15);
    if nibbles.len() % 2 == 1 {
        nibbles.push(15);
    }
    let mut out = vec![30];
    out.extend(nibbles.chunks(2).map(|pair| pair[0] << 4 | pair[1]));
    out
}

fn dict_matrix(matrix: Option<[&str; 6]>) -> Vec<u8> {
    let Some(matrix) = matrix else {
        return Vec::new();
    };
    let mut out: Vec<u8> = matrix.iter().flat_map(|v| dict_real(v)).collect();
    out.extend([12, 7]);
    out
}

fn index(items: &[Vec<u8>]) -> Vec<u8> {
    [&(items.len() as u16).to_be_bytes()[..], &index_body(items)].concat()
}

/// A CFF2 INDEX, whose count is 32 bits.
fn wide_index(items: &[Vec<u8>]) -> Vec<u8> {
    [&(items.len() as u32).to_be_bytes()[..], &index_body(items)].concat()
}

fn index_body(items: &[Vec<u8>]) -> Vec<u8> {
    if items.is_empty() {
        return Vec::new();
    }
    let mut out = vec![2];
    let mut offset = 1u16;
    out.extend(offset.to_be_bytes());
    for item in items {
        offset += item.len() as u16;
        out.extend(offset.to_be_bytes());
    }
    out.extend(items.iter().flatten());
    out
}

/// One Private DICT and its owner's matrix.
#[derive(Clone, Default)]
pub struct Fd {
    pub local_subrs: Vec<Vec<u8>>,
    pub matrix: Option<[&'static str; 6]>,
    /// CFF2's default variation data entry.
    pub vsindex: i32,
}

#[derive(Clone)]
pub struct TestFont {
    pub upem: u16,
    pub matrix: Option<[&'static str; 6]>,
    /// Glyph 0 is `.notdef`; glyph `n` maps from `'A' + n - 1`.
    pub glyphs: Vec<Vec<u8>>,
    pub advances: Vec<u16>,
    pub global_subrs: Vec<Vec<u8>>,
    /// The raw charset table; `None` leaves the predefined ISOAdobe one.
    pub charset: Option<Vec<u8>>,
    pub fds: Vec<Fd>,
    /// The raw FDSelect table; its presence makes the font CID-keyed.
    pub fd_select: Option<Vec<u8>>,
}

impl TestFont {
    /// A 1000-upem font mapping `'A'` onwards to `charstrings`.
    pub fn new(charstrings: &[&str]) -> TestFont {
        let mut glyphs = vec![cs("endchar")];
        glyphs.extend(charstrings.iter().map(|text| cs(text)));
        TestFont {
            upem: 1000,
            matrix: None,
            advances: (0..glyphs.len())
                .map(|gid| 500 + 100 * gid as u16)
                .collect(),
            glyphs,
            global_subrs: Vec::new(),
            charset: None,
            fds: vec![Fd::default()],
            fd_select: None,
        }
    }

    pub fn cff(&self) -> Vec<u8> {
        // Offsets are fixed-width, so the second pass sees the final layout.
        let (_, offsets) = self.cff_pass(&Offsets::default());
        self.cff_pass(&offsets).0
    }

    fn cff_pass(&self, at: &Offsets) -> (Vec<u8>, Offsets) {
        let mut next = Offsets::default();
        let mut top = Vec::new();
        if self.fd_select.is_some() {
            top.extend([int(0), int(0), int(0), vec![12, 30]].concat());
        }
        top.extend(dict_matrix(self.matrix));
        if self.charset.is_some() {
            top.extend([dict_int(at.charset), vec![15]].concat());
        }
        top.extend([dict_int(at.char_strings), vec![17]].concat());
        if self.fd_select.is_some() {
            top.extend([dict_int(at.fd_array), vec![12, 36]].concat());
            top.extend([dict_int(at.fd_select), vec![12, 37]].concat());
        } else {
            top.extend(private_entry(at.privates.first()));
        }

        let mut out = vec![1, 0, 4, 2];
        out.extend(index(&[b"T".to_vec()]));
        out.extend(index(&[top]));
        out.extend(index(&[]));
        out.extend(index(&self.global_subrs));
        next.charset = out.len();
        out.extend(self.charset.iter().flatten());
        next.char_strings = out.len();
        out.extend(index(&self.glyphs));
        for fd in &self.fds {
            let private = [dict_int(6), vec![19]].concat();
            next.privates.push((private.len(), out.len()));
            out.extend(private);
            out.extend(index(&fd.local_subrs));
        }
        if let Some(select) = &self.fd_select {
            next.fd_select = out.len();
            out.extend(select);
            next.fd_array = out.len();
            out.extend(index(&self.font_dicts(at)));
        }
        (out, next)
    }

    pub fn build(&self) -> Vec<u8> {
        self.build_with_cff(&self.cff())
    }

    pub fn build_with_cff(&self, cff: &[u8]) -> Vec<u8> {
        self.sfnt().with(b"CFF ", cff.to_vec()).build()
    }

    /// The font as CFF2, with one variation data entry per region count.
    pub fn build_cff2(&self, region_counts: &[u16]) -> Vec<u8> {
        self.sfnt().with(b"CFF2", self.cff2(region_counts)).build()
    }

    fn cff2(&self, region_counts: &[u16]) -> Vec<u8> {
        let (_, offsets) = self.cff2_pass(region_counts, &Offsets::default());
        self.cff2_pass(region_counts, &offsets).0
    }

    fn cff2_pass(&self, region_counts: &[u16], at: &Offsets) -> (Vec<u8>, Offsets) {
        let mut next = Offsets::default();
        let mut top = dict_matrix(self.matrix);
        top.extend([dict_int(at.char_strings), vec![17]].concat());
        top.extend([dict_int(at.fd_array), vec![12, 36]].concat());
        if self.fd_select.is_some() {
            top.extend([dict_int(at.fd_select), vec![12, 37]].concat());
        }
        if !region_counts.is_empty() {
            top.extend([dict_int(at.variations), vec![24]].concat());
        }
        let mut out = vec![2, 0, 5, 0, top.len() as u8];
        out.extend(top);
        out.extend(wide_index(&self.global_subrs));
        next.variations = out.len();
        if !region_counts.is_empty() {
            out.extend(variation_store(region_counts));
        }
        next.char_strings = out.len();
        // CFF2 has no endchar, so a blank .notdef is an empty charstring.
        out.extend(wide_index(&[&[Vec::new()], &self.glyphs[1..]].concat()));
        for fd in &self.fds {
            // A blended BlueValues entry: two values, one region.
            let mut private = [int(-10), int(10), int(1), int(2), int(2)].concat();
            private.extend([23, 6]);
            private.extend([int(fd.vsindex), vec![22]].concat());
            let subrs_at = private.len() + 6;
            private.extend([dict_int(subrs_at), vec![19]].concat());
            next.privates.push((private.len(), out.len()));
            out.extend(private);
            out.extend(wide_index(&fd.local_subrs));
        }
        next.fd_select = out.len();
        out.extend(self.fd_select.iter().flatten());
        next.fd_array = out.len();
        out.extend(wide_index(&self.font_dicts(at)));
        (out, next)
    }

    fn font_dicts(&self, at: &Offsets) -> Vec<Vec<u8>> {
        self.fds
            .iter()
            .enumerate()
            .map(|(i, fd)| [dict_matrix(fd.matrix), private_entry(at.privates.get(i))].concat())
            .collect()
    }

    fn sfnt(&self) -> Sfnt {
        let mut font = Sfnt::blank(self.upem, &self.advances);
        font.flavor = *b"OTTO";
        font
    }
}

#[derive(Default)]
struct Offsets {
    charset: usize,
    char_strings: usize,
    privates: Vec<(usize, usize)>,
    fd_array: usize,
    fd_select: usize,
    variations: usize,
}

fn variation_store(region_counts: &[u16]) -> Vec<u8> {
    let regions_at = 8 + 4 * region_counts.len();
    let mut store = be(&[1, 0, regions_at as u16, region_counts.len() as u16]);
    // One axis and no regions: the reader never needs the regions themselves.
    let mut data = be(&[1, 0]);
    for count in region_counts {
        store.extend(((regions_at + data.len()) as u32).to_be_bytes());
        data.extend(be(&[0, 0, *count]));
        data.extend(be(&vec![0; usize::from(*count)]));
    }
    store.extend(data);
    [be(&[store.len() as u16]), store].concat()
}

fn private_entry(private: Option<&(usize, usize)>) -> Vec<u8> {
    let (len, at) = private.copied().unwrap_or_default();
    [dict_int(len), dict_int(at), vec![18]].concat()
}
