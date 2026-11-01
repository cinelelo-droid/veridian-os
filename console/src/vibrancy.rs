//! AQ04 — vibrancy: the blurred, saturated and tinted backdrop behind the
//! menu bar, the Dock and panels.
//!
//! The backdrop of each material region is captured once from the desktop
//! layer (wallpaper), blurred with three separable box passes per axis
//! (≈ gaussian) and saturated/tinted, then cached. Painters sample the cache
//! through `canvas::Paint::Backdrop`, so labels anti-alias against the real
//! material. The cache is rebuilt only when the theme, accent or style
//! revision changes — under QEMU TCG a 800×28 blur costs ~0.1 s, far too
//! much to redo per frame.
use crate::vector::IRect;

pub const MAX_LINE: usize = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    /// Box radius per pass (three passes per axis).
    pub blur: usize,
    /// Saturation in 1/256 (256 = unchanged; macOS materials boost ~1.8×).
    pub saturation: i32,
    /// Tint colour (0x00RRGGBB) and its alpha.
    pub tint: u32,
    pub tint_alpha: u8,
}

/// Light menu bar / Dock material.
pub const LIGHT: Material = Material { blur: 10, saturation: 460, tint: 0x00f6_f6f8, tint_alpha: 150 };
/// Dark material.
pub const DARK: Material = Material { blur: 10, saturation: 420, tint: 0x0020_2228, tint_alpha: 165 };

/// Blur `n` opaque 0x00RRGGBB pixels spaced `step` apart; the edges clamp
/// (backdrops continue past the region in reality).
pub fn box_line(line: &mut [u32], step: usize, n: usize, r: usize, scratch: &mut [u32]) {
    if n == 0 || r == 0 {
        return;
    }
    let w = 2 * r as u32 + 1;
    let at = |i: isize| -> u32 { line[(i.clamp(0, n as isize - 1) as usize) * step] };
    let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
    for i in -(r as isize)..=(r as isize) {
        let p = at(i);
        sr += (p >> 16) & 255;
        sg += (p >> 8) & 255;
        sb += p & 255;
    }
    for i in 0..n {
        scratch[i] = (((sr + w / 2) / w) << 16) | (((sg + w / 2) / w) << 8) | ((sb + w / 2) / w);
        let add = at(i as isize + r as isize + 1);
        let sub = at(i as isize - r as isize);
        sr = sr + ((add >> 16) & 255) - ((sub >> 16) & 255);
        sg = sg + ((add >> 8) & 255) - ((sub >> 8) & 255);
        sb = sb + (add & 255) - (sub & 255);
    }
    for i in 0..n {
        line[i * step] = scratch[i];
    }
}

/// Three box passes per axis over a w×h region with `stride`.
pub fn blur(buf: &mut [u32], w: usize, h: usize, stride: usize, r: usize, scratch: &mut [u32]) {
    for _ in 0..3 {
        for y in 0..h {
            box_line(&mut buf[y * stride..], 1, w, r, scratch);
        }
        for x in 0..w {
            box_line(&mut buf[x..], stride, h, r, scratch);
        }
    }
}

/// Saturate then tint one pixel.
#[inline(always)]
pub fn finish(p: u32, m: &Material) -> u32 {
    let (r, g, b) = (((p >> 16) & 255) as i32, ((p >> 8) & 255) as i32, (p & 255) as i32);
    let l = (r * 54 + g * 183 + b * 19) >> 8;
    let sat = |c: i32| (l + (((c - l) * m.saturation) >> 8)).clamp(0, 255) as u32;
    let s = (sat(r) << 16) | (sat(g) << 8) | sat(b);
    mix(m.tint, s, m.tint_alpha)
}

/// Straight blend of two opaque colours (same rounding as canvas::blend).
#[inline(always)]
pub fn mix(fg: u32, bg: u32, a: u8) -> u32 {
    let a = u32::from(a);
    let mut out = 0;
    for shift in [0, 8, 16] {
        let f = (fg >> shift) & 255;
        let b = (bg >> shift) & 255;
        out |= ((f * a + b * (255 - a) + 127) / 255) << shift;
    }
    out
}

/// Build a material in place: `buf` holds the captured backdrop.
pub fn build(buf: &mut [u32], w: usize, h: usize, stride: usize, m: &Material, scratch: &mut [u32]) {
    blur(buf, w, h, stride, m.blur, scratch);
    for y in 0..h {
        for p in &mut buf[y * stride..y * stride + w] {
            *p = finish(*p, m);
        }
    }
}

/// A cached material region, registered with the canvas sampler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub rect: IRect,
    /// Arena offset of the region's cache (stride = width).
    pub cache: usize,
}
