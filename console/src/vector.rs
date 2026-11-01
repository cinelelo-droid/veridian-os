//! AQ01 — anti-aliased vector rasterizer, integer only (no FPU, no heap).
//!
//! Geometry is 24.8 fixed point (`ONE` = 256 units per pixel). Curves are
//! flattened into lines while the path is built; the scanline filler then
//! accumulates the exact signed area each edge contributes to every pixel
//! (the accumulation/prefix-sum scheme popularised by font-rs, also used by
//! tiny-skia's and zeno's analytic paths — see docs/aqua/THIRD_PARTY.md),
//! resolves it with the non-zero or even-odd rule and composes premultiplied
//! ARGB with source-over. All scratch lives in caller-owned structs so the
//! one-page provider stack never holds a raster buffer.

pub const SHIFT: u32 = 8;
pub const ONE: i32 = 1 << SHIFT;
/// Widest supported clip (the admitted framebuffer is 800 pixels wide).
pub const MAX_WIDTH: usize = 800;
/// Rows resolved per accumulation band.
pub const BAND: usize = 8;
pub const ACC_W: usize = MAX_WIDTH + 2;
pub const MAX_LINES: usize = 2048;
pub const MAX_CONTOURS: usize = 96;
/// Full coverage in accumulator units (row height × pixel width).
const FULL: i32 = ONE * ONE;

