//! Bounded byte editing shared by document text, names and search fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buffer<const N: usize> {
    pub bytes: [u8; N],
    pub len: usize,
    pub cursor: usize,
}
impl<const N: usize> Buffer<N> {
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
            cursor: 0,
        }
    }
    pub fn value(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
    pub fn insert(&mut self, bytes: &[u8]) -> bool {
        if bytes.len() > N - self.len {
            return false;
        }
        self.bytes
            .copy_within(self.cursor..self.len, self.cursor + bytes.len());
        self.bytes[self.cursor..self.cursor + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        self.cursor += bytes.len();
        true
    }
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.erase();
        true
    }
    pub fn erase(&mut self) -> bool {
        if self.cursor == self.len {
            return false;
        }
        self.bytes
            .copy_within(self.cursor + 1..self.len, self.cursor);
        self.len -= 1;
        self.bytes[self.len] = 0;
        true
    }
    pub fn clear(&mut self) {
        *self = Self::new();
    }
    pub fn edit(&mut self, key: crate::keyboard::Edit) {
        use crate::keyboard::Edit::*;
        self.cursor = match key {
            Left => self.cursor.saturating_sub(1),
            Right => (self.cursor + 1).min(self.len),
            Home => 0,
            End => self.len,
        };
    }
    /// A single-line printable field. Controls never become stored bytes.
    pub fn key(&mut self, byte: u8) -> bool {
        match byte {
            8 => self.backspace(),
            127 => self.erase(),
            21 => {
                let changed = self.len != 0;
                self.clear();
                changed
            }
            32..=126 => self.insert(&[byte]),
            _ => false,
        }
    }
}
