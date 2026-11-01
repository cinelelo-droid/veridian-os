//! AQ09: macOS window chrome. Pure geometry + painter.
//!
//! Traffic lights (close / minimise / zoom) with glyphs while the pointer is
//! over the group and grey when the window is inactive, a centred Inter
//! semibold title on the unified title bar, resize zones on every edge and
//! corner with the matching cursor, double-click-to-zoom on the title bar.
//! The console admits two window geometries (centred and maximised work
//! area), so an edge drag shows a live outline and snaps to the nearer one.
use crate::canvas::{self, Paint, Pixels};
use crate::cursors::Shape;
use crate::icon_raster::{self, Ink, Mode, Painter};
use crate::layout::{Rect, HEIGHT, WIDTH};
use crate::text::{self, Align, EMPHASIS};

pub const LIGHT: usize = 13;
pub const LIGHT_STEP: usize = 19;
pub const BAND: usize = 5;
pub const SNAP: usize = 24;
pub const DOUBLE_US: u64 = 450_000;
/// Work area: below the menu bar, above the Dock shelf.
pub const WORK: Rect = Rect::new(0, 28, WIDTH, 502);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    Close,
    Minimize,
    Zoom,
}

pub const LIGHTS: [Light; 3] = [Light::Close, Light::Minimize, Light::Zoom];

/// Box of light `i` (matches `session::hit_control`'s 19 px cells).
pub fn light_rect(window: Rect, i: usize) -> Rect {
    Rect::new(window.x + 15 + i * LIGHT_STEP, window.y + 14, LIGHT, LIGHT)
}

/// The whole traffic-light group (hover reveals all three glyphs).
pub fn lights_rect(window: Rect) -> Rect {
    Rect::new(window.x + 12, window.y + 11, LIGHT_STEP * 3, LIGHT_STEP)
}

pub fn light_at(window: Rect, x: usize, y: usize) -> Option<Light> {
    (0..3).find_map(|i| {
        let r = Rect::new(window.x + 12 + i * LIGHT_STEP, window.y + 11, LIGHT_STEP, LIGHT_STEP);
        contains(r, x, y).then_some(LIGHTS[i])
    })
}

pub fn contains(r: Rect, x: usize, y: usize) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.width && y < r.y + r.height
}

/// Draggable title strip (excluding the lights).
pub fn in_title(window: Rect, title_height: usize, x: usize, y: usize) -> bool {
    contains(Rect::new(window.x, window.y, window.width, title_height), x, y) && !contains(lights_rect(window), x, y)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

/// Resize zone under (x, y): a band straddling each edge, corners first.
pub fn zone(window: Rect, x: usize, y: usize) -> Option<Edge> {
    let (x0, y0) = (window.x as isize, window.y as isize);
    let (x1, y1) = (x0 + window.width as isize, y0 + window.height as isize);
    let (x, y) = (x as isize, y as isize);
    let b = BAND as isize;
    if x < x0 - b || x >= x1 + b || y < y0 - b || y >= y1 + b {
        return None;
    }
    let corner = 3 * b;
    let left = x < x0 + b;
    let right = x >= x1 - b;
    let top = y < y0 + b;
    let bottom = y >= y1 - b;
    let near_left = x < x0 + corner;
    let near_right = x >= x1 - corner;
    let near_top = y < y0 + corner;
    let near_bottom = y >= y1 - corner;
    Some(match () {
        _ if (top && near_left) || (left && near_top) => Edge::NW,
        _ if (top && near_right) || (right && near_top) => Edge::NE,
        _ if (bottom && near_left) || (left && near_bottom) => Edge::SW,
        _ if (bottom && near_right) || (right && near_bottom) => Edge::SE,
        _ if top => Edge::N,
        _ if bottom => Edge::S,
        _ if left => Edge::W,
        _ if right => Edge::E,
        _ => return None,
    })
}

pub fn cursor_for(edge: Edge) -> Shape {
    match edge {
        Edge::N | Edge::S => Shape::ResizeV,
        Edge::E | Edge::W => Shape::ResizeH,
        Edge::NW | Edge::SE => Shape::ResizeNwse,
        Edge::NE | Edge::SW => Shape::ResizeNesw,
    }
}

/// Live outline while dragging `edge` from `start` to `now`.
pub fn preview(window: Rect, edge: Edge, start: (usize, usize), now: (usize, usize)) -> Rect {
    let dx = now.0 as isize - start.0 as isize;
    let dy = now.1 as isize - start.1 as isize;
    let (mut x0, mut y0) = (window.x as isize, window.y as isize);
    let (mut x1, mut y1) = (x0 + window.width as isize, y0 + window.height as isize);
    match edge {
        Edge::N | Edge::NE | Edge::NW => y0 += dy,
        Edge::S | Edge::SE | Edge::SW => y1 += dy,
        _ => {}
    }
    match edge {
        Edge::W | Edge::NW | Edge::SW => x0 += dx,
        Edge::E | Edge::NE | Edge::SE => x1 += dx,
        _ => {}
    }
    let (wx0, wy0) = (WORK.x as isize, WORK.y as isize);
    let (wx1, wy1) = (wx0 + WORK.width as isize, wy0 + WORK.height as isize);
    let x0 = x0.clamp(wx0, wx1 - 160);
    let y0 = y0.clamp(wy0, wy1 - 120);
    let x1 = x1.clamp(x0 + 160, wx1);
    let y1 = y1.clamp(y0 + 120, wy1);
    Rect::new(x0 as usize, y0 as usize, (x1 - x0) as usize, (y1 - y0) as usize)
}

/// Snap decision: true = maximised geometry. Growing by SNAP px past the
/// window maximises, shrinking a maximised one by SNAP restores.
pub fn snap(window: Rect, outline: Rect, maximized: bool) -> bool {
    let area = |r: Rect| r.width * r.height;
    if maximized {
        !(area(outline) + SNAP * window.width.max(window.height) <= area(window))
    } else {
        area(outline) >= area(window) + SNAP * window.width.max(window.height)
    }
}

/// Double-click detector on the title bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DoubleClick {
    last: Option<(u64, usize, usize)>,
}

