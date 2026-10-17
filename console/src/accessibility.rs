//! Session appearance transforms. The built-in theme catalogue stays immutable.
use crate::{canvas::Tint, theme::Theme};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub contrast: bool,
    pub caret: bool,
}
impl Settings {
    pub const fn new() -> Self {
        Self {
            contrast: false,
            caret: false,
        }
    }
}
pub fn apply(base: &Theme, settings: Settings) -> Theme {
    let mut theme = *base;
    theme.strong_caret = settings.caret;
    if settings.contrast {
        let dark = base.palette.paper < 0x808080;
        let p = &mut theme.palette;
        p.paper = if dark { 0x000000 } else { 0xffffff };
        p.ink = if dark { 0xffffff } else { 0x000000 };
        p.menu = if dark { 0x181818 } else { 0xf0f0f0 };
        p.muted = if dark { 0xdddddd } else { 0x333333 };
        p.accent = if dark { 0xffd700 } else { 0x1639b9 };
        p.menu_border = p.muted;
        p.window_border = p.ink;
        p.window_rule = p.muted;
        p.title_top = p.menu;
        p.title_bottom = p.menu;
        p.title_ink = p.ink;
        p.hint = p.ink;
        p.dock = Tint {
            colour: p.paper,
            alpha: 255,
        };
        p.dock_ink = p.ink;
        p.dock_muted = p.muted;
        p.ready = if dark { 0x70ff70 } else { 0x006600 };
        p.waiting = if dark { 0xffd700 } else { 0x734500 };
        let background = if dark { 0x101010 } else { 0xeeeeee };
        p.shadow = background;
        theme.wallpaper.top = background;
        theme.wallpaper.bottom = background;
        theme.wallpaper.blue = background;
        theme.wallpaper.peach = background;
    }
    theme
}
pub fn caret_width(theme: &Theme) -> usize {
    if theme.strong_caret { 4 } else { 2 }
}
