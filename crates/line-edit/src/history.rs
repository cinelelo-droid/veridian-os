//! Command-history navigation (pure). The ring itself lives with the
//! shell (absolute entry numbers survive eviction); the editor only
//! needs to read it, through [`Entries`].

/// Read access to a history ring with absolute entry numbers: live
/// entries are `oldest()..=total()` (`total() == 0`: empty ring).
pub trait Entries {
    fn total(&self) -> usize;
    fn oldest(&self) -> usize;
    fn get(&self, entry: usize) -> Option<&[u8]>;
}

/// The empty history (editors that do not recall lines).
pub struct NoEntries;

impl Entries for NoEntries {
    fn total(&self) -> usize {
        0
    }
    fn oldest(&self) -> usize {
        1
    }
    fn get(&self, _entry: usize) -> Option<&[u8]> {
        None
    }
}

/// Whether `line` should be recorded: blank lines and a line equal to
/// the newest entry (consecutive duplicate) are not.
pub fn should_record<E: Entries + ?Sized>(h: &E, line: &[u8]) -> bool {
    if line.iter().all(|&b| b == b' ') {
        return false;
    }
    match h.get(h.total()) {
        Some(last) => last != line,
        None => true,
    }
}

/// Capacity of the stashed unfinished line (the shell's `LINE_CAP`).
pub const STASH_CAP: usize = 128;

/// Navigation cursor: `pos == 0` means "editing the live line".
#[derive(Clone, Copy)]
pub struct Nav {
    pub pos: usize,
    stash: [u8; STASH_CAP],
    stash_len: usize,
}

impl Nav {
    pub const fn new() -> Self {
        Nav { pos: 0, stash: [0; STASH_CAP], stash_len: 0 }
    }

    /// Save the live line the first time the user leaves it.
    pub fn stash(&mut self, line: &[u8]) {
        let n = line.len().min(STASH_CAP);
        self.stash[..n].copy_from_slice(&line[..n]);
        self.stash_len = n;
    }

    pub fn stashed(&self) -> &[u8] {
        &self.stash[..self.stash_len]
    }

    /// Entry number to show for Up, if any (`None`: stay).
    pub fn up<E: Entries + ?Sized>(&self, h: &E) -> Option<usize> {
        let total = h.total();
        if total == 0 {
            return None;
        }
        let target = if self.pos == 0 { total } else { self.pos - 1 };
        if target < h.oldest() || target == 0 {
            return None;
        }
        Some(target)
    }

    /// `Some(Some(e))`: show entry e; `Some(None)`: back to the live
    /// line; `None`: already on the live line.
    pub fn down<E: Entries + ?Sized>(&self, h: &E) -> Option<Option<usize>> {
        if self.pos == 0 {
            return None;
        }
        let target = self.pos + 1;
        if target > h.total() {
            Some(None)
        } else {
            Some(Some(target))
        }
    }
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}
