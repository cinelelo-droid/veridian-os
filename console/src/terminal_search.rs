//! Search retained display rows without changing the shell's input or output.
use crate::{
    buffer::Buffer,
    layout::{COLS, ROWS, Rect},
    scrollback::Scrollback,
};
pub fn button(layout: &crate::layout::Layout) -> Rect {
    Rect::new(160, layout.window.y + 8, 80, 24)
}
pub const QUERY: Rect = Rect::new(32, 508, 280, 20);
pub const PREVIOUS: Rect = Rect::new(438, 508, 90, 20);
pub const NEXT: Rect = Rect::new(536, 508, 90, 20);
pub const CLOSE: Rect = Rect::new(634, 508, 110, 20);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub row: usize,
    pub col: usize,
}
pub struct Search {
    pub open: bool,
    pub query: Buffer<32>,
    pub selected: Option<Hit>,
    pub count: usize,
    pub dirty: bool,
}
impl Search {
    pub const fn new() -> Self {
        Self {
            open: false,
            query: Buffer::new(),
            selected: None,
            count: 0,
            dirty: false,
        }
    }
    pub fn invalidate(&mut self) {
        self.dirty = true;
        self.selected = None;
    }
    /// Enumerate overlapping matches within each row, with one bounded wrap.
    pub fn refresh(&mut self, history: &Scrollback, live: &[u8], advance: Option<bool>) {
        self.dirty = false;
        self.count = 0;
        let query = self.query.value();
        if query.is_empty() {
            self.selected = None;
            return;
        }
        let boundary = self.selected.map(|h| h.row * COLS + h.col);
        let (mut first, mut last, mut choice) = (None, None, None);
        for row in 0..history.len + ROWS {
            let bytes = history.retained(live, row);
            for col in 0..=COLS - query.len() {
                if !bytes[col..col + query.len()].eq_ignore_ascii_case(query) {
                    continue;
                }
                let hit = Hit { row, col };
                self.count += 1;
                first.get_or_insert(hit);
                last = Some(hit);
                let position = row * COLS + col;
                match (advance, boundary) {
                    (Some(true), Some(at)) if position < at => choice = Some(hit),
                    (Some(false), Some(at)) if position > at && choice.is_none() => {
                        choice = Some(hit)
                    }
                    (None, Some(at)) if position == at => choice = Some(hit),
                    _ => {}
                }
            }
        }
        self.selected = choice.or(if advance == Some(true) { last } else { first });
    }
    pub fn highlighted(&self, row: usize, col: usize) -> bool {
        self.open
            && self
                .selected
                .is_some_and(|h| h.row == row && col >= h.col && col < h.col + self.query.len)
    }
}
