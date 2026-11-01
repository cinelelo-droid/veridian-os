//! AQ03 — soft window shadows as a blurred nine-slice.
//!
//! One S×S alpha tile per shadow style is built once: the window's
//! continuous-curvature outline (AQ01) is rasterized into the tile's middle
//! and blurred with three box passes per axis (≈ gaussian, the classic
//! Kovesi/W3C approximation). Composition samples it as a nine-slice: tile
//! corners map to the shadow corners, and the tile's centre row/column is
//! stretched along the edges, so a shadow of any window size costs one tile.
use crate::vector::{self, FillRule, IRect, Path, Raster};

/// Largest tile edge supported by the scratch row.
pub const MAX_TILE: usize = 160;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Box radius of each of the three passes (σ ≈ radius).
    pub blur: i32,
    pub dx: i32,
    pub dy: i32,
    pub opacity: u8,
}

/// macOS-like key window: wide, soft, offset downwards.
pub const ACTIVE: Style = Style { blur: 9, dx: 0, dy: 10, opacity: 110 };
/// Inactive windows: tighter and lighter.
pub const INACTIVE: Style = Style { blur: 5, dx: 0, dy: 5, opacity: 70 };

impl Style {
    /// Distance the blur reaches beyond the outline (3 passes of `blur`).
    pub const fn extent(self) -> i32 {
        self.blur * 3 + 1
    }
    /// Tile edge for a window corner of `radius`.
    pub const fn tile(self, radius: i32) -> i32 {
        let corner = (radius * 8 + 4) / 5 + 2;
        2 * (self.extent() + corner) + 1
    }
}

/// Map a coordinate inside a box of length `len` to the tile axis.
#[inline(always)]
pub fn slice(v: i32, len: i32, size: i32) -> i32 {
    let half = size / 2;
    if v < half {
        v
    } else if v >= len - half {
        size - (len - v)
    } else {
        half
    }
}

/// Build the tile into `tile` (S×S bytes, one per entry). Returns S.
pub fn build(style: Style, radius: i32, smooth: bool, tile: &mut [u8], raster: &mut Raster, path: &mut Path) -> i32 {
    let s = style.tile(radius);
    assert!(s as usize <= MAX_TILE && tile.len() >= (s * s) as usize);
    let e = style.extent();
    tile[..(s * s) as usize].fill(0);
    path.clear();
    let (o, len) = (vector::px(e), vector::px(s - 2 * e));
    if smooth {
        path.squircle(o, o, len, len, vector::px(radius));
    } else {
        path.rounded_rect(o, o, len, len, vector::px(radius));
    }
    raster.coverage(path, FillRule::NonZero, IRect::new(0, 0, s, s), &mut |x, y, a| {
        tile[(y * s + x) as usize] = a;
    });
    let mut scratch = [0u8; MAX_TILE];
    for _ in 0..3 {
        for y in 0..s as usize {
            box_line(&mut tile[y * s as usize..(y + 1) * s as usize], 1, s as usize, style.blur as usize, &mut scratch);
        }
        for x in 0..s as usize {
            box_line(&mut tile[x..], s as usize, s as usize, style.blur as usize, &mut scratch);
        }
    }
    s
}

/// One box-blur pass over `n` bytes spaced `step` apart; samples outside
/// the line are zero (the shadow fades to nothing at the tile edge).
pub fn box_line(line: &mut [u8], step: usize, n: usize, r: usize, scratch: &mut [u8]) {
    let w = 2 * r as u32 + 1;
    let mut sum: u32 = 0;
    for i in 0..n.min(r + 1) {
        sum += u32::from(line[i * step]);
    }
    for i in 0..n {
        scratch[i] = ((sum + w / 2) / w) as u8;
        if i + r + 1 < n {
            sum += u32::from(line[(i + r + 1) * step]);
        }
        if i >= r {
            sum -= u32::from(line[(i - r) * step]);
        }
    }
    for i in 0..n {
        line[i * step] = scratch[i];
    }
}
