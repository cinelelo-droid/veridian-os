//! AQ02 — compositor: per-window offscreen surfaces, z-order and
//! premultiplied composition over the desktop layer.
//!
//! Surfaces live in a caller-provided arena (natively: the second 2 MiB
//! IoMem frame of the display untyped, off-screen VRAM), so no console
//! page is spent on window pixels. Composition works one damage strip at
//! a time: the desktop layer is painted into a strip buffer, then every
//! visible layer is composed bottom-to-top — its soft shadow (AQ03), then
//! its content clipped by an anti-aliased continuous-curvature corner mask
//! (AQ01 rasterizer) and scaled by the layer opacity — and the strip is
//! stored once to the framebuffer. All arithmetic is integer.
use crate::vector::{self, FillRule, IRect, Path, Raster, mul255};

pub const MAX_LAYERS: usize = 4;
/// Largest corner mask edge (continuous corners reach 1.6 × radius).
pub const MAX_CORNER: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    /// Arena offset (in pixels, one alpha byte per u32) of the S×S tile.
    pub tile: usize,
    pub size: i32,
    /// Distance the blurred shadow reaches beyond the window edge.
    pub extent: i32,
    pub dx: i32,
    pub dy: i32,
    pub opacity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layer {
    pub id: u8,
    pub rect: IRect,
    /// Arena offset of the surface's first pixel and its row stride.
    pub surface: usize,
    pub stride: usize,
    pub radius: i32,
    /// Continuous-curvature (squircle) corners; false = circular arcs.
    pub smooth: bool,
    pub opacity: u8,
    /// Surface pixels are 0x00RRGGBB painter output (treated as opaque);
    /// otherwise they are premultiplied ARGB.
    pub opaque: bool,
    pub shadow: Option<Shadow>,
    pub visible: bool,
}

impl Layer {
    pub const fn new(id: u8, rect: IRect, surface: usize) -> Self {
        Self {
            id,
            rect,
            surface,
            stride: (rect.x1 - rect.x0) as usize,
            radius: 0,
            smooth: true,
            opacity: 255,
            opaque: true,
            shadow: None,
            visible: true,
        }
    }
    pub fn width(&self) -> i32 {
        self.rect.x1 - self.rect.x0
    }
    pub fn height(&self) -> i32 {
        self.rect.y1 - self.rect.y0
    }
    /// Screen area the layer can change, shadow included.
    pub fn footprint(&self) -> IRect {
        match self.shadow {
            Some(s) => IRect {
                x0: self.rect.x0.min(self.rect.x0 - s.extent + s.dx),
                y0: self.rect.y0.min(self.rect.y0 - s.extent + s.dy),
                x1: self.rect.x1.max(self.rect.x1 + s.extent + s.dx),
                y1: self.rect.y1.max(self.rect.y1 + s.extent + s.dy),
            },
            None => self.rect,
        }
    }
}

/// Anti-aliased coverage of one corner (top-left orientation).
#[derive(Clone, Copy)]
pub struct Corner {
    pub radius: i32,
    pub size: usize,
    pub mask: [u8; MAX_CORNER * MAX_CORNER],
}

impl Corner {
    pub const EMPTY: Self = Self { radius: 0, size: 0, mask: [0; MAX_CORNER * MAX_CORNER] };

    /// Rasterize the top-left corner in place (the mask never transits the
    /// one-page provider stack).
    pub fn build_into(&mut self, radius: i32, smooth: bool, raster: &mut Raster, path: &mut Path) {
        self.mask.fill(0);
        self.radius = radius.max(0);
        let reach = if smooth { (radius * 8 + 4) / 5 } else { radius };
        let size = (reach.max(0) as usize + 1).min(MAX_CORNER);
        self.size = if radius <= 0 { 0 } else { size };
        if radius <= 0 {
            return;
        }
        let big = (size as i32) * 4;
        path.clear();
        if smooth {
            path.squircle(0, 0, vector::px(big), vector::px(big), vector::px(radius));
        } else {
            path.rounded_rect(0, 0, vector::px(big), vector::px(big), vector::px(radius));
        }
        let mask = &mut self.mask;
        raster.coverage(path, FillRule::NonZero, IRect::new(0, 0, size as i32, size as i32), &mut |x, y, a| {
            mask[y as usize * size + x as usize] = a;
        });
    }

