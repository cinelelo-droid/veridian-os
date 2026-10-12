//! Provider-local cursor for four-byte, tagged D3 binary payloads.
//! It shares the provider's stage bytes, never the legacy raw pull cursor.

#[derive(Clone, Copy)]
pub struct TaggedPull {
    len: usize,
    off: usize,
    armed: bool,
}

impl TaggedPull {
    pub const fn new() -> Self {
        Self {
            len: 0,
            off: 0,
            armed: false,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    pub fn arm(&mut self, len: usize) {
        self.len = len;
        self.off = 0;
        self.armed = true;
    }

    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// The caller supplies its own immutable stage, at least `len` bytes.
    /// A tail is padded with zeros. EOF remains repeatable until clear.
    pub fn next(&mut self, stage: &[u8]) -> Result<Option<u32>, ()> {
        if !self.armed || self.len > stage.len() {
            self.clear();
            return Err(());
        }
        if self.off == self.len {
            return Ok(None);
        }
        let take = (self.len - self.off).min(4);
        let mut bytes = [0; 4];
        bytes[..take].copy_from_slice(&stage[self.off..self.off + take]);
        self.off += take;
        Ok(Some(u32::from_le_bytes(bytes)))
    }
}
