//! Elementary-stream attributes, as both `.mpls` and `.clpi` carry them.

use crate::bits::BitReader;
use crate::error::Result;

/// How one elementary stream is coded. Fields that do not apply to the
/// stream's coding type are zero or empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamAttributes {
    /// The stream coding type (e.g. `0x24` HEVC, `0x83` TrueHD, `0x90` PG).
    pub coding_type: u8,
    /// Video resolution code or audio channel-layout code.
    pub format: u8,
    /// Video frame-rate code or audio sample-rate code.
    pub rate: u8,
    /// Video aspect ratio (2 = 4:3, 3 = 16:9); only `.clpi` files carry it.
    pub aspect: u8,
    /// HEVC dynamic range (0 SDR, 1 HDR10, 2 Dolby Vision).
    pub dynamic_range: u8,
    /// HEVC colour space (1 BT.709, 2 BT.2020).
    pub color_space: u8,
    pub cr_flag: bool,
    pub hdr10_plus: bool,
    /// Text-subtitle character code.
    pub char_code: u8,
    /// ISO 639-2 language code, empty for video.
    pub lang: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    Playlist,
    ClipInfo,
}

impl StreamAttributes {
    pub(crate) fn parse(r: &mut BitReader<'_>, layout: Layout) -> Result<Self> {
        let len = r.read(8)? as usize;
        let end = r.byte_pos() + len;
        let mut a = StreamAttributes {
            coding_type: r.read(8)? as u8,
            ..Default::default()
        };
        match a.coding_type {
            0x01 | 0x02 | 0x1b | 0x20 | 0x24 | 0xea => a.parse_video(r, layout)?,
            0x03 | 0x04 | 0x80..=0x86 | 0xa1 | 0xa2 => {
                a.format = r.read(4)? as u8;
                a.rate = r.read(4)? as u8;
                a.lang = r.read_string(3)?;
            }
            0x90 | 0x91 | 0xa0 => a.lang = r.read_string(3)?,
            0x92 => {
                a.char_code = r.read(8)? as u8;
                a.lang = r.read_string(3)?;
            }
            _ => {}
        }
        r.seek_byte(end)?;
        Ok(a)
    }

    fn parse_video(&mut self, r: &mut BitReader<'_>, layout: Layout) -> Result<()> {
        let hevc = self.coding_type == 0x24;
        self.format = r.read(4)? as u8;
        self.rate = r.read(4)? as u8;
        if layout == Layout::ClipInfo {
            self.aspect = r.read(4)? as u8;
            r.skip(3)?;
            let cr_flag = r.read(1)? == 1;
            self.cr_flag = hevc && cr_flag;
        }
        if hevc {
            self.dynamic_range = r.read(4)? as u8;
            self.color_space = r.read(4)? as u8;
            if layout == Layout::Playlist {
                self.cr_flag = r.read(1)? == 1;
            }
            self.hdr10_plus = r.read(1)? == 1;
        }
        Ok(())
    }
}