    /// Coverage of pixel (x, y) of a w×h rectangle with this corner on all
    /// four sides (the squircle is symmetric, so mirroring is exact).
    #[inline(always)]
    pub fn at(&self, w: i32, h: i32, x: i32, y: i32) -> u8 {
        let m = self.size as i32;
        if m == 0 {
            return 255;
        }
        let (cx, cy) = (x.min(w - 1 - x), y.min(h - 1 - y));
        if cx >= m || cy >= m {
            return 255;
        }
        self.mask[cy as usize * self.size + cx as usize]
    }
}

pub struct Compositor {
    pub layers: [Layer; MAX_LAYERS],
    pub corners: [Corner; MAX_LAYERS],
    /// Indices into `layers`, bottom to top.
    order: [u8; MAX_LAYERS],
    pub count: usize,
    /// Statistics of the last frame (evidence lines).
    pub composed: usize,
    pub shadowed: usize,
}

impl Compositor {
    pub const fn new() -> Self {
        Self {
            layers: [Layer::new(0, IRect { x0: 0, y0: 0, x1: 0, y1: 0 }, 0); MAX_LAYERS],
            corners: [Corner::EMPTY; MAX_LAYERS],
            order: [0; MAX_LAYERS],
            count: 0,
            composed: 0,
            shadowed: 0,
        }
    }

    /// Add a layer on top; returns its slot.
    pub fn push(&mut self, layer: Layer, raster: &mut Raster, path: &mut Path) -> Option<usize> {
        if self.count >= MAX_LAYERS {
            return None;
        }
        let slot = self.count;
        self.layers[slot] = layer;
        self.corners[slot].build_into(layer.radius, layer.smooth, raster, path);
        self.order[self.count] = slot as u8;
        self.count += 1;
        Some(slot)
    }

    /// Change a layer's corner radius (rebuilds its mask).
    pub fn set_radius(&mut self, slot: usize, radius: i32, raster: &mut Raster, path: &mut Path) {
        if self.layers[slot].radius != radius || self.corners[slot].radius != radius {
            self.layers[slot].radius = radius;
            let smooth = self.layers[slot].smooth;
            self.corners[slot].build_into(radius, smooth, raster, path);
        }
    }

    pub fn find(&self, id: u8) -> Option<usize> {
        (0..self.count).find(|&i| self.layers[i].id == id)
    }

    /// Bottom-to-top layer slots.
    pub fn order(&self) -> &[u8] {
        &self.order[..self.count]
    }

    /// Move a layer to the top of the z-order. Returns the screen area
    /// whose composition changed (the union of overlaps), if any.
    pub fn raise(&mut self, slot: usize) -> Option<IRect> {
        let pos = self.order[..self.count].iter().position(|&s| s as usize == slot)?;
        if pos + 1 == self.count {
            return None;
        }
        let mut changed: Option<IRect> = None;
        let me = self.layers[slot].footprint();
        for &other in &self.order[pos + 1..self.count] {
            let o = self.layers[other as usize].footprint().intersect(me);
            if !o.is_empty() {
                changed = Some(changed.map_or(o, |c| union(c, o)));
            }
        }
        self.order.copy_within(pos + 1..self.count, pos);
        self.order[self.count - 1] = slot as u8;
        changed
    }

