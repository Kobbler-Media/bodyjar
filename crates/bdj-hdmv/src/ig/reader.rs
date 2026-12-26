use super::IgError;

/// Big-endian byte reader over one segment.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn rest(self) -> &'a [u8] {
        self.data
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], IgError> {
        let (head, tail) = self.data.split_at_checked(n).ok_or(IgError::Truncated)?;
        self.data = tail;
        Ok(head)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], IgError> {
        let (head, tail) = self.data.split_first_chunk().ok_or(IgError::Truncated)?;
        self.data = tail;
        Ok(*head)
    }

    pub fn u8(&mut self) -> Result<u8, IgError> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, IgError> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    pub fn u24(&mut self) -> Result<u32, IgError> {
        let [a, b, c] = self.array()?;
        Ok(u32::from_be_bytes([0, a, b, c]))
    }

    /// A 33-bit timestamp padded to five bytes.
    pub fn timestamp(&mut self) -> Result<i64, IgError> {
        let [a, b, c, d, e] = self.array()?;
        Ok(i64::from_be_bytes([0, 0, 0, a & 1, b, c, d, e]))
    }

    /// Reads a count byte, then that many items.
    pub fn list<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> Result<T, IgError>,
    ) -> Result<Vec<T>, IgError> {
        let count = self.u8()?;
        (0..count).map(|_| item(self)).collect()
    }
}
