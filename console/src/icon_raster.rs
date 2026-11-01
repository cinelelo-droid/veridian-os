//! AQ06: minimal anti-aliased vector filler for icons and cursors.
//!
//! Shapes are flattened into the shared AQ05 coverage rasterizer
//! (`text_raster::Raster`, lent by `text::with_raster`) and composited on a
//! small off-screen surface initialised from the known background paint, so
//! layered icons (shadow, gradient squircle, glyph) blend correctly without
//! reading the framebuffer back. Only pixels some layer touched are written
//! out. Integer only, no allocation; lane A's general rasterizer can replace
//! this module once merged.
//!
//! Coordinates are in 1/256 px relative to the surface origin, y down.
//! Every stroke piece (segment rectangles and round joins) is emitted with
//! the same orientation, so overlapping pieces saturate instead of cancelling
//! inside one coverage pass.

use crate::canvas::{Paint, Pixels, blend};
use crate::layout::{HEIGHT, WIDTH};
use crate::text_raster::{Raster, UNIT};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

/// Largest surface edge in pixels.
/// (AQ08: 64 so magnified Dock icons up to 60 px fit; `touched` is a u64 row mask.)
pub const EDGE: usize = 64;
const AREA: usize = EDGE * EDGE;
/// Static fallback surface edge for no-arena mode: host builds keep the full
/// edge (AQ06/AQ08 gates); the console binary keeps 24 px (cursor sprites
/// still render) so the ELF fits its 200-page staging band.
pub const FALLBACK_EDGE: usize = if cfg!(test) { EDGE } else { 24 };
const FALLBACK_AREA: usize = FALLBACK_EDGE * FALLBACK_EDGE;
/// u32 words `adopt_store` needs: colour plane, then layer + prim bytes.
pub const STORE_WORDS: usize = AREA + AREA / 2;

/// sin(k * 11.25 deg) * 4096 for k in 0..=8.
const SIN: [i32; 9] = [0, 799, 1567, 2276, 2896, 3406, 3784, 4017, 4096];

/// (cos, sin) * 4096 of direction `index` (32 directions, 11.25 deg each;
/// y down, so increasing directions turn clockwise on screen).
pub fn direction(index: i32) -> (i32, i32) {
    let k = index.rem_euclid(32);
    let sin = match k {
        0..=8 => SIN[k as usize],
        9..=16 => SIN[(16 - k) as usize],
        17..=24 => -SIN[(k - 16) as usize],
        _ => -SIN[(32 - k) as usize],
    };
    let c = (k + 8).rem_euclid(32);
    let cos = match c {
        0..=8 => SIN[c as usize],
        9..=16 => SIN[(16 - c) as usize],
        17..=24 => -SIN[(c - 16) as usize],
        _ => -SIN[(32 - c) as usize],
    };
    (cos, sin)
}