/// Pixels to 24.8.
pub const fn px(v: i32) -> i32 {
    v * ONE
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
    /// Whole-pixel coordinates.
    pub const fn px(x: i32, y: i32) -> Self {
        Self { x: x * ONE, y: y * ONE }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub a: Point,
    pub b: Point,
}

/// Integer clip rectangle, exclusive right/bottom, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x0: x, y0: y, x1: x + w, y1: y + h }
    }
    pub fn intersect(self, o: Self) -> Self {
        Self {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
    pub fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRule {
    NonZero,
    EvenOdd,
}

// ---------------------------------------------------------------- math

pub fn isqrt(v: u64) -> u64 {
    if v < 2 {
        return v;
    }
    let mut x = 1u64 << ((64 - v.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + v / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Exact `round(a * b / 255)` for 8-bit operands.
#[inline(always)]
pub fn mul255(a: u32, b: u32) -> u32 {
    let t = a * b + 128;
    (t + (t >> 8)) >> 8
}

/// Scale all four channels of a premultiplied colour by `a/255`.
#[inline(always)]
pub fn scale(c: u32, a: u32) -> u32 {
    if a >= 255 {
        return c;
    }
    let rb = (c & 0x00ff_00ff) * a + 0x0080_0080;
    let rb = ((rb + ((rb >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff;
    let ag = ((c >> 8) & 0x00ff_00ff) * a + 0x0080_0080;
    let ag = (ag + ((ag >> 8) & 0x00ff_00ff)) & 0xff00_ff00;
    rb | ag
}

/// Premultiplied source-over: `src + dst × (1 − src.a)`.
#[inline(always)]
pub fn over(src: u32, dst: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 {
        return src;
    }
    if src == 0 {
        return dst;
    }
    let d = scale(dst, 255 - sa);
    // No channel can overflow: premultiplied channels are ≤ alpha.
    src.wrapping_add(d)
}

/// Straight (non-premultiplied) ARGB to premultiplied.
pub fn premul(argb: u32) -> u32 {
    let a = argb >> 24;
    let r = mul255((argb >> 16) & 255, a);
    let g = mul255((argb >> 8) & 255, a);
    let b = mul255(argb & 255, a);
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Opaque RGB with an alpha byte, premultiplied.
pub fn rgba(rgb: u32, alpha: u8) -> u32 {
    premul((u32::from(alpha) << 24) | (rgb & 0x00ff_ffff))
}

/// Lerp two premultiplied colours, `t` in 0..=256.
#[inline(always)]
pub fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let mut out = 0;
    for shift in [0, 8, 16, 24] {
        let x = (a >> shift) & 255;
        let y = (b >> shift) & 255;
        let v = (x * (256 - t) + y * t + 128) >> 8;
        out |= v.min(255) << shift;
    }
    out
}

// ---------------------------------------------------------------- paths

/// A flattened path: closed contours of lines, plus contour boundaries for
/// the stroker. Building never fails loudly: overflow is latched and the
/// filler refuses an overflowed path instead of drawing a partial shape.
pub struct Path {
    pub lines: [Line; MAX_LINES],
    pub len: usize,
    /// (first line, line count, closed) per contour.
    pub contours: [(u16, u16, bool); MAX_CONTOURS],
    pub contour_len: usize,
    start: Point,
    current: Point,
    open: bool,
    first: usize,
    pub overflow: bool,
    /// More than MAX_CONTOURS contours: still fillable, not strokable.
    pub contours_truncated: bool,
    /// Flattening tolerance in 24.8 units (default 1/32 px: chords lie
    /// inside convex curves, so a coarse tolerance visibly thins shapes).
    pub tolerance: i32,
}

impl Path {
    pub const fn new() -> Self {
        Self {
            lines: [Line { a: Point { x: 0, y: 0 }, b: Point { x: 0, y: 0 } }; MAX_LINES],
            len: 0,
            contours: [(0, 0, false); MAX_CONTOURS],
            contour_len: 0,
            start: Point { x: 0, y: 0 },
            current: Point { x: 0, y: 0 },
            open: false,
            first: 0,
            overflow: false,
            contours_truncated: false,
            tolerance: ONE / 32,
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.contour_len = 0;
        self.open = false;
        self.overflow = false;
        self.contours_truncated = false;
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines[..self.len]
    }

    fn finish(&mut self, closed: bool) {
        if !self.open {
            return;
        }
        if closed && self.current != self.start {
            self.push(self.current, self.start);
            self.current = self.start;
        }
        if self.len > self.first {
            if self.contour_len < MAX_CONTOURS {
                self.contours[self.contour_len] =
                    (self.first as u16, (self.len - self.first) as u16, closed);
                self.contour_len += 1;
            } else {
                // Contours only feed the stroker; fills ignore them, so a
                // stroke output made of many pieces stays fillable.
                self.contours_truncated = true;
            }
        }
        self.open = false;
    }

    fn push(&mut self, a: Point, b: Point) {
        if a == b {
            return;
        }
        if self.len >= MAX_LINES {
            self.overflow = true;
            return;
        }
        self.lines[self.len] = Line { a, b };
        self.len += 1;
    }

    pub fn move_to(&mut self, p: Point) {
        self.finish(false);
        self.start = p;
        self.current = p;
        self.open = true;
        self.first = self.len;
    }

    pub fn line_to(&mut self, p: Point) {
        if !self.open {
            self.move_to(self.current);
        }
        self.push(self.current, p);
        self.current = p;
    }

    /// Quadratic Bézier, flattened so the chord error stays under tolerance:
    /// the error of n uniform segments is |p0 − 2c + p1| / (8n²).
    pub fn quad_to(&mut self, c: Point, p: Point) {
        let p0 = self.current;
        let ddx = (p0.x - 2 * c.x + p.x) as i64;
        let ddy = (p0.y - 2 * c.y + p.y) as i64;
        let dd = isqrt((ddx * ddx + ddy * ddy) as u64) as i64;
        let tol = self.tolerance.max(1) as i64;
        let n = (isqrt((dd / (8 * tol)) as u64) as i64 + 1).clamp(1, 64);
        for i in 1..n {
            // t = i/n in 16.16; Bernstein form in i128, rounded to nearest so
            // mirrored curves flatten to mirrored vertices.
            let t = ((i << 16) + n / 2) / n;
            let u = 65536 - t;
            let ev = |a: i32, b: i32, c2: i32| {
                let v = (u * u) as i128 * a as i128 + (2 * u * t) as i128 * b as i128 + (t * t) as i128 * c2 as i128;
                round_shift(v, 32)
            };
            self.line_to(Point::new(ev(p0.x, c.x, p.x), ev(p0.y, c.y, p.y)));
        }
        self.line_to(p);
    }

    /// Cubic Bézier; n uniform segments bound the error by 3·max|Δ²| / (4n²).
    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) {
        let p0 = self.current;
        let d1x = (p0.x - 2 * c1.x + c2.x) as i64;
        let d1y = (p0.y - 2 * c1.y + c2.y) as i64;
        let d2x = (c1.x - 2 * c2.x + p.x) as i64;
        let d2y = (c1.y - 2 * c2.y + p.y) as i64;
        let dd = isqrt((d1x * d1x + d1y * d1y).max(d2x * d2x + d2y * d2y) as u64) as i64;
        let tol = self.tolerance.max(1) as i64;
        let n = (isqrt((3 * dd / (4 * tol)) as u64) as i64 + 1).clamp(1, 96);
        for i in 1..n {
            let t = ((i << 16) + n / 2) / n;
            let u = 65536 - t;
            let (u, t) = (u as i128, t as i128);
            let (w0, w1, w2, w3) = (u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t);
            let ev = |a: i32, b: i32, c: i32, d: i32| {
                round_shift(w0 * a as i128 + w1 * b as i128 + w2 * c as i128 + w3 * d as i128, 48)
            };
            self.line_to(Point::new(ev(p0.x, c1.x, c2.x, p.x), ev(p0.y, c1.y, c2.y, p.y)));
        }
        self.line_to(p);
    }

    pub fn close(&mut self) {
        self.finish(true);
    }

    /// Finish an open contour without closing it (stroke input).
    pub fn end_open(&mut self) {
        self.finish(false);
    }

    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let lines = self.lines();
        let first = lines.first()?;
        let mut b = (first.a.x, first.a.y, first.a.x, first.a.y);
        for l in lines {
            for p in [l.a, l.b] {
                b.0 = b.0.min(p.x);
                b.1 = b.1.min(p.y);
                b.2 = b.2.max(p.x);
                b.3 = b.3.max(p.y);
            }
        }
        Some(b)
    }

    // ---------------------------------------------------------- shapes

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.move_to(Point::new(x, y));
        self.line_to(Point::new(x + w, y));
        self.line_to(Point::new(x + w, y + h));
        self.line_to(Point::new(x, y + h));
        self.close();
    }

    /// Circular-corner rounded rectangle (cubic arcs, κ = 0.5523).
    pub fn rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32) {
        let r = r.min(w / 2).min(h / 2).max(0);
        if r == 0 {
            return self.rect(x, y, w, h);
        }
        let k = ((r as i64 * KAPPA) >> 16) as i32;
        let (x1, y1) = (x + w, y + h);
        self.move_to(Point::new(x + r, y));
        self.line_to(Point::new(x1 - r, y));
        self.cubic_to(Point::new(x1 - r + k, y), Point::new(x1, y + r - k), Point::new(x1, y + r));
        self.line_to(Point::new(x1, y1 - r));
        self.cubic_to(Point::new(x1, y1 - r + k), Point::new(x1 - r + k, y1), Point::new(x1 - r, y1));
        self.line_to(Point::new(x + r, y1));
        self.cubic_to(Point::new(x + r - k, y1), Point::new(x, y1 - r + k), Point::new(x, y1 - r));
        self.line_to(Point::new(x, y + r));
        self.cubic_to(Point::new(x, y + r - k), Point::new(x + r - k, y), Point::new(x + r, y));
        self.close();
    }

    /// Continuous-curvature ("squircle") rounded rectangle with Apple-like
    /// 60 % corner smoothing: each corner is Bézier → 36° arc → Bézier, so
    /// curvature ramps from the straight edge instead of jumping (the
    /// figma-squircle construction, MIT). Falls back to circular corners
    /// when the smoothed corner would not fit.
    pub fn squircle(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32) {
        let half = w.min(h) / 2;
        let r = r.max(0);
        let reach = mulq(r, SQ_P);
        if r == 0 || reach > half {
            return self.rounded_rect(x, y, w, h, r.min(half));
        }
        // Corner profile in a local frame: start on the "incoming" edge at
        // distance p from the corner, end on the next edge at distance p.
        let (a, b, c, d) = (mulq(r, SQ_A), mulq(r, SQ_B), mulq(r, SQ_C), mulq(r, SQ_D));
        let (hc, hs) = (mulq(r, SQ_HC), mulq(r, SQ_HS));
        // Top-right corner profile in a local frame relative to the corner
        // vertex: u runs along the incoming edge, v along the outgoing one.
        // Bézier (a, b, c, d) → 36° arc (handles hc/hs along the tangents
        // at β = 27°) → mirrored Bézier; symmetric under (u, v) → (−v, −u).
        let p = reach;
        let profile: [(i32, i32); 10] = [
            (-p, 0),
            (-p + a, 0),
            (-p + a + b, 0),
            (-p + a + b + c, d),
            (-p + a + b + c + hc, d + hs),
            (-d - hs, p - a - b - c - hc),
            (-d, p - a - b - c),
            (0, p - a - b),
            (0, p - a),
            (0, p),
        ];
        // (vertex, u axis, v axis) per corner, clockwise on screen.
        let corners = [
            (x + w, y, (1, 0), (0, 1)),
            (x + w, y + h, (0, 1), (-1, 0)),
            (x, y + h, (-1, 0), (0, -1)),
            (x, y, (0, -1), (1, 0)),
        ];
        for (i, &(cx, cy, (ux, uy), (vx, vy))) in corners.iter().enumerate() {
            let q = |n: usize| {
                let (u, v) = profile[n];
                Point::new(cx + u * ux + v * vx, cy + u * uy + v * vy)
            };
            if i == 0 {
                self.move_to(q(0));
            } else {
                self.line_to(q(0));
            }
            self.cubic_to(q(1), q(2), q(3));
            self.cubic_to(q(4), q(5), q(6));
            self.cubic_to(q(7), q(8), q(9));
        }
        self.close();
    }

    pub fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32) {
        let kx = ((rx as i64 * KAPPA) >> 16) as i32;
        let ky = ((ry as i64 * KAPPA) >> 16) as i32;
        self.move_to(Point::new(cx + rx, cy));
        self.cubic_to(Point::new(cx + rx, cy + ky), Point::new(cx + kx, cy + ry), Point::new(cx, cy + ry));
        self.cubic_to(Point::new(cx - kx, cy + ry), Point::new(cx - rx, cy + ky), Point::new(cx - rx, cy));
        self.cubic_to(Point::new(cx - rx, cy - ky), Point::new(cx - kx, cy - ry), Point::new(cx, cy - ry));
        self.cubic_to(Point::new(cx + kx, cy - ry), Point::new(cx + rx, cy - ky), Point::new(cx + rx, cy));
        self.close();
    }

    pub fn circle(&mut self, cx: i32, cy: i32, r: i32) {
        self.ellipse(cx, cy, r, r);
    }

    /// Regular polygon approximating a circle from the 32-step table; used by
    /// the stroker for round joins/caps. Always counter-clockwise in y-down
    /// screen space is irrelevant: `polygon` canonicalises orientation.
    fn disc(&mut self, c: Point, r: i32) {
        let mut pts = [Point::default(); 32];
        for (i, p) in pts.iter_mut().enumerate() {
            let (cs, sn) = UNIT32[i];
            *p = Point::new(c.x + mulq(r, cs), c.y + mulq(r, sn));
        }
        self.polygon(&pts);
    }

    /// Closed polygon with canonical (positive-area) orientation so unions
    /// built from many pieces never cancel under the non-zero rule.
    pub fn polygon(&mut self, pts: &[Point]) {
        if pts.len() < 3 {
            return;
        }
        let mut area: i64 = 0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            area += a.x as i64 * b.y as i64 - b.x as i64 * a.y as i64;
        }
        if area == 0 {
            return;
        }
        if area > 0 {
            self.move_to(pts[0]);
            for p in &pts[1..] {
                self.line_to(*p);
            }
        } else {
            self.move_to(pts[pts.len() - 1]);
            for p in pts[..pts.len() - 1].iter().rev() {
                self.line_to(*p);
            }
        }
        self.close();
    }
}

impl Default for Path {
    fn default() -> Self {
        Self::new()
    }
}

const KAPPA: i64 = 36195;
const SQ_P: i32 = 104858;
const SQ_A: i32 = 36704;
const SQ_B: i32 = 18352;
const SQ_C: i32 = 14019;
const SQ_D: i32 = 7143;
/// Arc chord share of the corner (documented; implied by a..d).
#[allow(dead_code)]
const SQ_ARC: i32 = 28640;
const SQ_HC: i32 = 12331;
const SQ_HS: i32 = 6283;

/// Round-half-away-from-zero shift, symmetric for mirrored geometry.
fn round_shift(v: i128, s: u32) -> i32 {
    let h = 1i128 << (s - 1);
    (if v >= 0 { (v + h) >> s } else { -((-v + h) >> s) }) as i32
}

#[inline(always)]
fn mulq(v: i32, q: i32) -> i32 {
    round_shift(v as i128 * q as i128, 16)
}

/// cos/sin of 2πi/32 in 16.16.
pub const UNIT32: [(i32, i32); 32] = [
    (65536, 0), (64277, 12785), (60547, 25080), (54491, 36410), (46341, 46341), (36410, 54491),
    (25080, 60547), (12785, 64277), (0, 65536), (-12785, 64277), (-25080, 60547), (-36410, 54491),
    (-46341, 46341), (-54491, 36410), (-60547, 25080), (-64277, 12785), (-65536, 0), (-64277, -12785),
    (-60547, -25080), (-54491, -36410), (-46341, -46341), (-36410, -54491), (-25080, -60547),
    (-12785, -64277), (0, -65536), (12785, -64277), (25080, -60547), (36410, -54491), (46341, -46341),
    (54491, -36410), (60547, -25080), (64277, -12785),
];

// ---------------------------------------------------------------- stroker

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    /// Full width in 24.8.
    pub width: i32,
    pub join: Join,
    pub cap: Cap,
    /// Miter limit as a 16.16 ratio of miter length to half-width (4.0 default).
    pub miter_limit: i32,
}

impl Stroke {
    pub const fn new(width: i32) -> Self {
        Self { width, join: Join::Miter, cap: Cap::Butt, miter_limit: 4 << 16 }
    }
}

/// Unit normal (left of a→b) scaled to `h`.
fn normal(a: Point, b: Point, h: i32) -> Point {
    let dx = (b.x - a.x) as i64;
    let dy = (b.y - a.y) as i64;
    let len = isqrt((dx * dx + dy * dy) as u64).max(1) as i64;
    Point::new((-dy * h as i64 / len) as i32, (dx * h as i64 / len) as i32)
}

/// Expand every contour of `src` into filled geometry in `out`: one quad per
/// segment, a join piece per interior vertex and caps on open ends. All
/// pieces have the same orientation, so the non-zero union is the stroke.
pub fn stroke(src: &Path, style: Stroke, out: &mut Path) {
    if src.overflow || src.contours_truncated {
        out.overflow = true;
        return;
    }
    let h = (style.width / 2).max(1);
    for ci in 0..src.contour_len {
        let (first, count, closed) = src.contours[ci];
        let lines = &src.lines[first as usize..first as usize + count as usize];
        if lines.is_empty() {
            continue;
        }
        for l in lines {
            let n = normal(l.a, l.b, h);
            out.polygon(&[
                Point::new(l.a.x + n.x, l.a.y + n.y),
                Point::new(l.b.x + n.x, l.b.y + n.y),
                Point::new(l.b.x - n.x, l.b.y - n.y),
                Point::new(l.a.x - n.x, l.a.y - n.y),
            ]);
        }
        let joins = if closed { lines.len() } else { lines.len() - 1 };
        for i in 0..joins {
            let l0 = lines[i];
            let l1 = lines[(i + 1) % lines.len()];
            join(out, l0, l1, h, style);
        }
        if !closed {
            cap(out, lines[0].b, lines[0].a, h, style.cap);
            let last = lines[lines.len() - 1];
            cap(out, last.a, last.b, h, style.cap);
        }
    }
}

fn join(out: &mut Path, l0: Line, l1: Line, h: i32, style: Stroke) {
    let v = l0.b;
    match style.join {
        Join::Round | Join::Bevel | Join::Miter => {
            let n0 = normal(l0.a, l0.b, h);
            let n1 = normal(l1.a, l1.b, h);
            // Outer side: the turn direction picks which offset pair is outside.
            let d0 = (l0.b.x - l0.a.x) as i64 * (l1.b.y - l1.a.y) as i64
                - (l0.b.y - l0.a.y) as i64 * (l1.b.x - l1.a.x) as i64;
            let s = if d0 > 0 { -1 } else { 1 };
            let a = Point::new(v.x + s * n0.x, v.y + s * n0.y);
            let b = Point::new(v.x + s * n1.x, v.y + s * n1.y);
            if style.join == Join::Round {
                // Outer wedge only, as a fan whose step count follows the
                // turn angle (chord gap ≤ ~h/50): flattened curves turn by a
                // few degrees per vertex and must not cost a full disc each.
                let gap = (a.x - b.x) as i64 * (a.x - b.x) as i64 + (a.y - b.y) as i64 * (a.y - b.y) as i64;
                let chord = isqrt(gap as u64) as i64;
                let steps = ((chord * 8 / (h as i64).max(1)) as usize).clamp(1, 16);
                let mut pts = [Point::default(); 19];
                pts[0] = v;
                pts[1] = a;
                for k in 1..steps {
                    let mx = (n0.x as i64 * (steps - k) as i64 + n1.x as i64 * k as i64) * s as i64;
                    let my = (n0.y as i64 * (steps - k) as i64 + n1.y as i64 * k as i64) * s as i64;
                    let ml = isqrt((mx * mx + my * my) as u64).max(1) as i64;
                    pts[k + 1] = Point::new(v.x + (mx * h as i64 / ml) as i32, v.y + (my * h as i64 / ml) as i32);
                }
                pts[steps + 1] = b;
                out.polygon(&pts[..steps + 2]);
                return;
            }
            if style.join == Join::Miter {
                // Miter tip along the bisector; length h / cos(θ/2).
                let mx = (n0.x + n1.x) as i64;
                let my = (n0.y + n1.y) as i64;
                let ml = isqrt((mx * mx + my * my) as u64) as i64;
                if ml > 0 {
                    // cos(θ/2) = |n0+n1| / (2h)
                    let len = 2 * h as i64 * h as i64 / ml;
                    if (len << 16) <= style.miter_limit as i64 * h as i64 {
                        let tip = Point::new(
                            v.x + (s as i64 * mx * len / ml) as i32,
                            v.y + (s as i64 * my * len / ml) as i32,
                        );
                        out.polygon(&[v, a, tip, b]);
                        return;
                    }
                }
            }
            out.polygon(&[v, a, b]);
        }
    }
}

/// Cap at `end` of the segment travelling from `from`.
fn cap(out: &mut Path, from: Point, end: Point, h: i32, cap: Cap) {
    match cap {
        Cap::Butt => {}
        Cap::Round => out.disc(end, h),
        Cap::Square => {
            let n = normal(from, end, h);
            // Forward direction is the normal rotated by −90°.
            let f = Point::new(n.y, -n.x);
            out.polygon(&[
                Point::new(end.x + n.x, end.y + n.y),
                Point::new(end.x + n.x + f.x, end.y + n.y + f.y),
                Point::new(end.x - n.x + f.x, end.y - n.y + f.y),
                Point::new(end.x - n.x, end.y - n.y),
            ]);
        }
    }
}

// ---------------------------------------------------------------- paint

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    Pad,
    Repeat,
    Reflect,
}

pub const MAX_STOPS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Gradient {
    /// (position 0..=65536, premultiplied colour), ascending positions.
    pub stops: [(u32, u32); MAX_STOPS],
    pub count: usize,
    pub spread: Spread,
    /// 4×4 ordered dither of the interpolated value (hides 8-bit banding).
    pub dither: bool,
}

impl Gradient {
    pub fn two(a: u32, b: u32) -> Self {
        let mut g = Self { stops: [(0, 0); MAX_STOPS], count: 2, spread: Spread::Pad, dither: true };
        g.stops[0] = (0, a);
        g.stops[1] = (65536, b);
        g
    }
    pub fn with(stops: &[(u32, u32)]) -> Self {
        let mut g = Self { stops: [(0, 0); MAX_STOPS], count: 0, spread: Spread::Pad, dither: true };
        for &s in stops.iter().take(MAX_STOPS) {
            g.stops[g.count] = s;
            g.count += 1;
        }
        g
    }

    /// Colour at `t` (16.16, may be outside 0..1 before spread) plus dither bias.
    pub fn at(&self, t: i64, bias: i32) -> u32 {
        let t = match self.spread {
            Spread::Pad => t.clamp(0, 65536),
            Spread::Repeat => t.rem_euclid(65536),
            Spread::Reflect => {
                let m = t.rem_euclid(131072);
                if m > 65536 { 131072 - m } else { m }
            }
        } as u32;
        if self.count == 0 {
            return 0;
        }
        if t <= self.stops[0].0 {
            return self.stops[0].1;
        }
        for i in 1..self.count {
            let (p1, c1) = self.stops[i];
            if t <= p1 {
                let (p0, c0) = self.stops[i - 1];
                let span = (p1 - p0).max(1);
                let w = ((t - p0) as i64 * 4096 / span as i64).clamp(0, 4096) as u32;
                return lerp16(c0, c1, w, bias);
            }
        }
        self.stops[self.count - 1].1
    }
}

/// Lerp with a 12-bit weight (0..=4096); `bias` (−8..=7) is an ordered
/// dither of ±½ of an 8-bit step applied before truncation. Colour channels
/// are clamped to alpha so the result stays a valid premultiplied colour.
fn lerp16(a: u32, b: u32, t: u32, bias: i32) -> u32 {
    let mix = |shift: u32, bias: i32| {
        let x = ((a >> shift) & 255) as i32;
        let y = ((b >> shift) & 255) as i32;
        ((x * (4096 - t as i32) + y * t as i32 + 2048 + bias * 256) >> 12).clamp(0, 255) as u32
    };
    let alpha = mix(24, 0);
    let mut out = alpha << 24;
    for shift in [0, 8, 16] {
        out |= mix(shift, bias).min(alpha) << shift;
    }
    out
}

const BAYER4: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

#[derive(Clone, Copy, Debug)]
pub enum Paint {
    /// Premultiplied ARGB.
    Solid(u32),
    /// Gradient from `a` to `b` (24.8 screen coordinates).
    Linear { a: Point, b: Point, g: Gradient },
    /// Gradient over distance from `c`, reaching 1 at `r` (24.8).
    Radial { c: Point, r: i32, g: Gradient },
}

impl Paint {
    /// Premultiplied colour of pixel (x, y) (sampled at its centre).
    pub fn at(&self, x: i32, y: i32) -> u32 {
        match self {
            Paint::Solid(c) => *c,
            Paint::Linear { a, b, g } => {
                let dx = (b.x - a.x) as i64;
                let dy = (b.y - a.y) as i64;
                let len2 = (dx * dx + dy * dy).max(1);
                let px = (x * ONE + ONE / 2 - a.x) as i64;
                let py = (y * ONE + ONE / 2 - a.y) as i64;
                let t = (px * dx + py * dy) * 65536 / len2;
                g.at(t, dither(g, x, y))
            }
            Paint::Radial { c, r, g } => {
                let px = (x * ONE + ONE / 2 - c.x) as i64;
                let py = (y * ONE + ONE / 2 - c.y) as i64;
                let d = isqrt((px * px + py * py) as u64) as i64;
                let t = d * 65536 / (*r as i64).max(1);
                g.at(t, dither(g, x, y))
            }
        }
    }
}

#[inline(always)]
fn dither(g: &Gradient, x: i32, y: i32) -> i32 {
    if g.dither {
        // ±½ step of 16 in a 4096 scale ≈ ±0.5/255.
        BAYER4[((y & 3) * 4 + (x & 3)) as usize] - 8
    } else {
        0
    }
}

// ---------------------------------------------------------------- targets

/// Anything the filler can compose into. Colours are premultiplied ARGB.
pub trait Target {
    fn clip(&self) -> IRect;
    fn get(&self, x: i32, y: i32) -> u32;
    fn put(&mut self, x: i32, y: i32, c: u32);
    /// Compose `src` (already scaled by coverage) at (x, y); targets with a
    /// cheaper path (opaque framebuffer) may override.
    #[inline(always)]
    fn blend(&mut self, x: i32, y: i32, src: u32) {
        if src >> 24 == 255 {
            self.put(x, y, src);
        } else if src != 0 {
            let d = self.get(x, y);
            self.put(x, y, over(src, d));
        }
    }
}

/// Premultiplied ARGB buffer, row-major with an explicit stride.
pub struct Surface<'a> {
    pub data: &'a mut [u32],
    pub width: i32,
    pub height: i32,
    pub stride: usize,
    /// Screen position of the buffer's (0,0): drawing uses screen coords.
    pub origin: (i32, i32),
    pub clip: IRect,
}

impl<'a> Surface<'a> {
    pub fn new(data: &'a mut [u32], width: i32, height: i32) -> Self {
        let stride = width as usize;
        assert!(data.len() >= stride * height as usize);
        Self { data, width, height, stride, origin: (0, 0), clip: IRect::new(0, 0, width, height) }
    }
    pub fn at_origin(mut self, x: i32, y: i32) -> Self {
        self.origin = (x, y);
        self.clip = IRect::new(x, y, self.width, self.height);
        self
    }
    pub fn fill(&mut self, c: u32) {
        for v in self.data.iter_mut() {
            *v = c;
        }
    }
    #[inline(always)]
    fn index(&self, x: i32, y: i32) -> usize {
        (y - self.origin.1) as usize * self.stride + (x - self.origin.0) as usize
    }
}

impl Target for Surface<'_> {
    fn clip(&self) -> IRect {
        self.clip
    }
    #[inline(always)]
    fn get(&self, x: i32, y: i32) -> u32 {
        self.data[self.index(x, y)]
    }
    #[inline(always)]
    fn put(&mut self, x: i32, y: i32, c: u32) {
        let i = self.index(x, y);
        self.data[i] = c;
    }
}

