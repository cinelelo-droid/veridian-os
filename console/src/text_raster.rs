//! AQ05: integer coverage rasterizer for quadratic glyph outlines.
//!
//! Outlines are flattened into line segments in 1/256 px and accumulated as
//! exact signed trapezoid areas per pixel (the accumulation scheme of
//! font-rs/ab_glyph_rasterizer, Apache-2.0/MIT, ported to fixed point; see
//! docs/aqua/THIRD_PARTY.md). Rows are processed in bands of `BAND` lines so
//! the accumulation buffer stays small; flattened lines live in a bounded
//! array. No allocation, no floating point. Overlapping contours with the
//! same winding saturate to full coverage (non-zero for the embedded font).

use crate::ttf::{Face, OutlineSink};

/// Subpixel unit: coordinates are in 1/256 px.
pub const UNIT: i32 = 256;
/// Largest glyph bitmap edge the rasterizer accepts.
pub const MAX_EDGE: usize = 96;
pub const MAX_LINES: usize = 640;
const BAND: usize = 16;
/// Full coverage in the accumulation buffer.
const ONE: i32 = 1 << 16;

#[derive(Clone, Copy, Default)]
struct Line {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

/// Mapping from font units to bitmap space (1/256 px, y down).
#[derive(Clone, Copy)]
pub struct Scale {
    /// Pixels per em in 1/64 px (26.6), so sizes such as 12.5 px work.
    pub ppem64: i32,
    pub units_per_em: i32,
    /// Bitmap-space offset added after scaling, in 1/256 px.
    pub dx: i32,
    pub dy: i32,
    /// Synthetic emboldening in 1/256 px (0 = off), applied as a horizontal
    /// coverage smear by `rasterize`.
    pub embolden: i32,
}

impl Scale {
    #[inline]
    pub fn x(&self, units: i32) -> i32 {
        div_round(i64::from(units) * i64::from(self.ppem64) * 4, i64::from(self.units_per_em)) + self.dx
    }

