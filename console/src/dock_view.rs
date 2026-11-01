//! AQ08: macOS-style Dock. Pure geometry + painter.
//!
//! A rounded translucent shelf (tinted wallpaper until lane A's vibrancy
//! merges) holding the AQ06 app icons in the user's personalised order (U80
//! `dock_order`; hidden apps are simply absent), a separator, minimised
//! windows and the trash. Icons magnify under the pointer with a cosine
//! falloff, show a running dot, a tooltip label above the hovered icon and
//! bounce when an app is launched. Hit testing uses the same magnified
//! layout evaluated at the press position, so what you click is what you see.
use crate::app_icons;
use crate::canvas::{self, Paint, Pixels, Tint, Wallpaper};
use crate::icon_raster::{self, Ink, Mode};
use crate::icons::{self, Symbol};
use crate::layout::{HEIGHT, Rect, WIDTH};
use crate::text::{self, Align, BODY};

pub const BASE: usize = 40;
pub const MAX: usize = 60;
pub const GAP: usize = 10;
pub const PAD: usize = 10;
pub const SHELF_HEIGHT: usize = 56;
pub const MARGIN: usize = 5;
pub const SHELF_Y: usize = HEIGHT - MARGIN - SHELF_HEIGHT;
/// Icon bottom edge at rest (magnified icons grow upwards from here).
pub const ICON_BOTTOM: usize = SHELF_Y + 6 + BASE;
pub const SEPARATOR: usize = 13;
/// Half-width of the magnification influence, in pixels.
pub const RANGE: usize = 130;
pub const MAX_ENTRIES: usize = 16;
pub const BOUNCE_US: u64 = 1_000_000;
/// Region the Dock may touch (shelf, magnified icons, tooltip).
pub const REGION: Rect = Rect::new(0, ICON_BOTTOM - MAX - 34, WIDTH, HEIGHT - (ICON_BOTTOM - MAX - 34));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// An app launcher (AQ06 app icon index).
    App(usize),
    /// A minimised window of the app with this icon index.
    Minimized(usize),
    Trash,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Action/app id delivered when clicked.
    pub id: u8,
    pub kind: Kind,
    pub label: &'static [u8],
    pub running: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Slot {
    pub x: usize,
    pub y: usize,
    pub size: usize,
    /// Centre of the slot at rest (used for the falloff).
    pub rest: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub slots: [Slot; MAX_ENTRIES],
    pub len: usize,
    pub shelf: Rect,
    /// x of the separator line (0 when there is no separator).
    pub separator: usize,
}

/// (1 + cos(pi * d / RANGE)) / 2 in 1/4096, 0 beyond RANGE. Uses the
/// Bhaskara rational form cos(pi s) ~ (1 - 4s^2) / (1 + s^2) on [0, 1/2]
/// mirrored onto [1/2, 1] (max error < 0.002), integer only.
pub fn falloff(distance: usize) -> u32 {
    if distance >= RANGE {
        return 0;
    }
    let u = (distance * 4096 / RANGE) as i64; // 0..4096 = s * 4096
    let cos = |u: i64| -> i64 {
        let one = 4096i64 * 4096;
        (one - 4 * u * u) * 4096 / (one + u * u)
    };
    let c = if u <= 2048 { cos(u) } else { -cos(4096 - u) };
    ((4096 + c) / 2).clamp(0, 4096) as u32
}

pub fn magnified(distance: usize) -> usize {
    BASE + ((MAX - BASE) as u32 * falloff(distance) / 4096) as usize
}

fn separator_before(entries: &[Entry], i: usize) -> bool {
    i > 0 && matches!(entries[i - 1].kind, Kind::App(_)) && !matches!(entries[i].kind, Kind::App(_))
}