    /// Topmost visible layer containing (x, y): pointer routing.
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.order[..self.count].iter().rev().map(|&s| s as usize).find(|&s| {
            let l = &self.layers[s];
            l.visible
                && x >= l.rect.x0
                && x < l.rect.x1
                && y >= l.rect.y0
                && y < l.rect.y1
                && self.corners[s].at(l.width(), l.height(), x - l.rect.x0, y - l.rect.y0) >= 128
        })
    }

    /// Compose every visible layer over `dst`, which holds the opaque desktop
    /// layer for `strip` (row-major, `dst_stride` pixels per row, (0,0) at
    /// the strip's top-left). `arena` holds surfaces and shadow tiles.
    pub fn compose(&mut self, arena: &[u32], dst: &mut [u32], dst_stride: usize, strip: IRect) {
        for i in 0..self.count {
            let slot = self.order[i] as usize;
            let layer = self.layers[slot];
            if !layer.visible || layer.opacity == 0 {
                continue;
            }
            if let Some(s) = layer.shadow {
                self.shadowed += shadow_pass(&layer, &s, arena, dst, dst_stride, strip);
            }
            let area = layer.rect.intersect(strip);
            if area.is_empty() {
                continue;
            }
            let corner = &self.corners[slot];
            let (w, h) = (layer.width(), layer.height());
            for y in area.y0..area.y1 {
                let ly = y - layer.rect.y0;
                let src_row = layer.surface + ly as usize * layer.stride;
                let dst_row = (y - strip.y0) as usize * dst_stride;
                for x in area.x0..area.x1 {
                    let lx = x - layer.rect.x0;
                    let cov = mul255(u32::from(corner.at(w, h, lx, ly)), u32::from(layer.opacity));
                    if cov == 0 {
                        continue;
                    }
                    let mut src = arena[src_row + lx as usize];
                    if layer.opaque {
                        src |= 0xff00_0000;
                    }
                    let d = &mut dst[dst_row + (x - strip.x0) as usize];
                    *d = vector::over(vector::scale(src, cov), *d | 0xff00_0000) & 0x00ff_ffff;
                }
            }
            self.composed += ((area.x1 - area.x0) * (area.y1 - area.y0)) as usize;
        }
    }
}

impl Default for Compositor {
    fn default() -> Self {
        Self::new()
    }
}

pub fn union(a: IRect, b: IRect) -> IRect {
    IRect { x0: a.x0.min(b.x0), y0: a.y0.min(b.y0), x1: a.x1.max(b.x1), y1: a.y1.max(b.y1) }
}

/// Darken `dst` by the layer's nine-slice shadow inside `strip`.
fn shadow_pass(layer: &Layer, s: &Shadow, arena: &[u32], dst: &mut [u32], dst_stride: usize, strip: IRect) -> usize {
    let box_ = IRect {
        x0: layer.rect.x0 - s.extent + s.dx,
        y0: layer.rect.y0 - s.extent + s.dy,
        x1: layer.rect.x1 + s.extent + s.dx,
        y1: layer.rect.y1 + s.extent + s.dy,
    };
    let area = box_.intersect(strip);
    if area.is_empty() || s.opacity == 0 {
        return 0;
    }
    let (bw, bh) = (box_.x1 - box_.x0, box_.y1 - box_.y0);
    let mut n = 0;
    for y in area.y0..area.y1 {
        let ty = crate::shadow::slice(y - box_.y0, bh, s.size);
        let row = s.tile + (ty * s.size) as usize;
        let dst_row = (y - strip.y0) as usize * dst_stride;
        for x in area.x0..area.x1 {
            let tx = crate::shadow::slice(x - box_.x0, bw, s.size);
            let a = mul255(arena[row + tx as usize] & 255, u32::from(s.opacity));
            if a != 0 {
                let d = &mut dst[dst_row + (x - strip.x0) as usize];
                *d = vector::scale(*d, 255 - a) & 0x00ff_ffff;
                n += 1;
            }
        }
    }
    n
}

// ------------------------------------------------------------ AQ10/AQ11
// (append to console/src/compositor.rs)
// Transformed composition: a layer drawn into a destination trapezoid
// (scale/translate for open/close and Mission Control, bent sides for the
// genie minimise). Each destination pixel box-filters its source footprint
// (≤ MAX_TAPS² taps), so downscaled thumbnails are averaged, not point
// sampled; the AA corner mask is filtered with the colour (premultiplied)
// and the trapezoid's left/right edges get fractional coverage.

/// Most taps per axis of the box filter (larger footprints are strided).
pub const MAX_TAPS: i32 = 6;

impl Compositor {
    /// Compose layer `slot` through `quad` (instead of its rect) over `dst`
    /// for `strip`. `shadow` draws its nine-slice shadow around the quad
    /// bounds (unbent quads only), faded with the layer opacity.
    #[allow(clippy::too_many_arguments)]
    pub fn compose_quad(&mut self, slot: usize, quad: &crate::motion::Quad, shadow: bool, arena: &[u32], dst: &mut [u32], dst_stride: usize, strip: IRect) {
        let layer = self.layers[slot];
        if layer.opacity == 0 || quad.bottom <= quad.top {
            return;
        }
        let b = quad.bounds();
        if shadow && !quad.bend {
            if let Some(mut s) = layer.shadow {
                s.opacity = mul255(u32::from(s.opacity), u32::from(layer.opacity)) as u8;
                let mut moved = layer;
                moved.rect = IRect { x0: b.x0, y0: b.y0, x1: b.x1, y1: b.y1 };
                self.shadowed += shadow_pass(&moved, &s, arena, dst, dst_stride, strip);
            }
        }
        let corner = &self.corners[slot];
        self.composed += quad_pass(&layer, corner, quad, arena, dst, dst_stride, strip);
    }
}

