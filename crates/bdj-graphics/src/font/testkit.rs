//! Builds and edits sfnt files in memory, so no test needs another font file.

use std::ops::Range;

pub const SANS: &[u8] = include_bytes!("../../fonts/LiberationSans-Regular.ttf");
pub const BOLD: &[u8] = include_bytes!("../../fonts/LiberationSans-Bold.ttf");
pub const SERIF: &[u8] = include_bytes!("../../fonts/LiberationSerif-Regular.ttf");
pub const MONO: &[u8] = include_bytes!("../../fonts/LiberationMono-Regular.ttf");

const TRUE_TYPE: [u8; 4] = [0, 1, 0, 0];

#[derive(Clone)]
pub struct Sfnt {
    pub flavor: [u8; 4],
    pub tables: Vec<([u8; 4], Vec<u8>)>,
}

impl Sfnt {
    pub fn read(file: &[u8]) -> Sfnt {
        Sfnt {
            flavor: file[..4].try_into().unwrap(),
            tables: directory(file)
                .into_iter()
                .map(|(tag, range)| (tag, file[range].to_vec()))
                .collect(),
        }
    }

    /// A font without outlines that maps `'A' + n` to glyph `n + 1`.
    pub fn blank(upem: u16, advances: &[u16]) -> Sfnt {
        let count = advances.len() as u16;
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&upem.to_be_bytes());
        head[51] = 1;
        let mut hhea = vec![0; 36];
        hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
        hhea[34..36].copy_from_slice(&count.to_be_bytes());
        let hmtx = advances.iter().flat_map(|a| be(&[*a, 0])).collect();
        let last = 63 + u32::from(count);
        let groups = [28, 0, 1, 65, last, 1u32];
        let subtable = [be(&[12, 0]), groups.iter().flat_map(|v| v.to_be_bytes()).collect()];
        Sfnt { flavor: TRUE_TYPE, tables: Vec::new() }
            .with(b"head", head)
            .with(b"hhea", hhea)
            .with(b"hmtx", hmtx)
            .with(b"maxp", be(&[0, 0x5000, count]))
            .with(b"cmap", cmap(&[(3, 10, subtable.concat())]))
            .with(b"name", names(&[(1, "Test")]))
    }

    /// A 64-upem font of raw `glyf` entries: at size 1 a font unit is one 26.6 unit.
    pub fn glyphs(entries: &[Vec<u8>]) -> Sfnt {
        let mut loca = vec![0; 4];
        let mut end = 0u32;
        for entry in entries {
            end += entry.len() as u32;
            loca.extend(end.to_be_bytes());
        }
        Sfnt::blank(64, &vec![64; entries.len()])
            .with(b"glyf", entries.concat())
            .with(b"loca", loca)
    }

    pub fn with(mut self, tag: &[u8; 4], data: Vec<u8>) -> Sfnt {
        match self.tables.iter_mut().find(|(t, _)| t == tag) {
            Some(table) => table.1 = data,
            None => self.tables.push((*tag, data)),
        }
        self
    }

    pub fn without(mut self, tag: &[u8; 4]) -> Sfnt {
        self.tables.retain(|(t, _)| t != tag);
        self
    }

    pub fn cut(mut self, tag: &[u8; 4], len: usize) -> Sfnt {
        self.table_mut(tag).truncate(len);
        self
    }

    pub fn table_mut(&mut self, tag: &[u8; 4]) -> &mut Vec<u8> {
        let table = self.tables.iter_mut().find(|(t, _)| t == tag);
        &mut table.expect("the table is there").1
    }

    /// The file, with every table checksum wrong.
    pub fn build(&self) -> Vec<u8> {
        self.build_at(0)
    }

    fn build_at(&self, base: usize) -> Vec<u8> {
        let mut out = self.flavor.to_vec();
        out.extend(be(&[self.tables.len() as u16, 0, 0, 0]));
        let mut offset = base + out.len() + self.tables.len() * 16;
        for (tag, data) in &self.tables {
            out.extend(*tag);
            out.extend([0xba, 0xad, 0xf0, 0x0d]);
            out.extend((offset as u32).to_be_bytes());
            out.extend((data.len() as u32).to_be_bytes());
            offset += data.len();
        }
        out.extend(self.tables.iter().flat_map(|(_, data)| data));
        out
    }
}

pub fn collection(fonts: &[Sfnt]) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    out.extend(be(&[1, 0, 0, fonts.len() as u16]));
    let mut bodies = Vec::new();
    let first = out.len() + fonts.len() * 4;
    for font in fonts {
        let at = first + bodies.len();
        out.extend((at as u32).to_be_bytes());
        bodies.extend(font.build_at(at));
    }
    out.extend(bodies);
    out
}

/// The tables of a single-font file and where they are.
pub fn directory(file: &[u8]) -> Vec<([u8; 4], Range<usize>)> {
    let word = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let count = usize::from(u16::from_be_bytes([file[4], file[5]]));
    (0..count)
        .map(|i| 12 + i * 16)
        .map(|at| {
            let start = word(at + 8);
            (file[at..at + 4].try_into().unwrap(), start..start + word(at + 12))
        })
        .collect()
}

/// A `name` table of Windows, US English records.
pub fn names(records: &[(u16, &str)]) -> Vec<u8> {
    let mut out = be(&[0, records.len() as u16, 6 + 12 * records.len() as u16]);
    let mut strings = Vec::new();
    for (id, text) in records {
        let text: Vec<u16> = text.encode_utf16().collect();
        out.extend(be(&[3, 1, 0x409, *id, 2 * text.len() as u16, strings.len() as u16]));
        strings.extend(be(&text));
    }
    [out, strings].concat()
}

/// A `cmap` table of (platform, encoding, subtable) records.
pub fn cmap(subtables: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut out = be(&[0, subtables.len() as u16]);
    let mut at = 4 + 8 * subtables.len();
    for (platform, encoding, data) in subtables {
        out.extend(be(&[*platform, *encoding, 0, at as u16]));
        at += data.len();
    }
    out.extend(subtables.iter().flat_map(|(_, _, data)| data));
    out
}

pub fn be(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}
