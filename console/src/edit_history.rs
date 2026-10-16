//! Resident bounded snapshots. No allocation or full-document automatic temporaries.
use crate::document::{Document, MAX};
pub const DEPTH: usize = 32;
const SLOTS: usize = DEPTH + 1;
struct Snapshot {
    bytes: [u8; MAX],
    len: usize,
    cursor: usize,
    top: usize,
    revision: u64,
}
impl Snapshot {
    const EMPTY: Self = Self {
        bytes: [0; MAX],
        len: 0,
        cursor: 0,
        top: 0,
        revision: 1,
    };
    fn capture(&mut self, document: &Document, revision: u64) {
        self.bytes.copy_from_slice(&document.text.bytes);
        self.len = document.text.len;
        self.cursor = document.text.cursor;
        self.top = document.top;
        self.revision = revision;
    }
    fn restore(&self, document: &mut Document, revision: &mut u64) {
        document.text.bytes.copy_from_slice(&self.bytes);
        document.text.len = self.len;
        document.text.cursor = self.cursor;
        document.top = self.top;
        document.sync_cursor();
        *revision = self.revision;
    }
}
pub struct History {
    slots: [Snapshot; SLOTS],
    head: usize,
    len: usize,
    at: usize,
}
impl History {
    pub const fn new() -> Self {
        Self {
            slots: [const { Snapshot::EMPTY }; SLOTS],
            head: 0,
            len: 1,
            at: 0,
        }
    }
    pub fn clear(&mut self, document: &Document, revision: u64) {
        self.head = 0;
        self.len = 1;
        self.at = 0;
        self.sync(document, revision);
    }
    /// Refresh navigation on the current content before attempting an edit.
    pub fn sync(&mut self, document: &Document, revision: u64) {
        self.slots[(self.head + self.at) % SLOTS].capture(document, revision);
    }
    /// Only call after an actual successful edit. A new edit discards the redo branch.
    pub fn record(&mut self, document: &Document, revision: u64) {
        self.len = self.at + 1;
        if self.len == SLOTS {
            self.head = (self.head + 1) % SLOTS;
            self.len -= 1;
        }
        self.at = self.len;
        self.len += 1;
        self.sync(document, revision);
    }
    pub fn undo_count(&self) -> usize {
        self.at
    }
    pub fn redo_count(&self) -> usize {
        self.len - self.at - 1
    }
    pub fn undo(&mut self, document: &mut Document, revision: &mut u64) -> bool {
        if self.at == 0 {
            return false;
        }
        self.at -= 1;
        self.slots[(self.head + self.at) % SLOTS].restore(document, revision);
        true
    }
    pub fn redo(&mut self, document: &mut Document, revision: &mut u64) -> bool {
        if self.at + 1 == self.len {
            return false;
        }
        self.at += 1;
        self.slots[(self.head + self.at) % SLOTS].restore(document, revision);
        true
    }
}
