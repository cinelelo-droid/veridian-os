//! AQ02–AQ04 native glue: off-screen VRAM arena, strip composition and
//! cached vibrancy materials for the console desktop.
//!
//! Memory (no console page is spent on pixels; see docs/aqua/AQ02.md):
//! * frame 1 (IoMem@43, the visible 2 MiB): pixels 0..480 000 are the
//!   800×600 raster; the 44 288-pixel tail holds the strip buffer and the
//!   menu-bar material cache.
//! * frame 2 (IoMem@44, the next 2 MiB of the display untyped, mapped right
//!   after frame 1): the app window surface, Dock material, shadow tiles,
//!   the AQ01 rasterizer scratch, and (C10) the AQ05 glyph cache store and
//!   the AQ06 icon surface, which otherwise cost ~65 KB of console statics
//!   (console staging band is 200 pages; the statics keep a small fallback
//!   for no-arena mode).
use crate::canvas::{self, Pixels};
use crate::compositor::{Compositor, Layer, Shadow};
use crate::layout::{Layout, Rect, WIDTH};
use crate::shadow::{self, Style};
use crate::theme::Theme;
use crate::vector::{IRect, Path, Raster};
use crate::vibrancy::{self, Material};

pub const FRAME_PIXELS: usize = 1 << 19;
pub const STRIP: usize = 480_000;
pub const STRIP_ROWS: usize = crate::damage::LINES;
pub const MENU_CACHE: usize = STRIP + WIDTH * STRIP_ROWS;
pub const MENU_ROWS: usize = 28;
// Frame-2 offsets (relative to frame 2).
/// The window surface covers screen rows SURFACE_TOP..SURFACE_TOP+502.
pub const SURFACE_TOP: usize = 28;
pub const SURFACE_ROWS: usize = 502;
pub const DOCK_CACHE: usize = WIDTH * SURFACE_ROWS;
pub const DOCK_MAX: usize = WIDTH * 64;
/// Shadow tiles are sized for the native window radius (the only radius
/// `init` is called with), not `shadow::MAX_TILE`: 107² + 83² words instead
/// of 2 × 160², which frees room for the glyph and icon stores.
const fn tile_words(style: Style) -> usize {
    let t = style.tile(crate::layout::NATIVE.window_radius as i32) as usize;
    t * t
}
pub const TILE_ACTIVE_WORDS: usize = tile_words(shadow::ACTIVE);
pub const TILE_INACTIVE_WORDS: usize = tile_words(shadow::INACTIVE);
const fn align16(v: usize) -> usize {
    (v + 15) & !15
}
pub const TILE_ACTIVE: usize = DOCK_CACHE + DOCK_MAX;
pub const TILE_INACTIVE: usize = TILE_ACTIVE + TILE_ACTIVE_WORDS;
pub const RASTER: usize = align16(TILE_INACTIVE + TILE_INACTIVE_WORDS);
pub const PATH: usize = align16(RASTER + core::mem::size_of::<Raster>().div_ceil(4) + 16);
pub const SCRATCH: usize = align16(PATH + core::mem::size_of::<Path>().div_ceil(4) + 16);
/// AQ05 glyph cache store (`text::adopt_store`).
pub const GLYPHS: usize = align16(SCRATCH + WIDTH);
/// AQ06 icon surface planes (`icon_raster::adopt_store`).
pub const ICONS: usize = align16(GLYPHS + crate::text::STORE_BYTES.div_ceil(4));
pub const ARENA_END: usize = ICONS + crate::icon_raster::STORE_WORDS;
const _: () = assert!(MENU_CACHE + WIDTH * MENU_ROWS <= FRAME_PIXELS);
const _: () = assert!(ARENA_END <= FRAME_PIXELS);
const _: () = assert!(shadow::ACTIVE.tile(crate::layout::NATIVE.window_radius as i32) as usize <= shadow::MAX_TILE);
const _: () = assert!(shadow::INACTIVE.tile(crate::layout::NATIVE.window_radius as i32) as usize <= shadow::MAX_TILE);

pub const WINDOW: u8 = 1;

pub struct State {
    pub ready: bool,
    /// Virtual address of frame 1 (frame 2 follows contiguously).
    pub base: usize,
    pub compositor: Compositor,
    tiles: [(i32, Style); 2],
    backdrop_key: u64,
    pub strips: usize,
}

pub static mut STATE: State = State {
    ready: false,
    base: 0,
    compositor: Compositor::new(),
    tiles: [(0, shadow::ACTIVE), (0, shadow::INACTIVE)],
    backdrop_key: u64::MAX,
    strips: 0,
};

/// Whole two-frame arena as one slice.
///
/// # Safety
/// `base` must map 2 × 2 MiB of RW memory; provider thread only.
unsafe fn arena(base: usize) -> &'static mut [u32] {
    unsafe { core::slice::from_raw_parts_mut(base as *mut u32, 2 * FRAME_PIXELS) }
}