impl DoubleClick {
    pub const fn new() -> Self {
        Self { last: None }
    }
    /// Records a press; true when it completes a double click.
    pub fn press(&mut self, now_us: u64, x: usize, y: usize) -> bool {
        if let Some((t, lx, ly)) = self.last {
            if now_us >= t && now_us - t <= DOUBLE_US && x.abs_diff(lx) <= 5 && y.abs_diff(ly) <= 5 {
                self.last = None;
                return true;
            }
        }
        self.last = Some((now_us, x, y));
        false
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub title: Paint,
    pub ink: u32,
    pub inactive_ink: u32,
}

const COLOURS: [(u32, u32, u32); 3] = [
    // (fill, rim, glyph)
    (0xff5f57, 0xe0443e, 0x4d0000),
    (0xfebc2e, 0xdea123, 0x995700),
    (0x28c840, 0x1aab29, 0x006500),
];
const INACTIVE: (u32, u32) = (0xdddde0, 0xc4c4c8);

fn glyph(p: &mut Painter, light: Light, cx: i32, cy: i32) {
    let u = icon_raster::px(1);
    let a = u * 7 / 2;
    p.begin();
    match light {
        Light::Close => {
            p.segment((cx - a + u / 2, cy - a + u / 2), (cx + a - u / 2, cy + a - u / 2), u * 3 / 4);
            p.end(Mode::Union);
            p.begin();
            p.segment((cx + a - u / 2, cy - a + u / 2), (cx - a + u / 2, cy + a - u / 2), u * 3 / 4);
        }
        Light::Minimize => p.segment((cx - a, cy), (cx + a, cy), u * 3 / 4),
        Light::Zoom => {
            let t = u * 3;
            p.polygon(&[(cx - t, cy - t), (cx + t / 3, cy - t), (cx - t, cy + t / 3)]);
            p.end(Mode::Union);
            p.begin();
            p.polygon(&[(cx + t, cy + t), (cx - t / 3, cy + t), (cx + t, cy - t / 3)]);
        }
    }
    p.end(Mode::Union);
}

/// Paints the three lights. `hover` reveals glyphs, `pressed` darkens one.
pub fn paint_lights(pixels: &mut dyn Pixels, look: &Look, window: Rect, active: bool, hover: bool, pressed: Option<Light>) {
    let first = light_rect(window, 0);
    let width = LIGHT_STEP * 2 + LIGHT + 4;
    let _ = icon_raster::render(pixels, first.x as i32 - 2, first.y as i32 - 2, width, LIGHT + 4, look.title, |p| {
        let u = icon_raster::px(1);
        for (i, light) in LIGHTS.iter().enumerate() {
            let cx = (2 * u) + (i * LIGHT_STEP) as i32 * u + LIGHT as i32 * u / 2;
            let cy = 2 * u + LIGHT as i32 * u / 2;
            let r = LIGHT as i32 * u / 2;
            let (fill, rim, ink) = if active || hover {
                COLOURS[i]
            } else {
                (INACTIVE.0, INACTIVE.1, 0)
            };
            let fill = if pressed == Some(*light) { canvas::blend(0, fill, 50) } else { fill };
            p.begin();
            p.circle((cx, cy), r);
            p.end(Mode::Union);
            p.paint(Ink::Solid(rim), 255);
            p.begin();
            p.circle((cx, cy), r - u * 3 / 4);
            p.end(Mode::Union);
            p.paint(Ink::Vertical(canvas::blend(0xffffff, fill, 40), fill, 2, LIGHT as i32), 255);
            if hover {
                glyph(p, *light, cx, cy);
                p.paint(Ink::Solid(ink), 220);
            }
        }
    });
}

/// Repaints the title text strip and the lights.
pub fn paint(pixels: &mut dyn Pixels, look: &Look, window: Rect, title_height: usize, title: &[u8], active: bool, hover: bool, pressed: Option<Light>) {
    let strip = Rect::new(window.x + 76, window.y + 8, window.width.saturating_sub(152), title_height.saturating_sub(14));
    canvas::rect(pixels, strip.x, strip.y, strip.width, strip.height, look.title);
    let y = window.y + (title_height - text::line_height(EMPHASIS)) / 2;
    text::draw_in(pixels, strip.x, y, strip.width, title, EMPHASIS, Align::Center, if active { look.ink } else { look.inactive_ink }, look.title);
    paint_lights(pixels, look, window, active, hover, pressed);
}

/// Accent outline of a pending resize.
pub fn paint_outline(pixels: &mut dyn Pixels, r: Rect, colour: u32) {
    for (x, y, w, h) in [
        (r.x, r.y, r.width, 2),
        (r.x, (r.y + r.height).saturating_sub(2), r.width, 2),
        (r.x, r.y, 2, r.height),
        ((r.x + r.width).saturating_sub(2), r.y, 2, r.height),
    ] {
        canvas::rect(pixels, x, y, w, h.min(HEIGHT), Paint::Solid(colour));
    }
}
