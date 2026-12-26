use bdj_graphics::{source_over, Frame};

/// The committed captures show the plane over a black screen.
pub fn flatten_over_black(frame: &Frame) -> Frame {
    let black = 0xFF00_0000u32 as i32;
    let pixels = frame.as_slice().iter().map(|&p| source_over(p, black)).collect();
    Frame::new(pixels, frame.width(), frame.height(), frame.version())
}
