//! Big-endian bit reader and writer for the bit-packed BDMV files.

use crate::error::{Error, Result};

/// Reads bit fields from a byte slice, most significant bit first.
#[derive(Debug)]
pub struct BitReader<'a> {
    data: &'a [u8],
    /// Bit position from the start of `data`.
    pos: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Bytes left, counting one that is partly read.
    pub fn avail_bytes(&self) -> usize {
        self.data.len().saturating_sub(self.byte_pos())
    }

    /// Current byte offset, rounded down.
    pub fn byte_pos(&self) -> usize {
        self.pos / 8
    }

    /// Moves to a byte offset. Fails when it is past the end.
    pub fn seek_byte(&mut self, at: usize) -> Result<()> {
        if at > self.data.len() {
            return Err(Error::format("bit reader: seek past end ({at})"));
        }
        self.pos = at * 8;
        Ok(())
    }

    /// Reads `n` bits, at most 32.
    pub fn read(&mut self, n: u32) -> Result<u32> {
        assert!(n <= 32, "BitReader::read supports at most 32 bits");
        if n == 0 {
            return Ok(0);
        }
        let end = self.pos + n as usize;
        if end > self.data.len() * 8 {
            return Err(Error::format("bit reader: unexpected EOF"));
        }
        let mut value = 0u32;
        for i in 0..n as usize {
            let byte = self.data[(self.pos + i) / 8];
            let bit = (byte >> (7 - (self.pos + i) % 8)) & 1;
            value = (value << 1) | bit as u32;
        }
        self.pos = end;
        Ok(value)
    }

    pub fn skip(&mut self, n: usize) -> Result<()> {
        if self.pos + n > self.data.len() * 8 {
            return Err(Error::format("bit reader: unexpected EOF"));
        }
        self.pos += n;
        Ok(())
    }

    /// Reads an `n`-byte string, cut at the first NUL.
    pub fn read_string(&mut self, n: usize) -> Result<String> {
        let mut out = String::with_capacity(n);
        for _ in 0..n {
            let c = self.read(8)? as u8;
            if c == 0 {
                break;
            }
            out.push(c as char);
        }
        Ok(out)
    }
}

/// Writes bit fields, most significant bit first. Used to build test files.
#[derive(Debug, Default)]
pub struct BitWriter {
    bytes: Vec<u8>,
    pos: usize,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Writes the low `n` bits of `value`, at most 32.
    pub fn write(&mut self, value: u32, n: u32) {
        assert!(n <= 32, "BitWriter::write supports at most 32 bits");
        for i in (0..n as usize).rev() {
            let bit = (value >> i) & 1;
            if self.pos.is_multiple_of(8) {
                self.bytes.push(0);
            }
            if bit == 1 {
                let last = self.bytes.len() - 1;
                self.bytes[last] |= 1 << (7 - self.pos % 8);
            }
            self.pos += 1;
        }
    }

    /// Writes a string as exactly `n` bytes, padded with NUL.
    pub fn write_string(&mut self, s: &str, n: usize) {
        let mut written = 0;
        for c in s.chars().take(n) {
            self.write(c as u32, 8);
            written += 1;
        }
        for _ in written..n {
            self.write(0, 8);
        }
    }

    pub fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.write(0, 1);
        }
    }

    pub fn align(&mut self) {
        if !self.pos.is_multiple_of(8) {
            self.skip(8 - self.pos % 8);
        }
    }

    pub fn into_vec(self) -> Vec<u8> {
        debug_assert_eq!(self.pos % 8, 0, "BitWriter: not byte aligned");
        self.bytes
    }

    /// Bytes written so far, rounded up.
    pub fn len_bytes(&self) -> usize {
        self.pos.div_ceil(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_fields() {
        let mut w = BitWriter::new();
        w.write(0b101, 3);
        w.write(0b11, 2);
        w.write(0xABCD, 16);
        w.write_string("00800", 5);
        w.write(1, 1);
        w.skip(7);
        w.align();
        let bytes = w.into_vec();

        let mut r = BitReader::new(&bytes);
        assert_eq!(r.read(3).unwrap(), 0b101);
        assert_eq!(r.read(2).unwrap(), 0b11);
        assert_eq!(r.read(16).unwrap(), 0xABCD);
        assert_eq!(r.read_string(5).unwrap(), "00800");
        assert_eq!(r.read(1).unwrap(), 1);
        assert_eq!(r.read(7).unwrap(), 0);
    }

    #[test]
    fn string_nul_trims() {
        let mut w = BitWriter::new();
        w.write_string("AB", 5);
        let bytes = w.into_vec();
        let mut r = BitReader::new(&bytes);
        assert_eq!(r.read_string(5).unwrap(), "AB");
    }

    #[test]
    fn seek_and_avail() {
        let data = [0u8; 64];
        let mut r = BitReader::new(&data);
        r.seek_byte(40).unwrap();
        assert_eq!(r.avail_bytes(), 24);
        assert!(r.seek_byte(65).is_err());
        let mut r2 = BitReader::new(&[1, 2]);
        assert!(r2.read(20).is_err());
    }
}