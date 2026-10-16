//! Shared bounded scrollbar geometry and integer-only pointer mapping.
use crate::{
    canvas::{self, Paint, Pixels},
    layout::Rect,
    theme::Theme,
};
pub const NOTES: Rect = Rect::new(748, 204, 12, 232);
pub const FILES: Rect = Rect::new(748, 160, 12, 256);
pub const PREVIEW: Rect = Rect::new(748, 180, 12, 224);
pub const MONITOR: Rect = Rect::new(740, 280, 12, 168);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
    pub total: usize,
    pub page: usize,
    pub top: usize,
}
impl Scroll {
    pub fn new(total: usize, page: usize, top: usize) -> Self {
        let page = page.max(1);
        Self {
            total,
            page,
            top: top.min(total.saturating_sub(page)),
        }
    }
    pub fn limit(self) -> usize {
        self.total.saturating_sub(self.page)
    }
    pub fn thumb(self, track: Rect) -> Rect {
        // Models are admitted at <=1025 visual rows; saturate arithmetic at the boundary.
        let height = track
            .height
            .saturating_mul(self.page)
            .checked_div(self.total.max(1))
            .unwrap_or(track.height)
            .max(16)
            .min(track.height);
        let travel = track.height - height;
        let offset = self
            .top
            .saturating_mul(travel)
            .checked_div(self.limit())
            .unwrap_or(0);
        Rect::new(track.x, track.y.saturating_add(offset), track.width, height)
    }
    pub fn drag(self, track: Rect, y: usize, grab: usize) -> usize {
        let travel = track.height - self.thumb(track).height;
        let offset = y.saturating_sub(track.y).saturating_sub(grab).min(travel);
        if travel == 0 {
            0
        } else {
            offset
                .saturating_mul(self.limit())
                .saturating_add(travel / 2)
                / travel
        }
    }
    /// Page once on a track click; grabbing the thumb preserves its click offset.
    pub fn press(self, track: Rect, y: usize) -> (usize, Option<usize>) {
        let thumb = self.thumb(track);
        if y < thumb.y {
            (self.top.saturating_sub(self.page), None)
        } else if y >= thumb.y + thumb.height {
            (self.top.saturating_add(self.page).min(self.limit()), None)
        } else {
            (self.top, Some(y - thumb.y))
        }
    }
}
pub fn paint(pixels: &mut impl Pixels, theme: &Theme, track: Rect, scroll: Scroll) {
    if scroll.limit() == 0 {
        return;
    }
    let bg = Paint::Solid(theme.palette.paper);
    canvas::rounded(
        pixels,
        track.x,
        track.y,
        track.width,
        track.height,
        track.width / 2,
        Paint::Solid(theme.palette.menu),
        bg,
    );
    let thumb = scroll.thumb(track);
    canvas::rounded(
        pixels,
        thumb.x + 2,
        thumb.y,
        thumb.width.saturating_sub(4),
        thumb.height,
        4,
        Paint::Solid(theme.palette.muted),
        Paint::Solid(theme.palette.menu),
    );
}
