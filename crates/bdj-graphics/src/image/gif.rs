//! GIF: the first picture of the file, on its screen.

use gif::{ColorOutput, DecodeOptions};

use super::{argb, damaged, ImageBitmap, ImageError};

pub fn decode(bytes: &[u8]) -> Result<ImageBitmap, ImageError> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).map_err(damaged)?;
    let (width, height) = (usize::from(decoder.width()), usize::from(decoder.height()));
    let frame = decoder.read_next_frame().map_err(damaged)?.ok_or_else(|| damaged("no picture"))?;
    let mut pixels = vec![0; width * height];
    let (left, top) = (usize::from(frame.left), usize::from(frame.top));
    let columns = usize::from(frame.width).min(width.saturating_sub(left));
    if columns > 0 {
        let rows = frame.buffer.chunks(usize::from(frame.width) * 4);
        for (to, from) in pixels.chunks_mut(width).skip(top).zip(rows) {
            for (to, from) in to[left..left + columns].iter_mut().zip(from.as_chunks().0) {
                *to = argb(*from);
            }
        }
    }
    Ok(ImageBitmap::new(width as u32, height as u32, pixels))
}
