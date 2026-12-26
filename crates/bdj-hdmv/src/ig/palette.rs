//! The Palette Definition Segment and YCbCr conversion.

use super::reader::Reader;
use super::IgError;

/// Colours by palette index, `0xAARRGGBB` with straight alpha.
pub type Lut = [u32; 256];

/// Index 0xff is transparent whatever the palette says.
const TRANSPARENT_INDEX: usize = 0xff;

/// The YCbCr coefficients a palette is authored for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMatrix {
    Bt601,
    Bt709,
    Bt2020,
}

impl ColorMatrix {
    /// The matrix the video format implies: SD, HD or UHD. A UHD disc may have a 1080-line menu
    /// over
    /// BT.2020 video, which the graphics stream cannot tell, so the host must override it there.
    pub fn for_height(height: u16) -> Self {
        match height {
            0..=576 => Self::Bt601,
            577..=1088 => Self::Bt709,
            _ => Self::Bt2020,
        }
    }

    /// Converts limited-range YCbCr to full-range RGB. The transfer function
    /// is left alone, so HDR palettes stay PQ-coded.
    pub fn to_rgb(self, y: u8, cb: u8, cr: u8) -> u32 {
        let (kr, kb) = match self {
            Self::Bt601 => (0.299, 0.114),
            Self::Bt709 => (0.2126, 0.0722),
            Self::Bt2020 => (0.2627, 0.0593),
        };
        let kg = 1.0 - kr - kb;
        let y = (f64::from(y) - 16.0) / 219.0;
        let cb = (f64::from(cb) - 128.0) / 224.0;
        let cr = (f64::from(cr) - 128.0) / 224.0;
        let r = y + 2.0 * (1.0 - kr) * cr;
        let b = y + 2.0 * (1.0 - kb) * cb;
        let g = (y - kr * r - kb * b) / kg;
        [r, g, b].iter().fold(0, |rgb, c| rgb << 8 | (c * 255.0).round().clamp(0.0, 255.0) as u32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    y: u8,
    cr: u8,
    cb: u8,
    alpha: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub id: u8,
    entries: [Entry; 256],
}

impl Palette {
    /// Parses a segment body. Entries it does not list come from `base`, or
    /// are transparent without one.
    pub(crate) fn parse(body: &[u8], base: Option<&Self>) -> Result<Self, IgError> {
        let mut r = Reader::new(body);
        let id = r.u8()?;
        let _version = r.u8()?;
        let mut entries = base.map_or([Entry::default(); 256], |p| p.entries);
        while !r.is_empty() {
            let [index, y, cr, cb, alpha] = r.array()?;
            entries[index as usize] = Entry { y, cr, cb, alpha };
        }
        Ok(Self { id, entries })
    }

    pub fn lut(&self, matrix: ColorMatrix) -> Lut {
        let mut lut = [0; 256];
        for (i, e) in self.entries.iter().enumerate() {
            if e.alpha != 0 && i != TRANSPARENT_INDEX {
                lut[i] = u32::from(e.alpha) << 24 | matrix.to_rgb(e.y, e.cb, e.cr);
            }
        }
        lut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_matches_known_colours_per_matrix() {
        use ColorMatrix::*;
        // Studio-range encodings of the primaries in each standard.
        let cases = [
            (Bt601, 16, 128, 128, 0x00_0000),
            (Bt601, 235, 128, 128, 0xff_ffff),
            (Bt601, 81, 90, 240, 0xff_0000),
            (Bt709, 63, 102, 240, 0xff_0000),
            (Bt709, 173, 42, 26, 0x00_ff00),
            (Bt709, 32, 240, 118, 0x00_00ff),
            (Bt2020, 74, 97, 240, 0xff_0000),
        ];
        for (matrix, y, cb, cr, want) in cases {
            let got = matrix.to_rgb(y, cb, cr);
            let want: u32 = want;
            for shift in [16, 8, 0] {
                let (g, w) = (got >> shift & 0xff, want >> shift & 0xff);
                assert!(g.abs_diff(w) <= 2, "{matrix:?} {y},{cb},{cr}: {got:06x} != {want:06x}");
            }
        }
    }

    #[test]
    fn matrix_follows_the_video_format() {
        let cases = [
            (480, ColorMatrix::Bt601),
            (576, ColorMatrix::Bt601),
            (720, ColorMatrix::Bt709),
            (1080, ColorMatrix::Bt709),
            (2160, ColorMatrix::Bt2020),
        ];
        for (height, want) in cases {
            assert_eq!(ColorMatrix::for_height(height), want, "{height} lines");
        }
    }

    #[test]
    fn updates_keep_unlisted_entries_and_index_255_stays_transparent() {
        let base = Palette::parse(&[3, 0, 1, 235, 128, 128, 255, 2, 16, 128, 128, 255], None).unwrap();
        let updated =
            Palette::parse(&[3, 1, 2, 235, 128, 128, 0x80, 255, 235, 128, 128, 255], Some(&base)).unwrap();
        let lut = updated.lut(ColorMatrix::Bt709);
        assert_eq!((lut[0], lut[1], lut[2], lut[255]), (0, 0xffff_ffff, 0x80ff_ffff, 0));
    }
}
