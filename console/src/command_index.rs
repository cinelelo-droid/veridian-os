//! Stable catalogue IDs with bounded, ranked token search and session collections.
use crate::workbench::CATALOG;
pub const LIMIT: usize = 128;
const _: () = assert!(CATALOG.len() <= LIMIT);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Favorites,
    Recent,
}
pub struct Index {
    pub favorites: u64,
    pub favorites_hi: u64,
    pub recent: [u8; 8],
    pub recent_len: usize,
    pub filter: Filter,
    pub order: [u8; LIMIT],
    pub len: usize,
    pub epoch: u64,
}
impl Index {
    pub const fn new() -> Self {
        let mut order = [0; LIMIT];
        let mut i = 0;
        while i < LIMIT {
            order[i] = i as u8;
            i += 1;
        }
        Self {
            favorites: 0,
            favorites_hi: 0,
            recent: [0; 8],
            recent_len: 0,
            filter: Filter::All,
            order,
            len: CATALOG.len(),
            epoch: 0,
        }
    }
    pub fn starred(&self, id: usize) -> bool {
        id < CATALOG.len()
            && (if id < 64 {
                self.favorites
            } else {
                self.favorites_hi
            }) & (1u64 << (id % 64))
                != 0
    }
    pub fn toggle(&mut self, id: usize) {
        if id < CATALOG.len() {
            let word = if id < 64 {
                &mut self.favorites
            } else {
                &mut self.favorites_hi
            };
            *word ^= 1u64 << (id % 64);
        }
    }
    pub fn visit(&mut self, id: usize) {
        if id >= CATALOG.len() {
            return;
        }
        let at = self.recent[..self.recent_len]
            .iter()
            .position(|&v| usize::from(v) == id)
            .unwrap_or(self.recent_len.min(7));
        for i in (1..=at).rev() {
            self.recent[i] = self.recent[i - 1];
        }
        self.recent[0] = id as u8;
        self.recent_len = (self.recent_len + usize::from(at == self.recent_len)).min(8);
    }
    pub fn cycle(&mut self) {
        self.filter = match self.filter {
            Filter::All => Filter::Favorites,
            Filter::Favorites => Filter::Recent,
            Filter::Recent => Filter::All,
        };
    }
    pub fn rebuild(&mut self, query: &[u8]) {
        self.len = 0;
        self.epoch = self.epoch.wrapping_add(1);
        for pos in 0..if self.filter == Filter::Recent {
            self.recent_len
        } else {
            CATALOG.len()
        } {
            let id = if self.filter == Filter::Recent {
                usize::from(self.recent[pos])
            } else {
                pos
            };
            if self.filter == Filter::Favorites && !self.starred(id) {
                continue;
            }
            let Some(score) = score(id, query) else {
                continue;
            };
            let mut at = self.len;
            while at > 0 && score < score_of(self.order[at - 1], query) {
                self.order[at] = self.order[at - 1];
                at -= 1;
            }
            self.order[at] = id as u8;
            self.len += 1;
        }
    }
    pub fn at(&self, row: usize) -> Option<usize> {
        self.order
            .get(row)
            .filter(|_| row < self.len)
            .copied()
            .map(usize::from)
    }
}
fn contains(b: &[u8], q: &[u8]) -> bool {
    q.is_empty() || b.windows(q.len()).any(|b| b.eq_ignore_ascii_case(q))
}
fn score_of(id: u8, q: &[u8]) -> u16 {
    score(usize::from(id), q).unwrap_or(u16::MAX)
}
fn score(id: usize, query: &[u8]) -> Option<u16> {
    let e = &CATALOG[id];
    if query.is_empty() {
        return Some(0);
    }
    if e.title.eq_ignore_ascii_case(query) {
        return Some(0);
    }
    let mut score = 1;
    for token in query
        .split(u8::is_ascii_whitespace)
        .filter(|b| !b.is_empty())
    {
        score += if e
            .title
            .get(..token.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(token))
        {
            0
        } else if contains(e.title, token) {
            1
        } else if contains(e.detail, token) {
            3
        } else {
            return None;
        };
    }
    Some(score)
}