// ---------------------------------------------------------------- filler

/// Accumulation scratch, reused for every fill.
pub struct Raster {
    acc: [i32; ACC_W * BAND],
    /// Coverage of the last resolved row (exposed for tests and masks).
    pub row: [u8; MAX_WIDTH],
}

impl Raster {
    pub const fn new() -> Self {
        Self { acc: [0; ACC_W * BAND], row: [0; MAX_WIDTH] }
    }

    /// Fill `path` into `target` with `paint`, global `opacity` (0..=255).
    /// Returns the number of pixels touched (non-zero coverage).
    pub fn fill(
        &mut self,
        path: &Path,
        rule: FillRule,
        paint: &Paint,
        opacity: u8,
        target: &mut dyn Target,
        clip: IRect,
    ) -> usize {
        let mut touched = 0;
        self.coverage(path, rule, target.clip().intersect(clip), &mut |x, y, a| {
            let a = mul255(u32::from(a), u32::from(opacity));
            if a == 0 {
                return;
            }
            let c = paint.at(x, y);
            target.blend(x, y, scale(c, a));
            touched += 1;
        });
        touched
    }

    /// Visit the anti-aliased coverage of every pixel of the path inside
    /// `clip`, row by row, left to right. Coverage is 0..=255.
    pub fn coverage(
        &mut self,
        path: &Path,
        rule: FillRule,
        clip: IRect,
        visit: &mut dyn FnMut(i32, i32, u8),
    ) {
        if path.overflow || path.len == 0 || clip.is_empty() {
            return;
        }
        let Some((bx0, by0, bx1, by1)) = path.bounds() else { return };
        let area = clip.intersect(IRect {
            x0: bx0 >> SHIFT,
            y0: by0 >> SHIFT,
            x1: (bx1 + ONE - 1 >> SHIFT) + 1,
            y1: (by1 + ONE - 1 >> SHIFT) + 1,
        });
        if area.is_empty() {
            return;
        }
        let width = ((area.x1 - area.x0) as usize).min(MAX_WIDTH);
        let x_origin = area.x0;
        let mut band_y = area.y0;
        while band_y < area.y1 {
            let rows = ((area.y1 - band_y) as usize).min(BAND);
            for line in path.lines() {
                accumulate(&mut self.acc, width, band_y, rows, x_origin, *line);
            }
            for r in 0..rows {
                let base = r * ACC_W;
                let mut sum = 0i32;
                for x in 0..width {
                    sum += self.acc[base + x];
                    self.acc[base + x] = 0;
                    let a = resolve(sum, rule);
                    self.row[x] = a;
                    if a != 0 {
                        visit(x_origin + x as i32, band_y + r as i32, a);
                    }
                }
                self.acc[base + width] = 0;
                self.acc[base + width + 1] = 0;
            }
            band_y += rows as i32;
        }
    }
}

