//! Menu click sounds: `BDMV/AUXDATA/sound.bdmv`.

use crate::error::{Error, Result};
use crate::files::DiscFiles;
use crate::record::Record;

const PATHS: [&str; 2] = ["/BDMV/AUXDATA/sound.bdmv", "/BDMV/BACKUP/AUXDATA/sound.bdmv"];
const TABLE_START: usize = 40;
const STEREO: u8 = 3;

/// One sound effect as 48 kHz PCM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundEffect {
    /// 1 = mono, 2 = stereo.
    pub channels: u8,
    /// Interleaved.
    pub samples: Vec<i16>,
}

impl SoundEffect {
    /// The only sample rate the format has.
    pub const SAMPLE_RATE: u32 = 48_000;

    /// Reads a disc's effects, numbered as menus refer to them. A disc
    /// without the file has none.
    pub fn load(files: &dyn DiscFiles) -> Result<Vec<Self>> {
        for path in PATHS {
            match files.read(path) {
                Ok(data) => return Self::parse(&data),
                Err(Error::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Vec::new())
    }

    /// Parses the file. An effect whose samples are cut off is silent, so
    /// that the others keep their numbers.
    pub fn parse(data: &[u8]) -> Result<Vec<Self>> {
        let (file, _) = Record::open(data, b"BCLK")?;
        let samples_start = file.u32(8)? as usize;
        let mut table = file.from(TABLE_START)?;
        let count = table.take(6)?.u8(5)?;
        let effects = table.entries::<10>(count.into())?.iter().map(|effect| {
            let effect = Record::new(effect);
            let channels = if effect.u8(0)? >> 4 == STEREO { 2 } else { 1 };
            let (offset, len) = (effect.u32(2)? as usize, effect.u32(6)? as usize);
            let start = samples_start.saturating_add(offset);
            let bytes = data.get(start..start.saturating_add(len)).unwrap_or_default();
            let samples = bytes.as_chunks().0.iter().map(|s| i16::from_be_bytes(*s));
            Ok(Self { channels, samples: samples.collect() })
        });
        effects.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bits::BitWriter;

    fn file(entries: &[(u32, u32, u32)], pcm: &[u8]) -> Vec<u8> {
        let mut w = BitWriter::new();
        w.write_string("BCLK0200", 8);
        let start = TABLE_START + 6 + entries.len() * 10;
        w.write(start as u32, 32);
        w.skip((TABLE_START - 12) * 8);
        w.write(0, 32);
        w.skip(8);
        w.write(entries.len() as u32, 8);
        for (layout, offset, len) in entries {
            w.write(*layout, 4);
            w.write(1, 4);
            w.write(1, 2);
            w.skip(6);
            w.write(*offset, 32);
            w.write(*len, 32);
        }
        [w.into_vec(), pcm.to_vec()].concat()
    }

    #[test]
    fn effects_keep_their_numbers_and_byte_order() {
        let data = file(&[(1, 4, 2), (3, 0, 4), (3, 90, 4)], &[0x01, 0x02, 0xff, 0xfe, 0, 5]);
        let effect = |channels, samples: &[i16]| SoundEffect { channels, samples: samples.into() };
        let want = [effect(1, &[5]), effect(2, &[0x0102, -2]), effect(2, &[])];
        assert_eq!(SoundEffect::parse(&data).unwrap(), want);
    }
}
