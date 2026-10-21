//! Four exact ASCII clips, session-only. Newest duplicate moves to the front.
use crate::buffer::Buffer;
pub struct Clips {
    pub entries: [Buffer<1024>; 4],
    pub len: usize,
    pub pinned: [bool; 4],
    pub ids: [u64; 4],
    next: u64,
    pub notice: Option<Refusal>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Invalid,
    Pinned,
    Identity,
}
impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Self::Invalid => "Texto invalido para o historico.",
            Self::Pinned => "Copiado; historico cheio de textos fixados.",
            Self::Identity => "Identidades do historico esgotadas.",
        }
    }
}
impl Clips {
    pub const fn new() -> Self {
        Self {
            entries: [const { Buffer::new() }; 4],
            len: 0,
            pinned: [false; 4],
            ids: [0; 4],
            next: 0,
            notice: None,
        }
    }
    pub fn push(&mut self, bytes: &[u8]) {
        self.notice = self.try_push(bytes).err();
    }
    pub fn try_push(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        if bytes.is_empty()
            || bytes.len() > 1024
            || bytes
                .iter()
                .any(|&b| b != b'\n' && !(32..=126).contains(&b))
        {
            return Err(Refusal::Invalid);
        }
        let found = (0..self.len).find(|&i| self.entries[i].value() == bytes);
        let at = if let Some(at) = found {
            at
        } else {
            let at = if self.len < 4 {
                self.len
            } else {
                (0..self.len)
                    .rev()
                    .find(|&i| !self.pinned[i])
                    .ok_or(Refusal::Pinned)?
            };
            let id = self.next.checked_add(1).ok_or(Refusal::Identity)?;
            self.next = id;
            self.ids[at] = id;
            self.pinned[at] = false;
            self.entries[at].clear();
            self.entries[at].insert(bytes);
            self.len = (self.len + 1).min(4);
            at
        };
        for i in (1..=at).rev() {
            self.entries.swap(i, i - 1);
            self.ids.swap(i, i - 1);
            self.pinned.swap(i, i - 1);
        }
        self.notice = None;
        Ok(())
    }
    pub fn index(&self, id: u64) -> Option<usize> {
        self.ids[..self.len].iter().position(|&v| v == id)
    }
    pub fn remove(&mut self, id: u64) -> bool {
        let Some(at) = self.index(id) else {
            return false;
        };
        for i in at..self.len - 1 {
            self.entries.swap(i, i + 1);
            self.ids.swap(i, i + 1);
            self.pinned.swap(i, i + 1);
        }
        self.len -= 1;
        self.entries[self.len].clear();
        self.ids[self.len] = 0;
        self.pinned[self.len] = false;
        true
    }
    pub fn clear_unpinned(&mut self) {
        for i in (0..self.len).rev() {
            if !self.pinned[i] {
                self.remove(self.ids[i]);
            }
        }
    }
    pub fn clear(&mut self) {
        for e in &mut self.entries {
            e.bytes.fill(0);
            e.clear();
        }
        self.len = 0;
        self.ids.fill(0);
        self.pinned.fill(false);
        self.notice = None;
    }
}
