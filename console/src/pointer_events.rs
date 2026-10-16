//! Ordered pointer edges; adjacent motion coalesces until the next input boundary.
//! The input lease owns Stream. A refused event cancels its complete gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Start,
    Move,
    End,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intent {
    pub id: usize,
    pub phase: Phase,
    pub x: usize,
    pub y: usize,
}
pub struct Stream {
    sequence: usize,
    active: Option<usize>,
    pending: Option<Intent>,
}
impl Stream {
    pub const fn new() -> Self {
        Self {
            sequence: 0,
            active: None,
            pending: None,
        }
    }
    pub fn start(&mut self, x: usize, y: usize) -> Option<Intent> {
        self.sequence = self.sequence.checked_add(1)?;
        self.pending = None;
        self.active = Some(self.sequence);
        Some(Intent {
            id: self.sequence,
            phase: Phase::Start,
            x,
            y,
        })
    }
    pub fn sample(&mut self, x: usize, y: usize, held: bool) -> Option<Intent> {
        let id = self.active?;
        let intent = Intent {
            id,
            phase: if held { Phase::Move } else { Phase::End },
            x,
            y,
        };
        if held {
            self.pending = Some(intent);
            None
        } else {
            self.active = None;
            self.pending = None;
            Some(intent)
        }
    }
    pub fn flush(&mut self) -> Option<Intent> {
        self.pending.take()
    }
    pub fn cancel(&mut self) -> Option<usize> {
        self.pending = None;
        self.active.take()
    }
    pub fn refused(&mut self, id: usize) {
        if self.active == Some(id) {
            self.cancel();
        }
    }
}
