//! Session-only immutable checkpoints, independent of undo and pending saves.
use crate::buffer::Buffer;
pub const CAPACITY: usize = 4;
pub struct Checkpoint {
    pub text: Buffer<1024>,
    pub name: [u8; 32],
    pub label: u64,
    pub sequence: u64,
}
impl Checkpoint {
    const fn new() -> Self {
        Self {
            text: Buffer::new(),
            name: [0; 32],
            label: 0,
            sequence: 0,
        }
    }
}
pub struct Recovery {
    pub entries: [Checkpoint; CAPACITY],
    pub len: usize,
    next: u64,
}
impl Recovery {
    pub const fn new() -> Self {
        Self {
            entries: [const { Checkpoint::new() }; CAPACITY],
            len: 0,
            next: 0,
        }
    }
    pub fn remember(
        &mut self,
        bytes: &[u8],
        name: [u8; 32],
        label: u64,
    ) -> Result<(), &'static str> {
        crate::document::Document::validate(bytes)?;
        if bytes.len() > 1024 {
            return Err("Ponto de recuperacao demasiado grande.");
        }
        if self.len > 0
            && self.entries[0].text.value() == bytes
            && self.entries[0].name == name
            && self.entries[0].label == label
        {
            return Ok(());
        }
        let sequence = self
            .next
            .checked_add(1)
            .ok_or("Identidades de recuperacao esgotadas.")?;
        for i in (1..self.len.min(CAPACITY - 1) + 1).rev() {
            self.entries.swap(i, i - 1);
        }
        let entry = &mut self.entries[0];
        entry.text.bytes.fill(0);
        entry.text.clear();
        entry.text.insert(bytes);
        entry.name = name;
        entry.label = label;
        entry.sequence = sequence;
        self.next = sequence;
        self.len = (self.len + 1).min(CAPACITY);
        Ok(())
    }
    pub fn remove(&mut self, index: usize) -> bool {
        if index >= self.len {
            return false;
        }
        for i in index..self.len - 1 {
            self.entries.swap(i, i + 1);
        }
        self.len -= 1;
        let e = &mut self.entries[self.len];
        e.text.bytes.fill(0);
        e.text.clear();
        e.name.fill(0);
        e.label = 0;
        e.sequence = 0;
        true
    }
    pub fn clear(&mut self) {
        while self.len != 0 {
            self.remove(self.len - 1);
        }
    }
}