/// Frame-2 offset → arena offset.
const fn f2(off: usize) -> usize {
    FRAME_PIXELS + off
}

/// Build shadow tiles and the window layer. `base` maps both frames.
///
/// # Safety
/// Provider thread only, once, after both frames are mapped at `base`.
#[inline(never)]
pub unsafe fn init(base: usize, radius: i32) -> bool {
    unsafe {
        let s = &mut *(&raw mut STATE);
        let a = arena(base);
        // Zeroed scratch is a valid empty Raster/Path (built in place: the
        // provider stack is one page).
        let rp = a.as_mut_ptr().add(f2(RASTER));
        core::ptr::write_bytes(rp as *mut u8, 0, core::mem::size_of::<Raster>());
        let pp = a.as_mut_ptr().add(f2(PATH));
        core::ptr::write_bytes(pp as *mut u8, 0, core::mem::size_of::<Path>());
        let raster = &mut *(rp as *mut Raster);
        let path = &mut *(pp as *mut Path);
        path.tolerance = crate::vector::ONE / 32;
        for (i, style) in [shadow::ACTIVE, shadow::INACTIVE].into_iter().enumerate() {
            let off = f2(if i == 0 { TILE_ACTIVE } else { TILE_INACTIVE });
            let n = if i == 0 { TILE_ACTIVE_WORDS } else { TILE_INACTIVE_WORDS };
            let t = style.tile(radius);
            if t <= 0 || (t * t) as usize > n {
                return false;
            }
            let bytes = core::slice::from_raw_parts_mut(a.as_mut_ptr().add(off) as *mut u8, n);
            let size = shadow::build(style, radius, false, bytes, raster, path);
            // Widen bytes to one u32 per entry in place, back to front.
            let words = a.as_mut_ptr().add(off);
            for k in (0..(size * size) as usize).rev() {
                let v = *(words as *const u8).add(k);
                *words.add(k) = u32::from(v);
            }
            s.tiles[i] = (size, style);
        }
        let mut layer = Layer::new(WINDOW, IRect::new(0, 0, 0, 0), 0);
        layer.smooth = false;
        layer.radius = radius;
        layer.stride = WIDTH;
        layer.visible = false;
        if s.compositor.push(layer, raster, path).is_none() {
            return false;
        }
        s.base = base;
        // Move the big text/icon working sets out of console statics.
        crate::text::adopt_store(a.as_mut_ptr().add(f2(GLYPHS)) as *mut u8);
        crate::icon_raster::adopt_store(a.as_mut_ptr().add(f2(ICONS)));
        s.ready = true;
        true
    }
}

/// Place the app window layer for this frame.
///
/// # Safety
/// Provider thread only.
#[inline(never)]
pub unsafe fn place(layout: &Layout, visible: bool, active: bool) {
    unsafe {
        let s = &mut *(&raw mut STATE);
        let w = layout.window;
        let slot = 0;
        let raster = &mut *((s.base as *mut u32).add(f2(RASTER)) as *mut Raster);
        let path = &mut *((s.base as *mut u32).add(f2(PATH)) as *mut Path);
        s.compositor.set_radius(slot, layout.window_radius as i32, raster, path);
        let (size, style) = s.tiles[usize::from(!active)];
        let l = &mut s.compositor.layers[slot];
        l.rect = IRect::new(w.x as i32, w.y as i32, w.width as i32, w.height as i32);
        // Compositor offsets are relative to frame 2 (its arena slice).
        l.surface = (w.y - SURFACE_TOP) * WIDTH + w.x;
        l.visible = visible && w.y >= SURFACE_TOP && w.y + w.height <= SURFACE_TOP + SURFACE_ROWS;
        // A maximized window has no visible rim to cast from.
        l.shadow = (layout.window_radius > 2).then_some(Shadow {
            tile: if active { TILE_ACTIVE } else { TILE_INACTIVE },
            size,
            extent: style.extent(),
            dx: style.dx,
            dy: style.dy,
            opacity: style.opacity,
        });
    }
}

pub fn window_visible() -> bool {
    // SAFETY: provider-only flag read.
    unsafe { (*(&raw const STATE)).compositor.layers[0].visible }
}

