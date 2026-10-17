//! Bounded navigation metadata. Replaying a file always requests fresh bytes.
use crate::{
    file_places::{Mode, Place},
    files::Root,
    layout::Rect,
};
pub const BACK: Rect = Rect::new(100, 104, 28, 28);
pub const FORWARD: Rect = Rect::new(136, 104, 28, 28);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Root(Root),
    Places(Mode),
    File(Place),
}
pub struct History {
    locations: [Location; 8],
    pub position: usize,
    pub len: usize,
}
impl History {
    pub const fn new() -> Self {
        Self {
            locations: [Location::Root(Root::Disk); 8],
            position: 0,
            len: 1,
        }
    }
    pub fn visit(&mut self, location: Location) {
        if self.locations[self.position] == location {
            return;
        }
        self.len = self.position + 1;
        if self.len == 8 {
            self.locations.copy_within(1..8, 0);
            self.len -= 1;
        }
        self.locations[self.len] = location;
        self.position = self.len;
        self.len += 1;
    }
    pub fn can_step(&self, forward: bool) -> bool {
        if forward {
            self.position + 1 < self.len
        } else {
            self.position != 0
        }
    }
    pub fn step(&mut self, forward: bool) -> Option<Location> {
        if !self.can_step(forward) {
            return None;
        }
        if forward {
            self.position += 1;
        } else {
            self.position -= 1;
        }
        Some(self.locations[self.position])
    }
}