/// (left, right) edges in 24.8 of a quad at destination row `y`.
#[inline(always)]
pub fn quad_row(q: &crate::motion::Quad, y: i32) -> (i32, i32) {
    let h = i64::from(q.bottom - q.top);
    let f = ((i64::from(y - q.top) * 2 + 1) * i64::from(crate::motion::UNIT) / (2 * h)) as i32;
    let s = if q.bend { crate::motion::smoothstep(f) } else { f };
    (crate::motion::mix_q16(q.tl, q.bl, s), crate::motion::mix_q16(q.tr, q.br, s))
}

fn quad_pass(layer: &Layer, corner: &Corner, q: &crate::motion::Quad, arena: &[u32], dst: &mut [u32], dst_stride: usize, strip: IRect) -> usize {
    let (w, h) = (layer.width(), layer.height());
    if w <= 0 || h <= 0 {
        return 0;
    }
    let qh = i64::from(q.bottom - q.top);
    let mut n = 0;
    for y in q.top.max(strip.y0)..q.bottom.min(strip.y1) {
        let (left, right) = quad_row(q, y);
        let span = i64::from((right - left).max(1));
        let sy0 = ((i64::from(y - q.top) * i64::from(h)) / qh) as i32;
        let sy1 = (((i64::from(y + 1 - q.top) * i64::from(h)) / qh) as i32).max(sy0 + 1).min(h);
        let sy0 = sy0.min(h - 1);
        let ystep = ((sy1 - sy0) + MAX_TAPS - 1) / MAX_TAPS;
        let px0 = (left >> 8).max(strip.x0);
        let px1 = ((right + 255) >> 8).min(strip.x1);
        let dst_row = (y - strip.y0) as usize * dst_stride;
        for x in px0..px1 {
            let a = (x << 8).max(left);
            let e = ((x + 1) << 8).min(right);
            if e <= a {
                continue;
            }
            let edge = ((e - a) as u32 * 255 + 128) >> 8;
            let sx0 = ((i64::from(a - left) * i64::from(w)) / span) as i32;
            let sx1 = (((i64::from(e - left) * i64::from(w)) / span) as i32).max(sx0 + 1).min(w);
            let sx0 = sx0.min(w - 1);
            let xstep = ((sx1 - sx0) + MAX_TAPS - 1) / MAX_TAPS;
            let (mut r, mut g, mut bl, mut al, mut taps) = (0u32, 0u32, 0u32, 0u32, 0u32);
            let mut sy = sy0;
            while sy < sy1 {
                let row = layer.surface + sy as usize * layer.stride;
                let mut sx = sx0;
                while sx < sx1 {
                    let m = u32::from(corner.at(w, h, sx, sy));
                    let mut c = arena[row + sx as usize];
                    if layer.opaque {
                        c |= 0xff00_0000;
                    }
                    let c = vector::scale(c, m);
                    al += c >> 24;
                    r += (c >> 16) & 255;
                    g += (c >> 8) & 255;
                    bl += c & 255;
                    taps += 1;
                    sx += xstep;
                }
                sy += ystep;
            }
            if taps == 0 || al == 0 {
                continue;
            }
            let half = taps / 2;
            let src = (((al + half) / taps) << 24) | (((r + half) / taps) << 16) | (((g + half) / taps) << 8) | ((bl + half) / taps);
            let cov = mul255(edge, u32::from(layer.opacity));
            if cov == 0 {
                continue;
            }
            let d = &mut dst[dst_row + (x - strip.x0) as usize];
            *d = vector::over(vector::scale(src, cov), *d | 0xff00_0000) & 0x00ff_ffff;
            n += 1;
        }
    }
    n
}