impl Default for Raster {
    fn default() -> Self {
        Self::new()
    }
}

#[inline(always)]
fn resolve(sum: i32, rule: FillRule) -> u8 {
    let a = match rule {
        FillRule::NonZero => sum.unsigned_abs().min(FULL as u32),
        FillRule::EvenOdd => {
            let m = sum.unsigned_abs() % (2 * FULL as u32);
            if m > FULL as u32 { 2 * FULL as u32 - m } else { m }
        }
    };
    ((a * 255 + (FULL as u32) / 2) / FULL as u32) as u8
}

/// Add one edge's signed area to the band rows it crosses.
fn accumulate(acc: &mut [i32], width: usize, band_y: i32, rows: usize, x_origin: i32, l: Line) {
    let (a, b, dir) = if l.a.y < l.b.y {
        (l.a, l.b, 1i32)
    } else if l.a.y > l.b.y {
        (l.b, l.a, -1i32)
    } else {
        return;
    };
    let top = band_y * ONE;
    let bottom = (band_y + rows as i32) * ONE;
    if b.y <= top || a.y >= bottom {
        return;
    }
    let ox = x_origin * ONE;
    let (ax, ay, bx, by) = ((a.x - ox) as i64, a.y as i64, (b.x - ox) as i64, b.y as i64);
    let x_at = |y: i64| ax + (bx - ax) * (y - ay) / (by - ay);
    let ys = ay.max(top as i64);
    let ye = by.min(bottom as i64);
    let mut row_y = (ys >> SHIFT) << SHIFT;
    while row_y < ye {
        let y0 = ys.max(row_y);
        let y1 = ye.min(row_y + ONE as i64);
        if y1 > y0 {
            let r = ((row_y >> SHIFT) - band_y as i64) as usize;
            let row = &mut acc[r * ACC_W..r * ACC_W + width + 2];
            span(row, width, x_at(y0), x_at(y1), (y1 - y0) as i32 * dir);
        }
        row_y += ONE as i64;
    }
}