/// Rebuild the menu-bar and Dock materials when the theme changes.
///
/// # Safety
/// Provider thread only, after `init`.
#[inline(never)]
pub unsafe fn backdrops(theme: &Theme, layout: &Layout, key: u64) {
    unsafe {
        let s = &mut *(&raw mut STATE);
        if s.backdrop_key == key {
            return;
        }
        s.backdrop_key = key;
        let a = arena(s.base);
        let p = &theme.palette;
        // AQ08: the Aqua Dock shelf is a fixed band (its width follows
        // magnification), so the material covers the full-width band.
        let dock = if crate::layout::aqua_shell() {
            Rect::new(0, crate::dock_view::SHELF_Y, WIDTH, crate::dock_view::SHELF_HEIGHT)
        } else {
            layout.dock(crate::desktop_style::dock_actions(theme).count())
        };
        let dock_rows = dock.height.min(DOCK_MAX / WIDTH);
        let scratch = a.as_mut_ptr().add(f2(SCRATCH));
        let scratch = core::slice::from_raw_parts_mut(scratch, WIDTH);
        for (off, rect, material) in [
            (MENU_CACHE, Rect::new(0, 0, WIDTH, MENU_ROWS),
             Material { blur: 8, saturation: 470, tint: p.menu, tint_alpha: 175 }),
            (f2(DOCK_CACHE), Rect::new(dock.x, dock.y, dock.width, dock_rows),
             Material { blur: 10, saturation: 470, tint: p.dock.colour, tint_alpha: p.dock.alpha.max(150) }),
        ] {
            let buf = &mut a[off..off + rect.width * rect.height];
            for y in 0..rect.height {
                for x in 0..rect.width {
                    buf[y * rect.width + x] = theme.wallpaper.at(rect.x + x, rect.y + y);
                }
            }
            vibrancy::build(buf, rect.width, rect.height, rect.width, &material, scratch);
        }
        let b = &mut *(&raw mut canvas::BACKDROP);
        b.base = s.base;
        b.regions[0] = (0, 0, WIDTH, MENU_ROWS, MENU_CACHE);
        b.regions[1] = (dock.x, dock.y, dock.width, dock_rows, f2(DOCK_CACHE));
        b.count = 2;
        b.enabled = true;
    }
}

/// Painter target for both aqua buffers (screen coordinates): the strip
/// buffer (desktop layer + overlays) or the app window surface.
///
/// One type on purpose: every painter is generic over `Pixels`, so two
/// target types monomorphized every app painter twice and pushed the
/// console ELF past its 200-slot staging band (`console staging exceeds
/// its band`, U45 validate) once AQ01-04 and AQ05-06 were merged.
pub struct AquaPixels {
    pub area: Rect,
    surface: bool,
}
impl AquaPixels {
    /// The strip buffer for damage band `area`.
    pub const fn strip(area: Rect) -> Self {
        Self { area, surface: false }
    }
    /// The window surface, clipped to `clip`.
    pub const fn surface(clip: Rect) -> Self {
        Self { area: clip, surface: true }
    }
}
impl Pixels for AquaPixels {
    fn pixel(&mut self, x: usize, y: usize, colour: u32) {
        let (l, t, r, b) = self.bounds();
        if x < l || x >= r || y < t || y >= b {
            return;
        }
        // SAFETY: the strip lives in the mapped tail of frame 1; frame 2
        // holds SURFACE_ROWS full-width rows.
        unsafe {
            let base = (*(&raw const STATE)).base as *mut u32;
            if self.surface {
                if y < SURFACE_TOP || y >= SURFACE_TOP + SURFACE_ROWS {
                    return;
                }
                *base.add(f2((y - SURFACE_TOP) * WIDTH + x)) = colour;
            } else {
                *base.add(STRIP + (y - self.area.y) * WIDTH + x) = colour;
            }
        }
    }
    fn bounds(&self) -> (usize, usize, usize, usize) {
        (self.area.x, self.area.y, self.area.x + self.area.width, self.area.y + self.area.height)
    }
}

pub fn intersect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    Rect::new(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))
}

/// Compose the window layer (shadow + AA corners) over the desktop layer in
/// the strip buffer.
///
/// # Safety
/// Provider thread only, after `init`.
#[inline(never)]
pub unsafe fn compose(area: Rect) {
    unsafe {
        let s = &mut *(&raw mut STATE);
        // Disjoint views: the strip (frame-1 tail) and frame 2.
        let dst = core::slice::from_raw_parts_mut((s.base as *mut u32).add(STRIP + area.x), WIDTH * STRIP_ROWS - area.x);
        let strip = IRect::new(area.x as i32, area.y as i32, area.width as i32, area.height as i32);
        let arena_ro = core::slice::from_raw_parts((s.base as *const u32).add(FRAME_PIXELS), FRAME_PIXELS);
        s.compositor.compose(arena_ro, dst, WIDTH, strip);
        s.strips += 1;
    }
}

/// Store the composed strip to the visible raster.
///
/// # Safety
/// Provider thread only; `fb` is the visible raster (frame 1).
#[inline(never)]
pub unsafe fn present(area: Rect, fb: *mut u32) {
    unsafe {
        let base = (*(&raw const STATE)).base as *const u32;
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                let v = *base.add(STRIP + (y - area.y) * WIDTH + x);
                fb.add(y * WIDTH + x).write_volatile(v);
            }
        }
    }
}
