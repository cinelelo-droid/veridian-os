//! Fixed-capacity ASCII document editing and visual cursor layout; no renderer or IPC.
use crate::{
    buffer::Buffer,
    keyboard::{Edit, Navigation},
};
pub const MAX: usize = 1024;
pub const COLUMNS: usize = 80;
pub const LINES: usize = 14;
pub struct Document {
    pub text: Buffer<MAX>,
    pub top: usize,
    goal: usize,
}
impl Document {
    pub const fn new() -> Self {
        Self {
            text: Buffer::new(),
            top: 0,
            goal: 0,
        }
    }
    /// Swap resident text in place; never materialize a1KiB document on a provider stack.
    pub fn swap_storage(&mut self, other: &mut Self) {
        self.text.bytes.swap_with_slice(&mut other.text.bytes);
        core::mem::swap(&mut self.text.len, &mut other.text.len);
        core::mem::swap(&mut self.text.cursor, &mut other.text.cursor);
        core::mem::swap(&mut self.top, &mut other.top);
        core::mem::swap(&mut self.goal, &mut other.goal);
    }
    /// Walk bytes and insertion positions together, with soft wrapping and literal LF.
    pub fn visit(&self, mut sink: impl FnMut(usize, usize, usize, Option<u8>)) {
        let (mut row, mut col) = (0, 0);
        for i in 0..=self.text.len {
            let byte = self.text.value().get(i).copied();
            // A hard newline owns the end of its physical line. Normalizing its
            // insertion position would alias the start after that same newline.
            let (r, c) = if col == COLUMNS && byte != Some(b'\n') {
                (row + 1, 0)
            } else {
                (row, col)
            };
            sink(i, r, c, byte);
            if let Some(byte) = byte {
                if byte == b'\n' {
                    row += 1;
                    col = 0;
                } else {
                    row = r;
                    col = c + 1;
                }
            }
        }
    }
    pub fn position(&self) -> (usize, usize) {
        let mut result = (0, 0);
        self.visit(|index, row, col, _| {
            if index == self.text.cursor {
                result = (row, col);
            }
        });
        result
    }
    pub fn rows(&self) -> usize {
        let mut rows = 1;
        self.visit(|_, row, _, _| rows = row + 1);
        rows
    }
    pub fn reveal(&mut self) {
        let row = self.position().0;
        if row < self.top {
            self.top = row;
        }
        if row >= self.top + LINES {
            self.top = row + 1 - LINES;
        }
    }
    pub fn place(&mut self, row: usize, column: usize) {
        let mut best = (usize::MAX, 0);
        let target = row.min(self.rows() - 1);
        self.visit(|index, r, c, _| {
            if r == target && c.abs_diff(column) < best.0 {
                best = (c.abs_diff(column), index);
            }
        });
        self.text.cursor = best.1;
        self.reveal();
    }
    pub fn point(&mut self, row: usize, column: usize) {
        self.place(row, column);
        self.goal = self.position().1;
    }
    pub fn navigate(&mut self, key: Navigation) {
        let row = self.position().0;
        let row = match key {
            Navigation::Up => row.saturating_sub(1),
            Navigation::Down => row + 1,
            Navigation::PageUp => row.saturating_sub(LINES),
            Navigation::PageDown => row.saturating_add(LINES),
        };
        self.place(row, self.goal);
    }
    pub fn edit(&mut self, key: Edit) {
        let (row, _) = self.position();
        match key {
            Edit::Home => self.place(row, 0),
            Edit::End => {
                let mut end = self.text.cursor;
                self.visit(|index, r, _, byte| {
                    if r == row {
                        end = if byte.is_some_and(|b| b != b'\n') {
                            index + 1
                        } else {
                            index
                        };
                    }
                });
                self.text.cursor = end;
            }
            _ => self.text.edit(key),
        }
        self.goal = self.position().1;
        self.reveal();
    }
    pub fn key(&mut self, byte: u8) -> Result<bool, &'static str> {
        let changed = match byte {
            8 => self.text.backspace(),
            127 => self.text.erase(),
            b'\n' | 32..=126 => {
                if !self.text.insert(&[byte]) {
                    return Err("Limite de 1024 bytes.");
                }
                true
            }
            b'\t' => {
                let spaces = 4 - self.position().1 % 4;
                if !self.text.insert(&b"    "[..spaces]) {
                    return Err("Limite de 1024 bytes.");
                }
                true
            }
            _ => false,
        };
        self.goal = self.position().1;
        self.reveal();
        Ok(changed)
    }
    /// Replace a byte range atomically. Both bounds and full capacity are checked first.
    pub fn replace(
        &mut self,
        start: usize,
        end: usize,
        bytes: &[u8],
    ) -> Result<bool, &'static str> {
        if start > end || end > self.text.len {
            return Err("Selecao invalida.");
        }
        if bytes
            .iter()
            .any(|&b| b != b'\n' && !(32..=126).contains(&b))
        {
            return Err("Apenas texto ASCII completo.");
        }
        let length = self.text.len - (end - start);
        if bytes.len() > MAX - length {
            return Err("Limite de 1024 bytes.");
        }
        if self.text.bytes[start..end] == *bytes {
            return Ok(false);
        }
        let old_len = self.text.len;
        self.text
            .bytes
            .copy_within(end..old_len, start + bytes.len());
        self.text.bytes[start..start + bytes.len()].copy_from_slice(bytes);
        self.text.len = length + bytes.len();
        self.text.bytes[self.text.len..].fill(0);
        self.text.cursor = start + bytes.len();
        self.sync_cursor();
        Ok(true)
    }
    pub fn sync_cursor(&mut self) {
        self.goal = self.position().1;
        self.reveal();
    }
    /// Validate and count normalization before changing the existing draft.
    pub fn validate(input: &[u8]) -> Result<(), &'static str> {
        let mut length = 0usize;
        let mut col = 0;
        let mut cr = false;
        for &b in input {
            if b == b'\n' && cr {
                cr = false;
                continue;
            }
            cr = b == b'\r';
            let n = match b {
                b'\r' | b'\n' => {
                    col = 0;
                    1
                }
                b'\t' => {
                    let n = 4 - col % 4;
                    col += n;
                    n
                }
                32..=126 => {
                    col += 1;
                    1
                }
                _ => return Err("Apenas texto ASCII completo."),
            };
            length = length.checked_add(n).ok_or("Limite de 1024 bytes.")?;
            if length > MAX {
                return Err("Limite de 1024 bytes.");
            }
        }
        Ok(())
    }
    pub fn load(&mut self, input: &[u8]) -> Result<(), &'static str> {
        Self::validate(input)?;
        let mut cr = false;
        self.text.clear();
        self.top = 0;
        self.goal = 0;
        for &b in input {
            if b == b'\n' && cr {
                cr = false;
                continue;
            }
            cr = b == b'\r';
            let _ = self.key(if b == b'\r' { b'\n' } else { b });
        }
        self.text.cursor = 0;
        self.top = 0;
        self.goal = 0;
        Ok(())
    }
}
