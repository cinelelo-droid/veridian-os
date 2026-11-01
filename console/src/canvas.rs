//! Clipped integer-only canvas. Shapes compose over known fixed desktop layers.
use crate::fonts::Font;
pub use crate::layout::{HEIGHT, WIDTH};

pub trait Pixels {
    fn pixel(&mut self, x: usize, y: usize, colour: u32);
    /// Exclusive two-axis clip bounds for progressive and damaged-region composition.
    fn bounds(&self) -> (usize, usize, usize, usize) {
        (0, 0, WIDTH, HEIGHT)
    }
}

pub fn blend(foreground: u32, background: u32, alpha: u8) -> u32 {
    if alpha == 0 {
        return background;
    }
    if alpha == 255 {
        return foreground;
    }
    let alpha = u32::from(alpha);
    let mut colour = 0;
    for shift in [0, 8, 16] {
        let fg = (foreground >> shift) & 255;
        let bg = (background >> shift) & 255;
        colour |= ((fg * alpha + bg * (255 - alpha) + 127) / 255) << shift;
    }
    colour
}

#[derive(Clone, Copy)]
pub struct Wallpaper {
    pub top: u32,
    pub bottom: u32,
    pub blue: u32,
    pub peach: u32,
}

impl Wallpaper {
    pub fn at(self, x: usize, y: usize) -> u32 {
        let base = blend(self.bottom, self.top, (y.min(HEIGHT) * 255 / HEIGHT) as u8);
        let dx = x as i32 - 760;
        let dy = y as i32 - 90;
        let blue = (330_000i32 - dx * dx - dy * dy).max(0) as u32 * 140 / 330_000;
        let dx = x as i32 - 55;
        let dy = y as i32 - 540;
        let peach = (230_000i32 - dx * dx - dy * dy).max(0) as u32 * 180 / 230_000;
        blend(self.peach, blend(self.blue, base, blue as u8), peach as u8)
    }
}

#[derive(Clone, Copy)]
pub struct Tint {
    pub colour: u32,
    pub alpha: u8,
}

impl Tint {
    pub const NONE: Self = Self {
        colour: 0,
        alpha: 0,
    };
}

#[derive(Clone, Copy)]
pub enum Paint {
    Solid(u32),
    Wallpaper(Wallpaper),
    Layers(Wallpaper, [Tint; 2]),
    Split(u32, u32, usize, usize, u32),
    Gradient(u32, u32, usize, usize),
    /// AQ04 vibrancy: the cached material behind the menu bar / Dock;
    /// outside any registered region the solid fallback is used.
    Backdrop(u32),
}

/// AQ04 — material regions registered by the native compositor. Disabled
/// (host proofs, no off-screen VRAM) means every `Backdrop` is its fallback.
pub struct Backdrop {
    pub enabled: bool,
    pub base: usize,
    /// (x, y, width, height, cache offset in pixels), cache stride = width.
    pub regions: [(usize, usize, usize, usize, usize); 2],
    pub count: usize,
}
pub static mut BACKDROP: Backdrop = Backdrop { enabled: false, base: 0, regions: [(0, 0, 0, 0, 0); 2], count: 0 };

/// Out of line and cold so `Paint::at` callers keep their frames.
#[cold]
#[inline(never)]
fn backdrop_or(fallback: u32, x: usize, y: usize) -> u32 {
    backdrop(x, y).unwrap_or(fallback)
}

#[inline(never)]
pub fn backdrop(x: usize, y: usize) -> Option<u32> {
    // SAFETY: provider-only state; `base` addresses the mapped arena whose
    // regions were validated when registered.
    unsafe {
        let b = &*(&raw const BACKDROP);
        if !b.enabled {
            return None;
        }
        for &(rx, ry, w, h, off) in &b.regions[..b.count] {
            if x >= rx && x < rx + w && y >= ry && y < ry + h {
                return Some((b.base as *const u32).add(off + (y - ry) * w + (x - rx)).read_volatile() & 0x00ff_ffff);
            }
        }
        None
    }
}

