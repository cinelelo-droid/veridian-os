//! AQ23: anti-aliased pointer shapes (arrow, resize variants, I-beam, wait
//! spinner). Each shape is drawn with the AQ06 vector filler twice, over
//! black and over white, which recovers exact per-pixel alpha and colour
//! (a = 255 - (W - B), c = B / a) without a second rasterizer. The sprite is
//! cached until the shape (or the spinner phase) changes; `pointer` blends
//! it over the saved framebuffer pixels.
use crate::canvas::{Paint, Pixels};
use crate::icon_raster::{self, Ink, Mode, Painter};
use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub const EDGE: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Shape {
    Arrow = 0,
    ResizeH = 1,
    ResizeV = 2,
    ResizeNwse = 3,
    ResizeNesw = 4,
    IBeam = 5,
    Wait = 6,
}

pub const ALL: [Shape; 7] = [Shape::Arrow, Shape::ResizeH, Shape::ResizeV, Shape::ResizeNwse, Shape::ResizeNesw, Shape::IBeam, Shape::Wait];

impl Shape {
    pub fn from(v: u8) -> Shape {
        ALL.get(v as usize).copied().unwrap_or(Shape::Arrow)
    }
    pub fn hotspot(self) -> (usize, usize) {
        match self {
            Shape::Arrow => (2, 2),
            _ => (12, 12),
        }
    }
}

static ENABLED: AtomicBool = AtomicBool::new(!cfg!(test));
static CURRENT: AtomicU8 = AtomicU8::new(0);
static PHASE: AtomicU8 = AtomicU8::new(0);

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}
pub fn current() -> (Shape, u8) {
    (Shape::from(CURRENT.load(Ordering::Relaxed)), PHASE.load(Ordering::Relaxed))
}
/// Returns true when the visible pointer must be redrawn.
pub fn set(shape: Shape, phase: u8) -> bool {
    let a = CURRENT.swap(shape as u8, Ordering::Relaxed) != shape as u8;
    let b = shape == Shape::Wait && PHASE.swap(phase % 8, Ordering::Relaxed) != phase % 8;
    a || b
}

/// Premultiplied-free ARGB sprite (alpha in bits 24..32).
#[derive(Clone, Copy)]
pub struct Sprite {
    pub px: [u32; EDGE * EDGE],
}

struct Capture<'a> {
    out: &'a mut [u32; EDGE * EDGE],
}
impl Pixels for Capture<'_> {
    fn pixel(&mut self, x: usize, y: usize, colour: u32) {
        if x < EDGE && y < EDGE {
            self.out[y * EDGE + x] = colour;
        }
    }
    fn bounds(&self) -> (usize, usize, usize, usize) {
        (0, 0, EDGE, EDGE)
    }
}

fn p(x: i32, y: i32) -> (i32, i32) {
    // Shape coordinates are in 1/16 px.
    (x * icon_raster::px(1) / 16, y * icon_raster::px(1) / 16)
}

/// Outline (white) then body (black) of a polygon.
fn outlined(painter: &mut Painter, points: &[(i32, i32)], body: u32, rim: u32) {
    painter.begin();
    painter.stroke(points, icon_raster::px(3), true);
    painter.polygon(points);
    painter.end(Mode::Union);
    painter.paint(Ink::Solid(rim), 255);
    painter.begin();
    painter.polygon(points);
    painter.end(Mode::Union);
    painter.paint(Ink::Solid(body), 255);
}

/// Double-headed arrow along (dx, dy) (unit vector * 16) through the centre.
fn double_arrow(painter: &mut Painter, dx: i32, dy: i32) {
    let c = 12 * 16;
    // Perpendicular.
    let (nx, ny) = (-dy, dx);
    let at = |along: i32, across: i32| p(c + dx * along / 16 + nx * across / 16, c + dy * along / 16 + ny * across / 16);
    let pts = [
        at(-150, 0),
        at(-80, -70),
        at(-80, -24),
        at(80, -24),
        at(80, -70),
        at(150, 0),
        at(80, 70),
        at(80, 24),
        at(-80, 24),
        at(-80, 70),
    ];
    outlined(painter, &pts, 0x000000, 0xffffff);
}