    #[inline]
    pub fn y(&self, units: i32) -> i32 {
        -div_round(i64::from(units) * i64::from(self.ppem64) * 4, i64::from(self.units_per_em)) + self.dy
    }
}

fn div_round(value: i64, by: i64) -> i32 {
    let half = by / 2;
    (if value >= 0 { (value + half) / by } else { (value - half) / by }) as i32
}

fn floor_div(value: i32, by: i32) -> i32 {
    value.div_euclid(by)
}

fn isqrt(value: u32) -> u32 {
    if value < 2 {
        return value;
    }
    let mut x = value;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

/// Flattened outline, bounded.
pub struct Flattener {
    lines: [Line; MAX_LINES],
    count: usize,
    overflow: bool,
    scale: Scale,
    start: (i32, i32),
    pen: (i32, i32),
}

impl Flattener {
    pub const fn new() -> Self {
        Self {
            lines: [Line {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            }; MAX_LINES],
            count: 0,
            overflow: false,
            scale: Scale {
                ppem64: 0,
                units_per_em: 1,
                dx: 0,
                dy: 0,
                embolden: 0,
            },
            start: (0, 0),
            pen: (0, 0),
        }
    }

    pub fn reset(&mut self, scale: Scale) {
        self.count = 0;
        self.overflow = false;
        self.scale = scale;
    }

    pub fn line_count(&self) -> usize {
        self.count
    }

    pub fn overflowed(&self) -> bool {
        self.overflow
    }

    fn push(&mut self, from: (i32, i32), to: (i32, i32)) {
        if from.1 == to.1 {
            return;
        }
        if self.count == MAX_LINES {
            self.overflow = true;
            return;
        }
        self.lines[self.count] = Line {
            x0: from.0,
            y0: from.1,
            x1: to.0,
            y1: to.1,
        };
        self.count += 1;
    }

    fn map(&self, x: i32, y: i32) -> (i32, i32) {
        (self.scale.x(x), self.scale.y(y))
    }

    /// Starts a path given directly in bitmap space (1/256 px, y down).
    pub fn begin_pixels(&mut self) {
        self.reset(Scale {
            ppem64: 64,
            units_per_em: 256,
            dx: 0,
            dy: 0,
            embolden: 0,
        });
    }

    pub fn px_move(&mut self, x: i32, y: i32) {
        self.move_to(x, -y);
    }

    pub fn px_line(&mut self, x: i32, y: i32) {
        self.line_to(x, -y);
    }

    pub fn px_quad(&mut self, cx: i32, cy: i32, x: i32, y: i32) {
        self.quad_to(cx, -cy, x, -y);
    }

    pub fn px_close(&mut self) {
        self.close();
    }
}

impl Default for Flattener {
    fn default() -> Self {
        Self::new()
    }
}

impl OutlineSink for Flattener {
    fn move_to(&mut self, x: i32, y: i32) {
        let p = self.map(x, y);
        self.start = p;
        self.pen = p;
    }

    fn line_to(&mut self, x: i32, y: i32) {
        let p = self.map(x, y);
        self.push(self.pen, p);
        self.pen = p;
    }

    fn quad_to(&mut self, cx: i32, cy: i32, x: i32, y: i32) {
        let p0 = self.pen;
        let c = self.map(cx, cy);
        let p2 = self.map(x, y);
        // Deviation of the control polygon from the chord, in 1/256 px.
        let ddx = (p0.0 - 2 * c.0 + p2.0).unsigned_abs();
        let ddy = (p0.1 - 2 * c.1 + p2.1).unsigned_abs();
        let deviation = ddx.max(ddy);
        // About 1/16 px of flattening error.
        let segments = (1 + isqrt(deviation / 8)).min(24) as i64;
        let mut previous = p0;
        for step in 1..=segments {
            let mt = segments - step;
            let point = if step == segments {
                p2
            } else {
                let n2 = segments * segments;
                let x = (i64::from(p0.0) * mt * mt
                    + 2 * i64::from(c.0) * mt * step
                    + i64::from(p2.0) * step * step)
                    / n2;
                let y = (i64::from(p0.1) * mt * mt
                    + 2 * i64::from(c.1) * mt * step
                    + i64::from(p2.1) * step * step)
                    / n2;
                (x as i32, y as i32)
            };
            self.push(previous, point);
            previous = point;
        }
        self.pen = p2;
    }

    fn close(&mut self) {
        if self.pen != self.start {
            self.push(self.pen, self.start);
        }
        self.pen = self.start;
    }
}

/// Glyph bitmap placement relative to the pen at the baseline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placement {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
}

/// Pixel box covering a glyph at `ppem64` with subpixel x offset `phase`
/// (1/256 px). `None` for empty glyphs.
pub fn placement(face: &Face, glyph: u16, ppem64: i32, phase: i32, embolden: i32) -> Option<Placement> {
    let bounds = face.bounds(glyph)?;
    let scale = Scale {
        ppem64,
        units_per_em: i32::from(face.units_per_em),
        dx: phase,
        dy: 0,
        embolden,
    };
    let left = floor_div(scale.x(i32::from(bounds.x_min)), UNIT);
    let right = floor_div(scale.x(i32::from(bounds.x_max)) + embolden + UNIT - 1, UNIT);
    let top = floor_div(scale.y(i32::from(bounds.y_max)), UNIT);
    let bottom = floor_div(scale.y(i32::from(bounds.y_min)) + UNIT - 1, UNIT);
    let width = (right - left).max(0) as usize + 1;
    let height = (bottom - top).max(0) as usize + 1;
    if width > MAX_EDGE || height > MAX_EDGE {
        return None;
    }
    Some(Placement {
        left,
        top,
        width,
        height,
    })
}

/// Rasterizer working memory: flattened lines plus one band of accumulators.
pub struct Raster {
    pub flat: Flattener,
    acc: [i32; (MAX_EDGE + 2) * BAND],
}

impl Raster {
    pub const fn new() -> Self {
        Self {
            flat: Flattener::new(),
            acc: [0; (MAX_EDGE + 2) * BAND],
        }
    }

    /// Rasterizes `glyph` into `out` (row-major, `placement.width` stride).
    /// Returns the placement, or `None` if the glyph is empty, too large,
    /// too complex or `out` is too small.
    pub fn rasterize(
        &mut self,
        face: &Face,
        glyph: u16,
        ppem64: i32,
        phase: i32,
        embolden: i32,
        out: &mut [u8],
    ) -> Option<Placement> {
        let place = placement(face, glyph, ppem64, phase, embolden)?;
        let pixels = place.width.checked_mul(place.height)?;
        if out.len() < pixels {
            return None;
        }
        self.flat.reset(Scale {
            ppem64,
            units_per_em: i32::from(face.units_per_em),
            dx: phase - place.left * UNIT,
            dy: -place.top * UNIT,
            embolden,
        });
        if !face.outline(glyph, &mut self.flat) || self.flat.overflowed() {
            return None;
        }
        self.fill(place.width, place.height, out);
        if embolden > 0 {
            smear(out, place.width, place.height, embolden);
        }
        Some(place)
    }

