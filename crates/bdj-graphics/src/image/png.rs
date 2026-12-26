//! PNG of every colour type, depth and interlacing.

use std::io::Cursor;

use png::{ColorType, Decoder, Transformations};

use super::{argb, damaged, ImageBitmap, ImageError};

pub fn decode(bytes: &[u8]) -> Result<ImageBitmap, ImageError> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    // Eight bits a sample, palettes looked up, `tRNS` as an alpha channel.
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(damaged)?;
    let size = reader.output_buffer_size().ok_or_else(|| damaged("too large"))?;
    let mut samples = vec![0; size];
    let info = reader.next_frame(&mut samples).map_err(damaged)?;
    let samples = &samples[..info.buffer_size()];
    let pixels = match info.color_type {
        ColorType::Grayscale => samples.iter().map(|&g| argb([g, g, g, 255])).collect(),
        ColorType::GrayscaleAlpha => {
            samples.as_chunks().0.iter().map(|&[g, a]| argb([g, g, g, a])).collect()
        }
        ColorType::Rgb => {
            samples.as_chunks().0.iter().map(|&[r, g, b]| argb([r, g, b, 255])).collect()
        }
        ColorType::Rgba => samples.as_chunks().0.iter().copied().map(argb).collect(),
        ColorType::Indexed => return Err(damaged("a palette was left unexpanded")),
    };
    Ok(ImageBitmap::new(info.width, info.height, pixels))
}