/// Dock layout with the pointer at `pointer` (x) when it hovers the Dock.
pub fn layout(entries: &[Entry], pointer: Option<usize>) -> Layout {
    let n = entries.len().min(MAX_ENTRIES);
    let entries = &entries[..n];
    let mut out = Layout { slots: [Slot::default(); MAX_ENTRIES], len: n, shelf: Rect::new(0, SHELF_Y, 0, SHELF_HEIGHT), separator: 0 };
    let seps = (0..n).filter(|&i| separator_before(entries, i)).count();
    let rest_total = n * (BASE + GAP) + seps * SEPARATOR + PAD * 2 - GAP;
    let rest_x = (WIDTH.saturating_sub(rest_total)) / 2;
    // Rest centres.
    let mut x = rest_x + PAD;
    for i in 0..n {
        if separator_before(entries, i) {
            x += SEPARATOR;
        }
        out.slots[i].rest = x + BASE / 2;
        x += BASE + GAP;
    }
    // Magnified sizes and total width.
    let mut total = PAD * 2 + seps * SEPARATOR;
    for i in 0..n {
        let size = match pointer {
            Some(px) => magnified(px.abs_diff(out.slots[i].rest)),
            None => BASE,
        };
        out.slots[i].size = size;
        total += size + if i + 1 < n { GAP } else { 0 };
    }
    let left = WIDTH.saturating_sub(total) / 2;
    let mut x = left + PAD;
    for i in 0..n {
        if separator_before(entries, i) {
            out.separator = x + SEPARATOR / 2 - GAP / 2;
            x += SEPARATOR;
        }
        let size = out.slots[i].size;
        out.slots[i].x = x;
        out.slots[i].y = ICON_BOTTOM - size;
        x += size + GAP;
    }
    out.shelf = Rect::new(left, SHELF_Y, total.min(WIDTH), SHELF_HEIGHT);
    out
}

/// Whether (x, y) is over the Dock at all (shelf or a magnified icon).
pub fn hovering(entries: &[Entry], x: usize, y: usize) -> bool {
    let l = layout(entries, Some(x));
    let top = (0..l.len).map(|i| l.slots[i].y).min().unwrap_or(SHELF_Y).min(SHELF_Y);
    y >= top && y < HEIGHT && x >= l.shelf.x && x < l.shelf.x + l.shelf.width
}

/// Entry under a press at (x, y), using the layout magnified at x.
pub fn hit(entries: &[Entry], x: usize, y: usize) -> Option<usize> {
    let l = layout(entries, Some(x));
    if y >= HEIGHT || y < SHELF_Y.min(ICON_BOTTOM - MAX) {
        return None;
    }
    (0..l.len).find(|&i| {
        let s = l.slots[i];
        x + GAP / 2 >= s.x && x < s.x + s.size + GAP / 2 && y + 2 >= s.y
    })
}

