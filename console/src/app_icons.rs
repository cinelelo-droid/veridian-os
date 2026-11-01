//! AQ06: macOS-style app icons for every Dock/launcher application.
//!
//! Each icon is a continuous-corner "squircle" with a vertical gradient, a
//! soft two-step drop shadow, a faint top highlight and an anti-aliased
//! vector glyph from `icons`. Colours are fixed per app (like macOS app
//! icons, they do not follow the light/dark theme).

use crate::canvas::{Paint, Pixels};
use crate::icon_raster::{self, Ink, Mode, Painter};
use crate::icons::{self, Frame256, Symbol};
use core::sync::atomic::{AtomicBool, Ordering};

/// On in the console binary; the inherited Track U host gates pin the old
/// flat icon pixels, so test builds start with it off (AQ06 tests enable it).
static ENABLED: AtomicBool = AtomicBool::new(!cfg!(test));

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Visual recipe for one app icon.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub top: u32,
    pub bottom: u32,
    pub symbol: Symbol,
    pub glyph: u32,
    /// Glyph box as a fraction of the icon edge, in 1/256.
    pub glyph_scale: i32,
}

/// App icons in `actions::Icon` declaration order (the same index the
/// theme's flat icon faces use), kept local so this module stays free of
/// the action catalogue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Terminal,
    Files,
    Processes,
    Help,
    Preferences,
    Notes,
    Calculator,
}

impl Icon {
    pub fn from_index(index: usize) -> Option<Icon> {
        ALL.get(index).copied()
    }
}

pub const ALL: [Icon; 7] = [
    Icon::Terminal,
    Icon::Files,
    Icon::Processes,
    Icon::Help,
    Icon::Preferences,
    Icon::Notes,
    Icon::Calculator,
];

pub fn style(app: Icon) -> Style {
    match app {
        Icon::Terminal => Style { top: 0x4a4d52, bottom: 0x1c1d20, symbol: Symbol::Terminal, glyph: 0xf2f2f2, glyph_scale: 150 },
        Icon::Files => Style { top: 0x6ec3ff, bottom: 0x1a6fe0, symbol: Symbol::Folder, glyph: 0xffffff, glyph_scale: 160 },
        Icon::Processes => Style { top: 0x3a3f45, bottom: 0x15181b, symbol: Symbol::Chart, glyph: 0x34d058, glyph_scale: 160 },
        Icon::Help => Style { top: 0x8fd3ff, bottom: 0x2c86f0, symbol: Symbol::Question, glyph: 0xffffff, glyph_scale: 150 },
        Icon::Preferences => Style { top: 0xc9ccd1, bottom: 0x8a8f96, symbol: Symbol::Gear, glyph: 0x3d4148, glyph_scale: 170 },
        Icon::Notes => Style { top: 0xfffdf4, bottom: 0xf1ead2, symbol: Symbol::Note, glyph: 0xc9a227, glyph_scale: 150 },
        Icon::Calculator => Style { top: 0x5b5e63, bottom: 0x2b2d30, symbol: Symbol::Calculator, glyph: 0xff9f0a, glyph_scale: 150 },
    }
}

/// Corner radius as a fraction of the edge (macOS Big Sur grid: ~22.5%).
const RADIUS: i32 = 58;
/// Corner smoothing (see `Painter::round_rect`).
const SMOOTH: i32 = 360;

/// Paints the icon inside `painter` with its squircle at (`ox`, `oy`) whole
/// pixels and edge `size` px.
pub fn paint(painter: &mut Painter, ox: i32, oy: i32, size: i32, app: Icon) {
    let style = style(app);
    let unit = icon_raster::px(1);
    let (x, y, s) = (ox * unit, oy * unit, size * unit);
    let r = s * RADIUS / 256;
    // Soft shadow: two offset, slightly grown squircles at low alpha.
    painter.begin();
    painter.round_rect(x - unit / 2, y + unit, s + unit, s + unit, r, SMOOTH);
    painter.end(Mode::Union);
    painter.paint(Ink::Solid(0x000000), 34);
    painter.begin();
    painter.round_rect(x, y + unit / 2, s, s + unit / 2, r, SMOOTH);
    painter.end(Mode::Union);
    painter.paint(Ink::Solid(0x000000), 46);
    // Body with a vertical gradient.
    painter.begin();
    painter.round_rect(x, y, s, s, r, SMOOTH);
    painter.end(Mode::Union);
    painter.paint(Ink::Vertical(style.top, style.bottom, oy, oy + size), 255);
    // Top highlight: a thin lighter band clipped to the upper body.
    painter.begin();
    painter.round_rect(x + unit / 2, y + unit / 2, s - unit, s * 2 / 5, r, SMOOTH);
    painter.end(Mode::Union);
    painter.begin();
    painter.round_rect(x + unit / 2, y + unit + unit / 2, s - unit, s, r, SMOOTH);
    painter.end(Mode::Cut);
    painter.paint(Ink::Solid(0xffffff), 40);
    if app == Icon::Notes {
        // Yellow header band like a notepad.
        painter.begin();
        painter.round_rect(x, y, s, s, r, SMOOTH);
        painter.end(Mode::Union);
        painter.begin();
        painter.polygon(&[(x, y + s * 2 / 7), (x + s, y + s * 2 / 7), (x + s, y + s), (x, y + s)]);
        painter.end(Mode::Cut);
        painter.paint(Ink::Vertical(0xffd84a, 0xf5c518, oy, oy + size * 2 / 7), 255);
    }
    let glyph = s * style.glyph_scale / 256;
    let frame = Frame256 {
        ox: x + (s - glyph) / 2,
        oy: y + (s - glyph) / 2 + if app == Icon::Notes { s / 14 } else { 0 },
        size: glyph,
    };
    icons::trace(painter, frame, icons::data(style.symbol));
    painter.paint(Ink::Solid(style.glyph), 255);
}

/// `draw` for an `actions::Icon` given as its declaration index.
pub fn draw_index(pixels: &mut dyn Pixels, x: usize, y: usize, size: usize, index: usize, behind: Paint) -> bool {
    match Icon::from_index(index) {
        Some(app) => draw(pixels, x, y, size, app, behind),
        None => false,
    }
}

/// Draws the app icon with its top-left at (`x`, `y`) and edge `size` px
/// (shadow spills 1 px left/right and 2 px below). Returns false when the
/// icon was not drawn (disabled, too large or busy).
pub fn draw(pixels: &mut dyn Pixels, x: usize, y: usize, size: usize, app: Icon, behind: Paint) -> bool {
    if !enabled() || size + 4 > icon_raster::EDGE {
        return false;
    }
    icon_raster::render(pixels, x as i32 - 2, y as i32 - 1, size + 4, size + 4, behind, |painter| {
        paint(painter, 2, 1, size as i32, app);
    })
}
