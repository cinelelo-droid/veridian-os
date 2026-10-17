//! Bounded case-insensitive ASCII search; offsets always refer to the original bytes.
use crate::buffer::Buffer;
pub struct Search {
    pub query: Buffer<32>,
    pub open: bool,
    pub editing: bool,
    pub replace: crate::text_replace::Panel,
}
impl Search {
    pub const fn new() -> Self {
        Self {
            query: Buffer::new(),
            open: false,
            editing: false,
            replace: crate::text_replace::Panel::new(),
        }
    }
    pub fn matches(&self, text: &[u8], at: usize) -> bool {
        let q = self.query.value();
        !q.is_empty()
            && text
                .get(at..at.saturating_add(q.len()))
                .is_some_and(|s| s.eq_ignore_ascii_case(q))
    }
    pub fn count(&self, text: &[u8]) -> usize {
        (0..text.len()).filter(|&i| self.matches(text, i)).count()
    }
    /// Include overlapping matches and wrap once; a reverse search excludes its boundary.
    pub fn next(&self, text: &[u8], boundary: usize, reverse: bool) -> Option<usize> {
        if text.is_empty() {
            return None;
        }
        let boundary = boundary.min(text.len());
        if reverse {
            (0..boundary)
                .rev()
                .chain((boundary..text.len()).rev())
                .find(|&i| self.matches(text, i))
        } else {
            (boundary..text.len())
                .chain(0..boundary)
                .find(|&i| self.matches(text, i))
        }
    }
}
