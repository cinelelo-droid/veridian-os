//! A bounded browser-style trail of application locations; no document snapshots.
use crate::actions::App;
pub const CAPACITY: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub app: App,
    pub space: usize,
}
const EMPTY: Location = Location {
    app: App::Terminal,
    space: 0,
};
pub struct Trail {
    pub entries: [Location; CAPACITY],
    pub len: usize,
    pub cursor: usize,
    pub generation: u64,
    pub replaying: bool,
}
impl Trail {
    pub const fn new() -> Self {
        Self {
            entries: [EMPTY; CAPACITY],
            len: 1,
            cursor: 0,
            generation: 0,
            replaying: false,
        }
    }
    #[inline(never)]
    pub fn record(&mut self, app: App, space: usize) {
        let location = Location { app, space };
        if self.replaying || space >= 4 || self.entries[self.cursor] == location {
            return;
        }
        self.len = self.cursor + 1;
        if self.len == CAPACITY {
            self.entries.copy_within(1..CAPACITY, 0);
            self.len -= 1;
        }
        self.entries[self.len] = location;
        self.len += 1;
        self.cursor = self.len - 1;
        self.generation = self.generation.wrapping_add(1);
    }
    pub fn previous(&self) -> Option<usize> {
        self.cursor.checked_sub(1)
    }
    pub fn next(&self) -> Option<usize> {
        (self.cursor + 1 < self.len).then_some(self.cursor + 1)
    }
    pub fn clear(&mut self, app: App, space: usize) {
        self.entries.fill(EMPTY);
        self.entries[0] = Location { app, space };
        self.len = 1;
        self.cursor = 0;
        self.generation = self.generation.wrapping_add(1);
    }
}
