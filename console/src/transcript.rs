//! Export the last ten non-padding display rows of the visible Terminal page.
use crate::{
    buffer::Buffer,
    layout::{COLS, ROWS},
    scrollback::Scrollback,
};
pub const LINES: usize = 10;
pub fn button(layout: &crate::layout::Layout) -> crate::layout::Rect {
    crate::layout::Rect::new(248, layout.window.y + 8, 48, 24)
}
pub fn export(history: &Scrollback, live: &[u8], out: &mut Buffer<1024>) -> usize {
    out.clear();
    let mut end = ROWS;
    while end > 0 && history.line(live, end - 1).iter().all(|&b| b == b' ') {
        end -= 1;
    }
    let start = end.saturating_sub(LINES);
    for row in start..end {
        let bytes = history.line(live, row);
        let len = bytes.iter().rposition(|&b| b != b' ').map_or(0, |p| p + 1);
        // 10*(92+1) fits the destination, so no partial transcript is possible.
        let _ = out.insert(&bytes[..len]);
        let _ = out.insert(b"\n");
    }
    const {
        assert!(LINES * (COLS + 1) <= 1024);
    };
    end - start
}
