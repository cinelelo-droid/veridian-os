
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
