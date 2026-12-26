//! Baseline and progressive JPEG.

use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use super::{argb, damaged, ImageBitmap, ImageError};

pub fn decode(bytes: &[u8]) -> Result<ImageBitmap, ImageError> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let rgba = decoder.decode().map_err(|e| damaged(format!("{e:?}")))?;
    let info = decoder.info().ok_or_else(|| damaged("no size"))?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    let pixels: Vec<i32> = rgba.as_chunks().0.iter().map(|&[r, g, b, _]| argb([r, g, b, 255])).collect();
    if pixels.len() != width as usize * height as usize {
        return Err(damaged("the pixels do not fill the picture"));
    }
    Ok(ImageBitmap::new(width, height, pixels))
}