fn scene(painter: &mut Painter, shape: Shape, phase: u8) {
    match shape {
        Shape::Arrow => {
            let pts = [p(32, 32), p(32, 300), p(96, 238), p(142, 336), p(184, 318), p(140, 222), p(226, 222)];
            outlined(painter, &pts, 0x000000, 0xffffff);
        }
        Shape::ResizeH => double_arrow(painter, 16, 0),
        Shape::ResizeV => double_arrow(painter, 0, 16),
        Shape::ResizeNwse => double_arrow(painter, 11, 11),
        Shape::ResizeNesw => double_arrow(painter, 11, -11),
        Shape::IBeam => {
            let w = icon_raster::px(2);
            let beam = [p(192, 48), p(192, 336)];
            let top = [p(144, 40), p(176, 48), p(208, 48), p(240, 40)];
            let bottom = [p(144, 344), p(176, 336), p(208, 336), p(240, 344)];
            painter.begin();
            painter.stroke(&beam, w + icon_raster::px(2), false);
            painter.stroke(&top, w + icon_raster::px(2), false);
            painter.stroke(&bottom, w + icon_raster::px(2), false);
            painter.end(Mode::Union);
            painter.paint(Ink::Solid(0xffffff), 255);
            painter.begin();
            painter.stroke(&beam, w * 3 / 4, false);
            painter.stroke(&top, w * 3 / 4, false);
            painter.stroke(&bottom, w * 3 / 4, false);
            painter.end(Mode::Union);
            painter.paint(Ink::Solid(0x000000), 255);
        }
        Shape::Wait => {
            // Spinning colour wheel: 8 wedges, rotated by `phase` steps.
            const WEDGES: [u32; 8] = [0xff3b30, 0xff9500, 0xffcc00, 0x34c759, 0x00c7be, 0x007aff, 0x5856d6, 0xaf52de];
            let c = icon_raster::px(12);
            let r = icon_raster::px(10);
            painter.begin();
            painter.circle((c, c), r + icon_raster::px(1));
            painter.end(Mode::Union);
            painter.paint(Ink::Solid(0x202020), 200);
            for k in 0..8i32 {
                let from = k * 4 + phase as i32 * 4;
                let mut pts = [(0, 0); 6];
                pts[0] = (c, c);
                for j in 0..5 {
                    let (cos, sin) = icon_raster::direction(from + j);
                    pts[j as usize + 1] = (c + (i64::from(r) * i64::from(cos) / 4096) as i32, c + (i64::from(r) * i64::from(sin) / 4096) as i32);
                }
                painter.begin();
                painter.polygon(&pts);
                painter.end(Mode::Union);
                painter.paint(Ink::Solid(WEDGES[k as usize]), 255);
            }
            // Glossy highlight.
            painter.begin();
            painter.circle((c - icon_raster::px(3), c - icon_raster::px(4)), icon_raster::px(4));
            painter.end(Mode::Union);
            painter.paint(Ink::Solid(0xffffff), 70);
        }
    }
}

struct Scratch {
    busy: AtomicBool,
    white: core::cell::UnsafeCell<[u32; EDGE * EDGE]>,
}
// SAFETY: `busy` serialises every access to `white`.
unsafe impl Sync for Scratch {}
static SCRATCH: Scratch = Scratch { busy: AtomicBool::new(false), white: core::cell::UnsafeCell::new([0; EDGE * EDGE]) };

/// Renders `shape` into `sprite` (ARGB). False when the shared filler is
/// busy. Large buffers are static: provider stacks are one page.
pub fn render_into(shape: Shape, phase: u8, sprite: &mut Sprite) -> bool {
    if SCRATCH.busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        return false;
    }
    // SAFETY: exclusive while `busy` is held.
    let white = unsafe { &mut *SCRATCH.white.get() };
    let ok = render_pair(shape, phase, &mut sprite.px, white);
    SCRATCH.busy.store(false, Ordering::Release);
    ok
}

#[inline(never)]
fn render_pair(shape: Shape, phase: u8, black: &mut [u32; EDGE * EDGE], white: &mut [u32; EDGE * EDGE]) -> bool {
    black.fill(0);
    white.fill(0x00ff_ffff);
    if !icon_raster::render(&mut Capture { out: black }, 0, 0, EDGE, EDGE, Paint::Solid(0), |pt| scene(pt, shape, phase)) {
        return false;
    }
    if !icon_raster::render(&mut Capture { out: white }, 0, 0, EDGE, EDGE, Paint::Solid(0xffffff), |pt| scene(pt, shape, phase)) {
        return false;
    }
    for i in 0..EDGE * EDGE {
        let mut colour = 0u32;
        let mut alpha_sum = 0u32;
        for shift in [0, 8, 16] {
            let b = (black[i] >> shift) & 255;
            let w = (white[i] >> shift) & 255;
            alpha_sum += 255 - w.saturating_sub(b).min(255);
        }
        let a = (alpha_sum + 1) / 3;
        if a != 0 {
            for shift in [0, 8, 16] {
                let b = (black[i] >> shift) & 255;
                colour |= ((b * 255 + a / 2) / a).min(255) << shift;
            }
        }
        black[i] = (a << 24) | colour;
    }
    true
}

/// Blend one sprite pixel over `under`.
pub fn over(sprite: u32, under: u32) -> u32 {
    let a = (sprite >> 24) as u8;
    crate::canvas::blend(sprite & 0x00ff_ffff, under, a)
}
