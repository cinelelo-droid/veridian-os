//! Four exact ASCII clips, session-only. Newest duplicate moves to the front.
use crate::buffer::Buffer;
pub struct Clips {
    pub entries: [Buffer<1024>; 4],
    pub len: usize,
}
impl Clips {
    pub const fn new() -> Self {
        Self {
            entries: [const { Buffer::new() }; 4],
            len: 0,
        }
    }
    pub fn push(&mut self, bytes: &[u8]) {
        if bytes.is_empty() || bytes.len() > 1024 {
            return;
        }
        let at = (0..self.len)
            .find(|&i| self.entries[i].value() == bytes)
            .unwrap_or(self.len.min(3));
        for i in (1..=at).rev() {
            self.entries.swap(i, i - 1);
        }
        self.entries[0].clear();
        self.entries[0].insert(bytes);
        if self.len < 4 && at == self.len {
            self.len += 1;
        }
    }
    pub fn clear(&mut self) {
        for e in &mut self.entries {
            e.bytes.fill(0);
            e.clear();
        }
        self.len = 0;
    }
}