/// Distribute a row-local edge piece of signed height `d` (24.8) spanning
/// x0..x1 (24.8, relative to the band origin) into `row`.
fn span(row: &mut [i32], width: usize, x0: i64, x1: i64, d: i32) {
    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let w = (width as i64) << SHIFT;
    let one = ONE as i64;
    let d = d as i64;
    if hi <= 0 {
        row[0] += (d * one) as i32;
        return;
    }
    if lo >= w {
        return;
    }
    if hi == lo {
        let c = (lo >> SHIFT) as usize;
        let f = lo - ((c as i64) << SHIFT);
        row[c] += (d * (one - f)) as i32;
        row[c + 1] += (d * f) as i32;
        return;
    }
    let dx = hi - lo;
    // D(x): cumulative share of d up to x; telescoping keeps Σ = d exactly.
    let share = |x: i64| d * (x - lo) / dx;
    let mut cursor = lo;
    if lo < 0 {
        let part = share(0);
        row[0] += (part * one) as i32;
        cursor = 0;
    }
    let end = hi.min(w);
    let mut prev = share(cursor);
    while cursor < end {
        let c = cursor >> SHIFT;
        let next = ((c + 1) << SHIFT).min(end);
        let s = share(next);
        let part = s - prev;
        prev = s;
        let mid = (cursor + next) / 2 - (c << SHIFT);
        let c = c as usize;
        row[c] += (part * (one - mid)) as i32;
        row[c + 1] += (part * mid) as i32;
        cursor = next;
    }
}

// ---------------------------------------------------------------- helpers

/// Convenience: fill a path built by `build` with a solid colour.
pub fn fill_with(
    raster: &mut Raster,
    path: &mut Path,
    target: &mut dyn Target,
    paint: &Paint,
    build: impl FnOnce(&mut Path),
) -> usize {
    path.clear();
    build(path);
    path.end_open();
    let clip = target.clip();
    raster.fill(path, FillRule::NonZero, paint, 255, target, clip)
}

/// FNV-1a over a pixel buffer: golden pins for host tests and evidence.
pub fn digest(pixels: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in pixels {
        for byte in p.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}
