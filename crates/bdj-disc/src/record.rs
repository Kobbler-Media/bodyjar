//! Big-endian fields at the byte offsets a file format's tables give.

use crate::error::{Error, Result};

/// The versions a player accepts, as ASCII digits.
const VERSIONS: [&[u8; 4]; 4] = [b"0100", b"0200", b"0240", b"0300"];

/// Bytes from some position of a file on. Reading past the end fails.
#[derive(Clone, Copy)]
pub(crate) struct Record<'a>(&'a [u8]);

impl<'a> Record<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// A whole `BDMV` file that must start with `signature`, and its version.
    pub fn open(file: &'a [u8], signature: &[u8; 4]) -> Result<(Self, u32)> {
        let record = Self(file);
        if record.array(0)? != *signature {
            let name = String::from_utf8_lossy(signature);
            return Err(Error::format(format!("not a {name} file")));
        }
        let version: [u8; 4] = record.array(4)?;
        if !VERSIONS.contains(&&version) {
            let version = version.escape_ascii();
            return Err(Error::format(format!("unsupported version {version}")));
        }
        Ok((record, u32::from_be_bytes(version)))
    }

    pub fn len(self) -> usize {
        self.0.len()
    }

    pub fn bytes(self) -> &'a [u8] {
        self.0
    }

    pub fn array<const N: usize>(self, at: usize) -> Result<[u8; N]> {
        let bytes = self.0.get(at..).and_then(|tail| tail.first_chunk());
        bytes.copied().ok_or_else(ends_early)
    }

    pub fn u8(self, at: usize) -> Result<u8> {
        self.array(at).map(u8::from_be_bytes)
    }

    pub fn u16(self, at: usize) -> Result<u16> {
        self.array(at).map(u16::from_be_bytes)
    }

    pub fn u32(self, at: usize) -> Result<u32> {
        self.array(at).map(u32::from_be_bytes)
    }

    /// The `len` bytes at `at` as [`Self::string`].
    pub fn text(self, at: usize, len: usize) -> Result<String> {
        Ok(self.from(at)?.take(len)?.string())
    }

    /// All of it as Latin-1 text, cut at the first NUL.
    pub fn string(self) -> String {
        self.0.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect()
    }

    /// Everything from `at` on.
    pub fn from(self, at: usize) -> Result<Self> {
        self.0.get(at..).map(Self).ok_or_else(ends_early)
    }

    /// What follows a 32-bit length at `at`, which the file must be long enough for.
    pub fn block(self, at: usize) -> Result<Self> {
        let len = self.u32(at)? as usize;
        let block = self.from(at + 4)?;
        if block.len() < len {
            return Err(ends_early());
        }
        Ok(block)
    }

    /// Splits off the next `len` bytes.
    pub fn take(&mut self, len: usize) -> Result<Self> {
        let (head, tail) = self.0.split_at_checked(len).ok_or_else(ends_early)?;
        self.0 = tail;
        Ok(Self(head))
    }

    /// Splits off `count` entries of `N` bytes.
    pub fn entries<const N: usize>(&mut self, count: usize) -> Result<&'a [[u8; N]]> {
        Ok(self.take(count * N)?.0.as_chunks().0)
    }
}

pub(crate) fn ends_early() -> Error {
    Error::format("the file ends inside a record")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_read_at_their_offsets() {
        let mut record = Record::new(b"\x01\x02\x03\x04AB\0CD");
        assert_eq!(record.u8(1).unwrap(), 2);
        assert_eq!(record.u16(1).unwrap(), 0x0203);
        assert_eq!(record.u32(0).unwrap(), 0x0102_0304);
        assert_eq!(record.text(4, 5).unwrap(), "AB");
        assert_eq!(record.entries::<2>(2).unwrap(), [[1, 2], [3, 4]]);
        assert_eq!(record.take(5).unwrap().bytes(), b"AB\0CD");
        assert_eq!(record.len(), 0);
    }

    #[test]
    fn nothing_is_read_past_the_end() {
        let mut record = Record::new(&[0, 0, 0, 2, 9]);
        assert!(record.u32(2).is_err());
        assert!(record.u8(usize::MAX).is_err());
        assert!(record.text(4, 2).is_err());
        assert!(record.from(6).is_err());
        assert!(record.block(0).is_err());
        assert!(record.take(6).is_err());
    }

    #[test]
    fn a_file_needs_its_signature_and_a_known_version() {
        for (file, version) in [
            (&b"INDX0200"[..], Some(0x3032_3030)),
            (b"INDX0300", Some(0x3033_3030)),
            (b"INDX0400", None),
            (b"MOBJ0200", None),
            (b"INDX02", None),
        ] {
            let opened = Record::open(file, b"INDX").ok().map(|(_, version)| version);
            assert_eq!(opened, version, "{}", file.escape_ascii());
        }
    }
}
