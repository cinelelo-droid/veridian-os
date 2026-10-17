//! One resident snapshot pool shared by bounded document timelines. No allocation.
use crate::document::Document;
pub const DEPTH: usize = 32;
pub const DOCUMENTS: usize = 4;
const SLOTS: usize = DEPTH + 1;
struct Snapshot {
    bytes: crate::compact_text::Packed,
    len: u16,
    cursor: u16,
    top: u16,
    revision: u64,
    age: u64,
}
impl Snapshot {
    const EMPTY: Self = Self {
        bytes: crate::compact_text::Packed::EMPTY,
        len: 0,
        cursor: 0,
        top: 0,
        revision: 1,
        age: 0,
    };
    fn capture(&mut self, document: &Document, revision: u64) {
        self.bytes.capture(&document.text.bytes);
        self.len = u16::try_from(document.text.len).expect("bounded document length");
        self.cursor = u16::try_from(document.text.cursor).expect("bounded document cursor");
        self.top = u16::try_from(document.top).expect("bounded document viewport");
        self.revision = revision;
    }
    fn restore(&self, document: &mut Document, revision: &mut u64) {
        self.bytes.restore(&mut document.text.bytes);
        document.text.len = usize::from(self.len);
        document.text.cursor = usize::from(self.cursor);
        document.top = usize::from(self.top);
        document.sync_cursor();
        *revision = self.revision;
    }
}
#[derive(Clone, Copy)]
struct Timeline {
    slots: [u8; SLOTS],
    len: usize,
    at: usize,
}
impl Timeline {
    const EMPTY: Self = Self {
        slots: [0; SLOTS],
        len: 0,
        at: 0,
    };
}
pub struct History {
    slots: [Snapshot; SLOTS],
    timelines: [Timeline; DOCUMENTS],
    active: usize,
    age: u64,
}
impl History {
    pub const fn new() -> Self {
        let mut timelines = [Timeline::EMPTY; DOCUMENTS];
        timelines[0].len = 1;
        Self {
            slots: [const { Snapshot::EMPTY }; SLOTS],
            timelines,
            active: 0,
            age: 1,
        }
    }
    fn referenced(&self, slot: usize) -> bool {
        self.timelines
            .iter()
            .any(|t| t.slots[..t.len].contains(&(slot as u8)))
    }
    /// Never evict a current state. Remove the oldest boundary of an undo/redo chain.
    fn allocate(&mut self) -> usize {
        if let Some(slot) = (0..SLOTS).find(|&i| !self.referenced(i)) {
            return slot;
        }
        let mut oldest = None;
        for (doc, t) in self.timelines.iter().enumerate() {
            for position in [0, t.len.saturating_sub(1)] {
                if t.len == 0 || position == t.at || position != 0 && position <= t.at {
                    continue;
                }
                let slot = t.slots[position] as usize;
                if oldest.is_none_or(|(_, _, _, age)| self.slots[slot].age < age) {
                    oldest = Some((doc, position, slot, self.slots[slot].age));
                }
            }
        }
        // At most four current states occupy a pool of33: a boundary always exists.
        let (doc, position, slot, _) = oldest.expect("snapshot pool has evictable history");
        let t = &mut self.timelines[doc];
        if position == 0 {
            t.slots.copy_within(1..t.len, 0);
            t.at -= 1;
        }
        t.len -= 1;
        slot
    }
    pub fn select(&mut self, document: usize, current: &Document, revision: u64) {
        assert!(document < DOCUMENTS);
        self.active = document;
        if self.timelines[document].len == 0 {
            self.sync(current, revision);
        }
    }
    pub fn forget(&mut self, document: usize) {
        self.timelines[document] = Timeline::EMPTY;
    }
    pub fn clear(&mut self, document: &Document, revision: u64) {
        self.forget(self.active);
        self.sync(document, revision);
    }
    pub fn sync(&mut self, document: &Document, revision: u64) {
        if self.timelines[self.active].len == 0 {
            let slot = self.allocate();
            self.timelines[self.active].slots[0] = slot as u8;
            self.timelines[self.active].len = 1;
            self.slots[slot].age = self.age;
            self.age = self.age.saturating_add(1);
        }
        let t = &self.timelines[self.active];
        self.slots[t.slots[t.at] as usize].capture(document, revision);
    }
    pub fn record(&mut self, document: &Document, revision: u64) {
        if self.timelines[self.active].len == 0 {
            self.sync(document, revision);
            return;
        }
        self.timelines[self.active].len = self.timelines[self.active].at + 1;
        let slot = self.allocate();
        let t = &mut self.timelines[self.active];
        t.at = t.len;
        t.slots[t.len] = slot as u8;
        t.len += 1;
        self.slots[slot].capture(document, revision);
        self.slots[slot].age = self.age;
        self.age = self.age.saturating_add(1);
    }
    pub fn undo_count(&self) -> usize {
        self.timelines[self.active].at
    }
    pub fn redo_count(&self) -> usize {
        let t = &self.timelines[self.active];
        t.len.saturating_sub(t.at + 1)
    }
    pub fn undo(&mut self, document: &mut Document, revision: &mut u64) -> bool {
        let t = &mut self.timelines[self.active];
        if t.at == 0 {
            return false;
        }
        t.at -= 1;
        self.slots[t.slots[t.at] as usize].restore(document, revision);
        true
    }
    pub fn redo(&mut self, document: &mut Document, revision: &mut u64) -> bool {
        let t = &mut self.timelines[self.active];
        if t.at + 1 >= t.len {
            return false;
        }
        t.at += 1;
        self.slots[t.slots[t.at] as usize].restore(document, revision);
        true
    }
}
