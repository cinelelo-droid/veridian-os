//! Retained terminal rows. Output advances the live screen while a reader's
//! viewport stays anchored, until the bounded ring evicts its oldest row.
use crate::layout::{COLS, ROWS};
pub const CAPACITY: usize = 64;
pub struct Scrollback {
    cells: [[u8; COLS]; CAPACITY],
    first: usize,
    pub len: usize,
    pub offset: usize,
}
impl Scrollback {
    pub const fn new() -> Self {
        Self {
            cells: [[b' '; COLS]; CAPACITY],
            first: 0,
            len: 0,
            offset: 0,
        }
    }
    pub fn archive(&mut self, row: &[u8]) {
        let next = (self.first + self.len) % CAPACITY;
        self.cells[next].copy_from_slice(row);
        if self.len == CAPACITY {
            self.first = (self.first + 1) % CAPACITY;
        } else {
            self.len += 1;
        }
        if self.offset != 0 {
            self.offset = (self.offset + 1).min(self.len);
        }
    }
    pub fn line<'a>(&'a self, live: &'a [u8], row: usize) -> &'a [u8] {
        let index = self.len - self.offset + row;
        self.retained(live, index)
    }
    pub fn retained<'a>(&'a self, live: &'a [u8], index: usize) -> &'a [u8] {
        if index < self.len {
            &self.cells[(self.first + index) % CAPACITY]
        } else {
            let start = (index - self.len) * COLS;
            &live[start..start + COLS]
        }
    }
    /// Positive pages go toward older output; zero returns to live output.
    pub fn scroll(&mut self, pages: i8) -> bool {
        let previous = self.offset;
        self.offset = if pages > 0 {
            (self.offset + ROWS - 1).min(self.len)
        } else if pages < 0 {
            self.offset.saturating_sub(ROWS - 1)
        } else {
            0
        };
        self.offset != previous
    }
    pub fn clear(&mut self) {
        self.first = 0;
        self.len = 0;
        self.offset = 0;
    }
}
