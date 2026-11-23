pub const HISTORY_SLOTS: usize = 8;
pub const HISTORY_COMMAND_CAPACITY: usize = 128;

#[derive(Clone, Copy)]
struct HistoryEntry {
    bytes: [u8; HISTORY_COMMAND_CAPACITY],
    len: u8,
}

impl HistoryEntry {
    const EMPTY: Self = Self {
        bytes: [0; HISTORY_COMMAND_CAPACITY],
        len: 0,
    };

    fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }
}

pub struct CommandHistory {
    entries: [HistoryEntry; HISTORY_SLOTS],
    len: u8,
    next: u8,
}

impl CommandHistory {
    pub const fn new() -> Self {
        Self {
            entries: [HistoryEntry::EMPTY; HISTORY_SLOTS],
            len: 0,
            next: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push(&mut self, command: &[u8]) {
        let command = trim_ascii(command);
        if command.is_empty() {
            return;
        }
        if self.len != 0 && self.get(0) == Some(command) {
            return;
        }

        let mut entry = HistoryEntry::EMPTY;
        let len = command.len().min(HISTORY_COMMAND_CAPACITY);
        entry.bytes[..len].copy_from_slice(&command[..len]);
        entry.len = len as u8;
        self.entries[self.next as usize] = entry;
        self.next = ((self.next as usize + 1) % HISTORY_SLOTS) as u8;
        if self.len < HISTORY_SLOTS as u8 {
            self.len += 1;
        }
    }

    pub fn get(&self, reverse_index: usize) -> Option<&[u8]> {
        if reverse_index >= self.len() {
            return None;
        }
        let index = (self.next as usize + HISTORY_SLOTS - 1 - reverse_index) % HISTORY_SLOTS;
        Some(self.entries[index].as_slice())
    }
}

fn trim_ascii(mut bytes: &[u8]) -> &[u8] {
    while bytes.first().is_some_and(u8::is_ascii_whitespace) {
        bytes = &bytes[1..];
    }
    while bytes.last().is_some_and(u8::is_ascii_whitespace) {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}