/// The material version of a solid surface paint when vibrancy is live.
pub fn vibrant(paint: Paint) -> Paint {
    // SAFETY: provider-only read of a plain flag.
    match (paint, unsafe { (*(&raw const BACKDROP)).enabled }) {
        (Paint::Solid(c), true) => Paint::Backdrop(c),
        (other, true) => Paint::Backdrop(other.at(0, 0)),
        (other, false) => other,
    }
}

impl Paint {
    pub fn at(self, x: usize, y: usize) -> u32 {
        match self {
            Self::Solid(colour) => colour,
            Self::Wallpaper(wallpaper) => wallpaper.at(x, y),
            Self::Layers(wallpaper, layers) => {
                layers.iter().fold(wallpaper.at(x, y), |base, layer| {
                    blend(layer.colour, base, layer.alpha)
                })
            }
            Self::Split(top, bottom, start, height, paper) => {
                if y < start + height {
                    Self::Gradient(top, bottom, start, height).at(x, y)
                } else {
                    paper
                }
            }
            Self::Backdrop(fallback) => backdrop_or(fallback, x, y),
            Self::Gradient(top, bottom, start, height) => blend(
                bottom,
                top,
                (y.saturating_sub(start).min(height) * 255 / height.max(1)) as u8,
            ),
        }
    }
}

#[inline(never)]
pub fn rect(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    paint: Paint,
) {
    let (left, top, right, bottom) = pixels.bounds();
    for py in y.max(top)..y.saturating_add(height).min(HEIGHT).min(bottom) {
        for px in x.max(left)..x.saturating_add(width).min(WIDTH).min(right) {
            pixels.pixel(px, py, paint.at(px, py));
        }
    }
}

#[inline(never)]
pub fn rounded(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    radius: usize,
    paint: Paint,
    behind: Paint,
) {
    rounded_border(pixels, x, y, width, height, radius, paint, behind, None);
}

/// A covered interior needs no stores or wallpaper composition. Keep the
/// corner band so curved borders and shadows remain continuous.
pub fn rounded_border(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    radius: usize,
    paint: Paint,
    behind: Paint,
    cutout: Option<(usize, usize, usize, usize)>,
) {
    let radius = radius.min(width / 2).min(height / 2);
    let (left, top, right, bottom) = pixels.bounds();
    for py in y.max(top)..y.saturating_add(height).min(HEIGHT).min(bottom) {
        for px in x.max(left)..x.saturating_add(width).min(WIDTH).min(right) {
            if cutout.is_some_and(|(cx, cy, cw, ch)| {
                px >= cx && px < cx + cw && py >= cy && py < cy + ch
            }) {
                continue;
            }
            let lx = px - x;
            let ly = py - y;
            let mut coverage = 16;
            if radius > 0
                && (lx < radius || lx >= width - radius)
                && (ly < radius || ly >= height - radius)
            {
                let cx = if lx < radius {
                    radius * 8
                } else {
                    (width - radius) * 8
                };
                let cy = if ly < radius {
                    radius * 8
                } else {
                    (height - radius) * 8
                };
                coverage = 0;
                for sy in [1, 3, 5, 7] {
                    for sx in [1, 3, 5, 7] {
                        let dx = (lx * 8 + sx) as i64 - cx as i64;
                        let dy = (ly * 8 + sy) as i64 - cy as i64;
                        if dx * dx + dy * dy <= (radius * 8 * radius * 8) as i64 {
                            coverage += 1;
                        }
                    }
                }
            }
            if coverage == 16 {
                pixels.pixel(px, py, paint.at(px, py));
            } else if coverage != 0 {
                pixels.pixel(
                    px,
                    py,
                    blend(
                        paint.at(px, py),
                        behind.at(px, py),
                        (coverage * 255 / 16) as u8,
                    ),
                );
            }
        }
    }
}