/// Hop height (px) of the launch bounce `elapsed` microseconds in:
/// two decaying parabolic hops, then rest.
pub fn bounce(elapsed: u64) -> usize {
    let hop = |t: u64, span: u64, height: u64| -> usize {
        // 4h t (1 - t) with t = t/span
        (4 * height * t * (span - t) / (span * span)) as usize
    };
    if elapsed < 500_000 {
        hop(elapsed, 500_000, 18)
    } else if elapsed < 850_000 {
        hop(elapsed - 500_000, 350_000, 8)
    } else {
        0
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub wallpaper: Wallpaper,
    pub shelf: u32,
    pub shelf_alpha: u8,
    pub rim: u32,
    pub dot: u32,
    pub tip: u32,
    pub tip_ink: u32,
    pub separator: u32,
}

impl Look {
    /// AQ04 vibrancy when the compositor arena holds the Dock material
    /// (`aqua::backdrops` registers rows SHELF_Y..+SHELF_HEIGHT); tinted
    /// wallpaper otherwise.
    pub fn shelf_paint(&self) -> Paint {
        canvas::vibrant(Paint::Layers(self.wallpaper, [Tint { colour: self.shelf, alpha: self.shelf_alpha }, Tint::NONE]))
    }
}

/// Per-paint dynamic state.
#[derive(Clone, Copy)]
pub struct Frame {
    pub pointer: Option<usize>,
    pub hovered: Option<usize>,
    /// (entry index, hop px)
    pub bouncing: Option<(usize, usize)>,
}

fn trash(pixels: &mut dyn Pixels, x: usize, y: usize, size: usize, behind: Paint) {
    let _ = icon_raster::render(pixels, x as i32 - 2, y as i32 - 1, size + 4, size + 4, behind, |p| {
        let u = icon_raster::px(1);
        let (ox, oy, s) = (2 * u, u, size as i32 * u);
        p.begin();
        p.round_rect(ox, oy + u, s, s, s * 58 / 256, 360);
        p.end(Mode::Union);
        p.paint(Ink::Solid(0x000000), 40);
        p.begin();
        p.round_rect(ox, oy, s, s, s * 58 / 256, 360);
        p.end(Mode::Union);
        p.paint(Ink::Vertical(0xf7f8fa, 0xc9ccd2, 1, size as i32), 235);
        p.begin();
        p.round_rect_outline(ox, oy, s, s, s * 58 / 256, u);
        p.end(Mode::Union);
        p.paint(Ink::Solid(0xffffff), 120);
    });
    let g = size * 62 / 100;
    icons::draw(pixels, x + (size - g) / 2, y + (size - g) / 2, g, Symbol::Trash, 0x5d6168, Paint::Gradient(0xeef0f3, 0xd3d6db, y, size));
}

fn minimized(pixels: &mut dyn Pixels, x: usize, y: usize, size: usize, icon: usize, behind: Paint) {
    let h = size * 3 / 4;
    let top = y + (size - h) / 2;
    canvas::rounded(pixels, x, top, size, h, 5, Paint::Solid(0xb9bcc2), behind);
    canvas::rounded(pixels, x + 1, top + 1, size - 2, h - 2, 4, Paint::Solid(0xfbfbfc), Paint::Solid(0xb9bcc2));
    canvas::rect(pixels, x + 2, top + 6, size - 4, 1, Paint::Solid(0xe1e2e5));
    for (i, c) in [0xff5f57u32, 0xfebc2e, 0x28c840].iter().enumerate() {
        canvas::rounded(pixels, x + 4 + i * 4, top + 2, 3, 3, 1, Paint::Solid(*c), Paint::Solid(0xfbfbfc));
    }
    let small = size / 2;
    app_icons::draw_index(pixels, x + size - small - 1, y + size - small - 1, small, icon, behind);
}

fn tooltip(pixels: &mut dyn Pixels, look: &Look, centre: usize, top: usize, label: &[u8]) {
    let w = text::measure(BODY, label) + 20;
    let h = 22;
    let x = centre.saturating_sub(w / 2).clamp(4, WIDTH - w - 4);
    let y = top.saturating_sub(h + 9);
    let wall = Paint::Wallpaper(look.wallpaper);
    let fill = Paint::Solid(look.tip);
    canvas::rounded(pixels, x, y, w, h, 6, Paint::Solid(canvas::blend(0, look.tip, 50)), wall);
    canvas::rounded(pixels, x + 1, y + 1, w - 2, h - 2, 5, fill, Paint::Solid(canvas::blend(0, look.tip, 50)));
    // Little arrow pointing at the icon.
    for row in 0..5 {
        canvas::rect(pixels, centre - 5 + row, y + h - 1 + row, 11 - row * 2, 1, fill);
    }
    text::draw_in(pixels, x, y + 3, w, label, BODY, Align::Center, look.tip_ink, fill);
}

/// Paints the Dock. `entries` in display order.
pub fn paint(pixels: &mut dyn Pixels, look: &Look, entries: &[Entry], frame: &Frame) {
    let l = layout(entries, frame.pointer);
    let wall = Paint::Wallpaper(look.wallpaper);
    let shelf = look.shelf_paint();
    let s = l.shelf;
    canvas::shadow(pixels, s.x, s.y, s.width, s.height, 18, look.wallpaper, 0x000000);
    canvas::rounded(pixels, s.x, s.y, s.width, s.height, 18, Paint::Solid(look.rim), wall);
    canvas::rounded(pixels, s.x + 1, s.y + 1, s.width - 2, s.height - 2, 17, shelf, Paint::Solid(look.rim));
    if l.separator != 0 {
        canvas::rect(pixels, l.separator, s.y + 10, 1, s.height - 20, Paint::Solid(look.separator));
    }
    for i in 0..l.len {
        let slot = l.slots[i];
        let hop = match frame.bouncing {
            Some((b, h)) if b == i => h,
            _ => 0,
        };
        let y = slot.y - hop;
        // Above the shelf the icon sits over wallpaper, inside over the shelf.
        let behind = if y + slot.size / 2 < s.y { wall } else { shelf };
        match entries[i].kind {
            Kind::App(icon) => {
                app_icons::draw_index(pixels, slot.x, y, slot.size, icon, behind);
            }
            Kind::Minimized(icon) => minimized(pixels, slot.x, y, slot.size, icon, behind),
            Kind::Trash => trash(pixels, slot.x, y, slot.size, behind),
        }
        if entries[i].running {
            canvas::rounded(pixels, slot.x + slot.size / 2 - 2, s.y + s.height - 7, 4, 4, 2, Paint::Solid(look.dot), shelf);
        }
    }
    if let Some(h) = frame.hovered.filter(|&h| h < l.len) {
        let slot = l.slots[h];
        tooltip(pixels, look, slot.x + slot.size / 2, slot.y, entries[h].label);
    }
}