fn isqrt(value: u64) -> u64 {
    if value < 2 {
        return value;
    }
    let mut x = value;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

/// Colour source for a layer.
#[derive(Clone, Copy, Debug)]
pub enum Ink {
    Solid(u32),
    /// Vertical gradient from `top` at surface row `y0` to `bottom` at `y1`.
    Vertical(u32, u32, i32, i32),
}

impl Ink {
    fn at(self, y: i32) -> u32 {
        match self {
            Ink::Solid(colour) => colour,
            Ink::Vertical(top, bottom, y0, y1) => {
                let span = (y1 - y0).max(1);
                let t = ((y - y0).clamp(0, span) * 255 / span) as u8;
                blend(bottom, top, t)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Union,
    Cut,
}

pub struct Surface {
    width: usize,
    height: usize,
    /// Arena-backed planes (`STORE_WORDS` words) or null for the fallback.
    store: *mut u32,
    fallback_px: [u32; FALLBACK_AREA],
    fallback_layer: [u8; FALLBACK_AREA],
    fallback_prim: [u8; FALLBACK_AREA],
    touched: [u64; EDGE],
}

impl Surface {
    fn edge(&self) -> usize {
        if self.store.is_null() { FALLBACK_EDGE } else { EDGE }
    }

    /// (colour, layer, primitive, touched rows), borrowed together.
    fn parts(&mut self) -> (&mut [u32], &mut [u8], &mut [u8], &mut [u64; EDGE]) {
        if self.store.is_null() {
            (&mut self.fallback_px, &mut self.fallback_layer, &mut self.fallback_prim, &mut self.touched)
        } else {
            // SAFETY: `adopt_store` contract: STORE_WORDS words, disjoint planes.
            unsafe {
                let px = core::slice::from_raw_parts_mut(self.store, AREA);
                let bytes = self.store.add(AREA) as *mut u8;
                let layer = core::slice::from_raw_parts_mut(bytes, AREA);
                let prim = core::slice::from_raw_parts_mut(bytes.add(AREA), AREA);
                (px, layer, prim, &mut self.touched)
            }
        }
    }

    fn px(&self) -> &[u32] {
        if self.store.is_null() {
            &self.fallback_px
        } else {
            // SAFETY: as `parts`.
            unsafe { core::slice::from_raw_parts(self.store, AREA) }
        }
    }

    fn layer(&self) -> &[u8] {
        if self.store.is_null() {
            &self.fallback_layer
        } else {
            // SAFETY: as `parts`.
            unsafe { core::slice::from_raw_parts(self.store.add(AREA) as *const u8, AREA) }
        }
    }
}

struct Shared {
    busy: AtomicBool,
    surface: UnsafeCell<Surface>,
}

// SAFETY: `busy` serialises every access to `surface` (including `store`).
unsafe impl Sync for Shared {}

static SHARED: Shared = Shared {
    busy: AtomicBool::new(false),
    surface: UnsafeCell::new(Surface {
        width: 0,
        height: 0,
        store: core::ptr::null_mut(),
        fallback_px: [0; FALLBACK_AREA],
        fallback_layer: [0; FALLBACK_AREA],
        fallback_prim: [0; FALLBACK_AREA],
        touched: [0; EDGE],
    }),
};

/// Moves the surface planes to `store` (`STORE_WORDS` u32 words) so icons up
/// to `EDGE` px render. False (nothing changed) when busy.
///
/// # Safety
/// `store` must stay mapped, writable and unaliased forever.
pub unsafe fn adopt_store(store: *mut u32) -> bool {
    if store.is_null()
        || SHARED
            .busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
    {
        return false;
    }
    // SAFETY: exclusive while `busy` is held.
    unsafe { (*SHARED.surface.get()).store = store };
    SHARED.busy.store(false, Ordering::Release);
    true
}

/// Largest surface edge available now.
pub fn edge() -> usize {
    if SHARED.busy.load(Ordering::Acquire) {
        return 0;
    }
    // SAFETY: a racy read of a pointer only ever set once from null.
    unsafe { (*SHARED.surface.get()).edge() }
}

/// Draw context handed to a scene.
pub struct Painter<'a> {
    surface: &'a mut Surface,
    raster: &'a mut Raster,
}

impl Painter<'_> {
    pub fn width(&self) -> usize {
        self.surface.width
    }

    pub fn height(&self) -> usize {
        self.surface.height
    }

    /// Starts a primitive (one coverage pass).
    pub fn begin(&mut self) {
        self.raster.flat.begin_pixels();
    }

    pub fn move_to(&mut self, p: (i32, i32)) {
        self.raster.flat.px_move(p.0, p.1);
    }

    pub fn line_to(&mut self, p: (i32, i32)) {
        self.raster.flat.px_line(p.0, p.1);
    }

    pub fn quad_to(&mut self, c: (i32, i32), p: (i32, i32)) {
        self.raster.flat.px_quad(c.0, c.1, p.0, p.1);
    }

    pub fn close(&mut self) {
        self.raster.flat.px_close();
    }

    pub fn polygon(&mut self, points: &[(i32, i32)]) {
        let Some(&first) = points.first() else {
            return;
        };
        self.move_to(first);
        for &p in &points[1..] {
            self.line_to(p);
        }
        self.close();
    }

    /// Circle as eight quadratic arcs, positive orientation.
    pub fn circle(&mut self, c: (i32, i32), r: i32) {
        self.circle_dir(c, r, false);
    }

    /// Circle; `reverse` winds it negatively so, inside one primitive, it
    /// punches a hole in a positive shape around it.
    pub fn circle_dir(&mut self, c: (i32, i32), r: i32, reverse: bool) {
        if r <= 0 {
            return;
        }
        let at = |k: i32, scale: i32| {
            let (cos, sin) = direction(k);
            (c.0 + (i64::from(r) * i64::from(cos) * i64::from(scale) / (4096 * 4096)) as i32,
             c.1 + (i64::from(r) * i64::from(sin) * i64::from(scale) / (4096 * 4096)) as i32)
        };
        // Control points sit at 22.5 deg past each anchor, at r / cos(22.5).
        const CONTROL: i32 = 4433;
        let sign = if reverse { -1 } else { 1 };
        self.move_to(at(0, 4096));
        for step in 0..8 {
            self.quad_to(at(sign * (step * 4 + 2), CONTROL), at(sign * (step * 4 + 4), 4096));
        }
        self.close();
    }

    /// Thick segment as a rectangle (no caps), positive orientation.
    pub fn segment(&mut self, a: (i32, i32), b: (i32, i32), half: i32) {
        let dx = i64::from(b.0 - a.0);
        let dy = i64::from(b.1 - a.1);
        let length = isqrt((dx * dx + dy * dy) as u64) as i64;
        if length == 0 {
            return;
        }
        let nx = (dy * i64::from(half) / length) as i32;
        let ny = (-dx * i64::from(half) / length) as i32;
        self.polygon(&[
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ]);
    }

    /// Round-capped, round-joined polyline of width `width`.
    pub fn stroke(&mut self, points: &[(i32, i32)], width: i32, closed: bool) {
        let half = width / 2;
        for pair in points.windows(2) {
            self.segment(pair[0], pair[1], half);
        }
        if closed && points.len() > 2 {
            self.segment(points[points.len() - 1], points[0], half);
        }
        for &p in points {
            self.circle(p, half);
        }
    }

    /// Stroked circular arc from direction `from` to `to` (inclusive,
    /// increasing = clockwise on screen) in 11.25 deg steps.
    pub fn arc(&mut self, c: (i32, i32), r: i32, from: i32, to: i32, width: i32) {
        let half = width / 2;
        let point = |k: i32| {
            let (cos, sin) = direction(k);
            (c.0 + (i64::from(r) * i64::from(cos) / 4096) as i32, c.1 + (i64::from(r) * i64::from(sin) / 4096) as i32)
        };
        let mut previous = point(from);
        self.circle(previous, half);
        for k in from + 1..=to {
            let next = point(k);
            self.segment(previous, next, half);
            previous = next;
        }
        self.circle(previous, half);
    }

    /// Rounded rectangle. `smooth` (256 = corner length `r`) stretches the
    /// corner curve along the edges; ~360 gives the continuous-curvature
    /// "squircle" look of macOS app icons.
    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, smooth: i32) {
        // Each corner is one quadratic with its control on the corner.
        let k = (r * smooth / 256).min(w / 2).min(h / 2);
        let (x1, y1) = (x + w, y + h);
        if w <= 0 || h <= 0 {
            return;
        }
        self.move_to((x + k, y));
        self.line_to((x1 - k, y));
        self.quad_to((x1, y), (x1, y + k));
        self.line_to((x1, y1 - k));
        self.quad_to((x1, y1), (x1 - k, y1));
        self.line_to((x + k, y1));
        self.quad_to((x, y1), (x, y1 - k));
        self.line_to((x, y + k));
        self.quad_to((x, y), (x + k, y));
        self.close();
    }

    /// Negatively wound rounded rectangle (a hole inside one primitive).
    pub fn round_rect_hole(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32) {
        let k = r.min(w / 2).min(h / 2);
        let (x1, y1) = (x + w, y + h);
        if w <= 0 || h <= 0 {
            return;
        }
        self.move_to((x + k, y));
        self.quad_to((x, y), (x, y + k));
        self.line_to((x, y1 - k));
        self.quad_to((x, y1), (x + k, y1));
        self.line_to((x1 - k, y1));
        self.quad_to((x1, y1), (x1, y1 - k));
        self.line_to((x1, y + k));
        self.quad_to((x1, y), (x1 - k, y));
        self.close();
    }

    /// Rounded-rectangle outline of stroke `width` (outer box given), as
    /// one primitive.
    pub fn round_rect_outline(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, width: i32) {
        self.round_rect(x, y, w, h, r, 256);
        self.round_rect_hole(x + width, y + width, w - 2 * width, h - 2 * width, (r - width).max(0));
    }

    /// Rasterizes the primitive and merges it into the current layer.
    pub fn end(&mut self, mode: Mode) {
        let (w, h) = (self.surface.width, self.surface.height);
        let (_, layer, prim, _) = self.surface.parts();
        let prim = &mut prim[..w * h];
        self.raster.fill(w, h, prim);
        for (cell, &p) in layer[..w * h].iter_mut().zip(prim.iter()) {
            let a = u32::from(*cell);
            let p = u32::from(p);
            *cell = match mode {
                Mode::Union => (a + p - (a * p + 127) / 255) as u8,
                Mode::Cut => ((a * (255 - p) + 127) / 255) as u8,
            };
        }
    }

    /// Composites the current layer with `ink` at `alpha` and clears it.
    pub fn paint(&mut self, ink: Ink, alpha: u8) {
        let (w, h) = (self.surface.width, self.surface.height);
        let (px, layer, _, touched) = self.surface.parts();
        for y in 0..h {
            let colour = ink.at(y as i32);
            for x in 0..w {
                let index = y * w + x;
                let coverage = layer[index];
                if coverage == 0 {
                    continue;
                }
                let a = (u32::from(coverage) * u32::from(alpha) + 127) / 255;
                px[index] = blend(colour, px[index], a as u8);
                touched[y] |= 1 << x;
                layer[index] = 0;
            }
        }
    }

    /// Layer coverage at a pixel (for tests).
    pub fn coverage(&self, x: usize, y: usize) -> u8 {
        self.surface.layer()[y * self.surface.width + x]
    }

    /// Composited colour at a pixel (for tests).
    pub fn colour(&self, x: usize, y: usize) -> u32 {
        self.surface.px()[y * self.surface.width + x]
    }
}

/// Renders `scene` on a `w` x `h` surface placed at (`x`, `y`) over
/// `behind`, then writes every touched pixel. Returns false (drawing
/// nothing) when the surface is too large or the shared memory is busy.
pub fn render(
    pixels: &mut dyn Pixels,
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    behind: Paint,
    scene: impl FnOnce(&mut Painter),
) -> bool {
    if w == 0 || h == 0 || w > EDGE || h > EDGE {
        return false;
    }
    if SHARED
        .busy
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return false;
    }
    // SAFETY: the flag above grants exclusive access until it is released.
    let surface = unsafe { &mut *SHARED.surface.get() };
    if w > surface.edge() || h > surface.edge() {
        SHARED.busy.store(false, Ordering::Release);
        return false;
    }
    surface.width = w;
    surface.height = h;
    surface.touched = [0; EDGE];
    {
        let (px, layer, _, _) = surface.parts();
        for row in 0..h {
            for col in 0..w {
                let sx = (x + col as i32).clamp(0, WIDTH as i32 - 1) as usize;
                let sy = (y + row as i32).clamp(0, HEIGHT as i32 - 1) as usize;
                px[row * w + col] = behind.at(sx, sy);
                layer[row * w + col] = 0;
            }
        }
    }
    let drawn = crate::text::with_raster(|raster| {
        let mut painter = Painter { surface: &mut *surface, raster };
        scene(&mut painter);
    })
    .is_some();
    if drawn {
        let (left, top, right, bottom) = pixels.bounds();
        let (right, bottom) = (right.min(WIDTH) as i32, bottom.min(HEIGHT) as i32);
        for row in 0..h {
            let py = y + row as i32;
            if py < top as i32 || py >= bottom || surface.touched[row] == 0 {
                continue;
            }
            for col in 0..w {
                let px = x + col as i32;
                if px < left as i32 || px >= right || surface.touched[row] & (1 << col) == 0 {
                    continue;
                }
                pixels.pixel(px as usize, py as usize, surface.px()[row * w + col]);
            }
        }
    }
    SHARED.busy.store(false, Ordering::Release);
    drawn
}

/// Converts whole pixels to the filler's 1/256 px unit.
pub const fn px(v: i32) -> i32 {
    v * UNIT
}