pub fn shadow(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    radius: usize,
    wallpaper: Wallpaper,
    colour: u32,
) {
    for (spread, alpha) in [(10, 5), (7, 8), (4, 12), (2, 16)] {
        rounded_border(
            pixels,
            x.saturating_sub(spread),
            y.saturating_add(6).saturating_sub(spread),
            width + spread * 2,
            height + spread * 2,
            radius + spread,
            Paint::Layers(wallpaper, [Tint { colour, alpha }, Tint::NONE]),
            Paint::Wallpaper(wallpaper),
            Some((
                x + radius,
                y + radius,
                width.saturating_sub(radius * 2),
                height.saturating_sub(radius * 2),
            )),
        );
    }
}

#[inline(never)]
pub fn label(
    pixels: &mut dyn Pixels,
    mut x: usize,
    y: usize,
    bytes: &[u8],
    font: Font,
    colour: u32,
    behind: Paint,
) {
    if font.is_ui() && crate::text::ui_proportional() {
        crate::text::draw(pixels, x, y, bytes, crate::text::BODY, colour, behind);
        return;
    }
    let (left, top, right, bottom) = pixels.bounds();
    for &byte in bytes {
        if let Some(glyph) = font.glyph(byte) {
            let origin_x = x.saturating_add(glyph.x);
            let origin_y = y.saturating_add(glyph.y);
            for gy in top.saturating_sub(origin_y).min(glyph.height)
                ..bottom
                    .min(HEIGHT)
                    .saturating_sub(origin_y)
                    .min(glyph.height)
            {
                for gx in left.saturating_sub(origin_x).min(glyph.width)
                    ..right.min(WIDTH).saturating_sub(origin_x).min(glyph.width)
                {
                    let px = x.saturating_add(glyph.x).saturating_add(gx);
                    let py = y.saturating_add(glyph.y).saturating_add(gy);
                    let coverage = glyph.coverage[gy * glyph.width + gx];
                    if px < WIDTH && py < HEIGHT && coverage != 0 {
                        pixels.pixel(px, py, blend(colour, behind.at(px, py), coverage));
                    }
                }
            }
            x = x.saturating_add(glyph.advance);
        }
    }
}

/// Small icon strokes, with rounded caps and 4x4 coverage at their edges.
pub fn stroke(
    pixels: &mut dyn Pixels,
    a: (usize, usize),
    b: (usize, usize),
    width: usize,
    colour: u32,
    behind: Paint,
) {
    let (left, top, right, bottom) = pixels.bounds();
    let ax = a.0 as i64 * 8;
    let ay = a.1 as i64 * 8;
    let vx = b.0 as i64 * 8 - ax;
    let vy = b.1 as i64 * 8 - ay;
    let length = vx * vx + vy * vy;
    let radius = width as i64 * 4;
    if length == 0 {
        return;
    }
    for py in a.1.min(b.1).saturating_sub(width).max(top)
        ..a.1
            .max(b.1)
            .saturating_add(width + 1)
            .min(HEIGHT)
            .min(bottom)
    {
        for px in a.0.min(b.0).saturating_sub(width).max(left)
            ..a.0.max(b.0).saturating_add(width + 1).min(WIDTH).min(right)
        {
            let mut coverage = 0;
            for sy in [1, 3, 5, 7] {
                for sx in [1, 3, 5, 7] {
                    let dx = (px * 8 + sx) as i64 - ax;
                    let dy = (py * 8 + sy) as i64 - ay;
                    let dot = dx * vx + dy * vy;
                    let inside = if dot < 0 {
                        dx * dx + dy * dy <= radius * radius
                    } else if dot > length {
                        (dx - vx).pow(2) + (dy - vy).pow(2) <= radius * radius
                    } else {
                        (dx * vy - dy * vx).pow(2) <= radius * radius * length
                    };
                    if inside {
                        coverage += 1;
                    }
                }
            }
            if coverage != 0 {
                pixels.pixel(
                    px,
                    py,
                    blend(colour, behind.at(px, py), (coverage * 255 / 16) as u8),
                );
            }
        }
    }
}
