//! Operation metadata only; document payloads and service calls never enter this history.
use crate::{
    actions::App,
    document_ops::{Completion, Kind, Outcome},
};
pub const CAPACITY: usize = 12;
#[derive(Clone, Copy)]
pub struct Notice {
    pub sequence: u64,
    pub app: App,
    pub title: &'static [u8],
    pub detail: &'static str,
    pub name: [u8; 32],
    pub success: bool,
    pub read: bool,
}
pub struct Activity {
    rows: [Option<Notice>; CAPACITY],
    pub len: usize,
    next: u64,
    pub dropped: u64,
    pub toast: Option<u64>,
    pub selected: Option<u64>,
    pub quiet: bool,
}
impl Activity {
    pub const fn new() -> Self {
        Self {
            rows: [None; CAPACITY],
            len: 0,
            next: 1,
            dropped: 0,
            toast: None,
            selected: None,
            quiet: false,
        }
    }
    /// Caller has already accepted the stamped completion. Newest first; bounded history.
    pub fn record(&mut self, completion: Completion, detail: &'static str) {
        let Some(next) = self.next.checked_add(1) else {
            self.dropped = self.dropped.saturating_add(1);
            return;
        };
        let success = matches!(
            completion.outcome,
            Outcome::Saved(_) | Outcome::Removed | Outcome::Copied(_)
        );
        self.rows.copy_within(0..CAPACITY - 1, 1);
        if self.len == CAPACITY {
            self.dropped = self.dropped.saturating_add(1);
        }
        self.rows[0] = Some(Notice {
            sequence: self.next,
            app: if completion.kind == Kind::Save {
                App::Notes
            } else {
                App::Files
            },
            title: match (completion.kind, success) {
                (Kind::Save, true) => b"Nota guardada",
                (Kind::Save, false) => b"Gravacao sem sucesso",
                (Kind::Remove, true) => b"Ficheiro removido",
                (Kind::Remove, false) => b"Remocao sem sucesso",
                (Kind::Copy(_), true) => b"Ficheiro copiado",
                (Kind::Copy(_), false) => b"Copia sem sucesso",
            },
            detail,
            name: completion.name,
            success,
            read: false,
        });
        self.toast = (!self.quiet).then_some(self.next);
        self.next = next;
        self.len = (self.len + 1).min(CAPACITY);
    }
    pub fn at(&self, row: usize) -> Option<Notice> {
        self.rows.get(row).copied().flatten()
    }
    pub fn by_row(&self, row: usize) -> Option<&Notice> {
        self.rows.get(row).and_then(Option::as_ref)
    }
    pub fn get(&self, sequence: u64) -> Option<&Notice> {
        self.rows.iter().flatten().find(|n| n.sequence == sequence)
    }
    pub fn remove(&mut self, sequence: u64) -> bool {
        let Some(at) =
            (0..self.len).find(|&i| self.rows[i].is_some_and(|n| n.sequence == sequence))
        else {
            return false;
        };
        self.rows.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.rows[self.len] = None;
        if self.toast == Some(sequence) {
            self.toast = None;
        }
        true
    }
    pub fn unread(&self) -> usize {
        self.rows.iter().flatten().filter(|n| !n.read).count()
    }
    pub fn mark(&mut self, sequence: u64) {
        for n in self.rows.iter_mut().flatten() {
            if n.sequence == sequence {
                n.read = true;
            }
        }
    }
    pub fn mark_all(&mut self) {
        for n in self.rows.iter_mut().flatten() {
            n.read = true;
        }
        self.toast = None;
    }
    pub fn clear_read(&mut self) {
        let mut keep = 0;
        for i in 0..self.len {
            if self.rows[i].is_some_and(|n| !n.read) {
                self.rows[keep] = self.rows[i];
                keep += 1;
            }
        }
        self.rows[keep..].fill(None);
        self.len = keep;
        if self
            .toast
            .is_some_and(|seq| !self.rows.iter().flatten().any(|n| n.sequence == seq))
        {
            self.toast = None;
        }
    }
}