    /// Accumulates the current flattened lines into an 8-bit coverage
    /// bitmap of `width` x `height` (row-major); shared by glyphs and the
    /// AQ06 icon filler. Coverage is |winding area| saturated to 255.
    pub fn fill(&mut self, width: usize, height: usize, out: &mut [u8]) {
        let width = width.min(MAX_EDGE);
        let height = height.min(MAX_EDGE);
        if out.len() < width * height {
            return;
        }
        let stride = width + 2;
        let mut band_top = 0usize;
        while band_top < height {
            let rows = BAND.min(height - band_top);
            for cell in self.acc[..stride * rows].iter_mut() {
                *cell = 0;
            }
            for index in 0..self.flat.count {
                let line = self.flat.lines[index];
                accumulate(&mut self.acc, stride, width, band_top, rows, line);
            }
            for row in 0..rows {
                let mut sum = 0i32;
                let base = row * stride;
                let target = (band_top + row) * width;
                for x in 0..width {
                    sum += self.acc[base + x];
                    let value = sum.unsigned_abs().min(ONE as u32);
                    out[target + x] = ((value * 255 + (ONE as u32) / 2) >> 16) as u8;
                }
            }
            band_top += rows;
        }
    }
}

impl Default for Raster {
    fn default() -> Self {
        Self::new()
    }
}

/// Horizontal dilation by `amount` (1/256 px, at most one pixel): each pixel
/// takes the max of itself and a weighted left neighbour.
fn smear(out: &mut [u8], width: usize, height: usize, amount: i32) {
    let weight = amount.clamp(0, UNIT) as u32;
    for row in 0..height {
        let line = &mut out[row * width..row * width + width];
        let mut previous = 0u32;
        for value in line.iter_mut() {
            let current = u32::from(*value);
            let spread = previous * weight / UNIT as u32;
            *value = current.max(spread).min(255) as u8;
            previous = current;
        }
    }
}

/// Adds the signed area of one line clipped to rows `top..top+rows`.
fn accumulate(acc: &mut [i32], stride: usize, width: usize, top: usize, rows: usize, line: Line) {
    let (dir, p0, p1) = if line.y0 < line.y1 {
        (1i64, (line.x0, line.y0), (line.x1, line.y1))
    } else {
        (-1i64, (line.x1, line.y1), (line.x0, line.y0))
    };
    let band_y0 = top as i32 * UNIT;
    let band_y1 = (top + rows) as i32 * UNIT;
    if p1.1 <= band_y0 || p0.1 >= band_y1 {
        return;
    }
    let span_y = i64::from(p1.1 - p0.1);
    let span_x = i64::from(p1.0 - p0.0);
    let x_at = |y: i32| -> i64 { i64::from(p0.0) + span_x * i64::from(y - p0.1) / span_y };
    let first_row = floor_div(p0.1.max(band_y0), UNIT);
    let last_row = floor_div(p1.1.min(band_y1) - 1, UNIT);
    let max_x = width as i64 * i64::from(UNIT);
    for row in first_row..=last_row {
        let y_top = (row * UNIT).max(p0.1);
        let y_bottom = ((row + 1) * UNIT).min(p1.1);
        if y_bottom <= y_top {
            continue;
        }
        let local = (row as usize - top) * stride;
        let cells = &mut acc[local..local + stride];
        // Area unit: one full pixel = ONE (dy is in 1/256 px).
        let d = dir * i64::from(y_bottom - y_top) * i64::from(ONE / UNIT);
        let xa = x_at(y_top).clamp(0, max_x);
        let xb = x_at(y_bottom).clamp(0, max_x);
        let (x0, x1) = if xa < xb { (xa, xb) } else { (xb, xa) };
        let unit = i64::from(UNIT);
        let x0i = x0 / unit;
        let x1i = (x1 + unit - 1) / unit;
        if x1i <= x0i + 1 {
            let xm = (xa + xb) / 2 - x0i * unit;
            let right = d * xm / unit;
            add(cells, x0i, d - right);
            add(cells, x0i + 1, right);
            continue;
        }
        let w = x1 - x0;
        let x0f = x0 - x0i * unit;
        let x1f = x1 - (x1i - 1) * unit;
        let full = i64::from(ONE);
        let a0 = (unit - x0f) * (unit - x0f) * (full / 2) / (w * unit);
        let am = x1f * x1f * (full / 2) / (w * unit);
        let per = full * unit / w;
        let mut placed = 0i64;
        let mut put = |cells: &mut [i32], at: i64, fraction: i64| {
            let value = d * fraction / full;
            placed += value;
            add(cells, at, value);
        };
        put(cells, x0i, a0);
        if x1i == x0i + 2 {
            put(cells, x0i + 1, full - a0 - am);
        } else {
            let a1 = (unit * 3 / 2 - x0f) * full / w;
            put(cells, x0i + 1, a1 - a0);
            for xi in x0i + 2..x1i - 1 {
                put(cells, xi, per);
            }
            let a2 = a1 + (x1i - x0i - 3) * per;
            put(cells, x1i - 1, full - a2 - am);
        }
        // Remainder keeps each row's total exactly `d`.
        add(cells, x1i, d - placed);
    }
}

#[inline]
fn add(cells: &mut [i32], at: i64, value: i64) {
    if let Some(cell) = cells.get_mut(at.max(0) as usize) {
        *cell += value as i32;
    }
}
