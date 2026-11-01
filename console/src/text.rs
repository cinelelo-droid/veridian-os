//! AQ05: proportional anti-aliased UI text.
//!
//! Inter (SIL OFL 1.1, Latin-1 subset, see console/assets/INTER-LICENSE.txt)
//! is parsed by `ttf`, rasterized by `text_raster` with 1/4 px subpixel
//! positioning and kept in a bounded glyph cache. This module offers text
//! measurement, kerning, UTF-8 decoding (invalid bytes fall back to Latin-1),
//! alignment, ellipsis and line wrapping. The terminal keeps its monospace
//! bitmap atlas (`fonts::MONO`).
//!
//! All state is in one static guarded by an atomic flag; a re-entrant or
//! concurrent caller draws nothing instead of racing (the compositor is the
//! only painter).

use crate::canvas::{Paint, Pixels, blend};
use crate::layout::{HEIGHT, WIDTH};
use crate::text_raster::{Placement, Raster, UNIT};
use crate::ttf::Face;
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

pub static INTER_REGULAR: &[u8] = include_bytes!("../assets/inter-regular-latin1.ttf");
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/inter-semibold-latin1.ttf");

/// Whether `fonts::UI` labels route through this module. On in the console
/// binary. The inherited Track U host gates pin exact VUI1 atlas pixels, so
/// test builds start with it off; AQ05 tests switch it on explicitly.
static UI_PROPORTIONAL: AtomicBool = AtomicBool::new(!cfg!(test));

pub fn ui_proportional() -> bool {
    UI_PROPORTIONAL.load(Ordering::Relaxed)
}

pub fn set_ui_proportional(on: bool) {
    UI_PROPORTIONAL.store(on, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular = 0,
    Semibold = 1,
    /// Semibold face plus a 0.35 px horizontal coverage smear.
    Bold = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub weight: Weight,
    /// Pixels per em in 1/64 px.
    pub size64: u16,
}

impl Style {
    pub const fn new(weight: Weight, px: u16) -> Self {
        Self {
            weight,
            size64: px * 64,
        }
    }
}

/// System UI text (menus, labels, buttons).
pub const BODY: Style = Style::new(Weight::Regular, 13);
/// Window titles, menu bar app name, emphasised labels.
pub const EMPHASIS: Style = Style::new(Weight::Semibold, 13);
/// Dock and icon captions.
pub const CAPTION: Style = Style::new(Weight::Regular, 11);
pub const HEADLINE: Style = Style::new(Weight::Semibold, 17);
pub const LARGE_TITLE: Style = Style::new(Weight::Bold, 26);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub fn face(weight: Weight) -> Option<Face> {
    Face::parse(match weight {
        Weight::Regular => INTER_REGULAR,
        Weight::Semibold | Weight::Bold => INTER_SEMIBOLD,
    })
}

fn embolden(weight: Weight) -> i32 {
    if weight == Weight::Bold { 90 } else { 0 }
}

/// Decodes one UTF-8 scalar at `at`. Malformed input yields the byte as a
/// Latin-1 code point so legacy single-byte text still renders.
pub fn decode(bytes: &[u8], at: usize) -> (u32, usize) {
    let Some(&first) = bytes.get(at) else {
        return (0, 1);
    };
    let (len, init) = match first {
        0x00..=0x7f => return (u32::from(first), 1),
        0xc2..=0xdf => (2, u32::from(first & 0x1f)),
        0xe0..=0xef => (3, u32::from(first & 0x0f)),
        0xf0..=0xf4 => (4, u32::from(first & 0x07)),
        _ => return (u32::from(first), 1),
    };
    let mut value = init;
    for index in 1..len {
        match bytes.get(at + index) {
            Some(&byte) if byte & 0xc0 == 0x80 => value = (value << 6) | u32::from(byte & 0x3f),
            _ => return (u32::from(first), 1),
        }
    }
    let minimum = [0, 0, 0x80, 0x800, 0x10000][len];
    if value < minimum || (0xd800..0xe000).contains(&value) || value > 0x10ffff {
        return (u32::from(first), 1);
    }
    (value, len)
}

/// Iterator of (byte offset, code point).
pub struct Chars<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Iterator for Chars<'_> {
    type Item = (usize, u32);
    fn next(&mut self) -> Option<(usize, u32)> {
        if self.at >= self.bytes.len() {
            return None;
        }
        let start = self.at;
        let (code, len) = decode(self.bytes, start);
        self.at += len;
        Some((start, code))
    }
}

pub fn chars(bytes: &[u8]) -> Chars<'_> {
    Chars { bytes, at: 0 }
}

/// Font metrics for a style, in 1/256 px.
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    pub ascent: i32,
    pub descent: i32,
    pub line_height: i32,
}

fn scaled(face: &Face, units: i32, size64: u16) -> i32 {
    let value = i64::from(units) * i64::from(size64) * 4;
    let em = i64::from(face.units_per_em);
    (if value >= 0 { (value + em / 2) / em } else { (value - em / 2) / em }) as i32
}

pub fn metrics(style: Style) -> Metrics {
    let Some(face) = face(style.weight) else {
        return Metrics {
            ascent: 0,
            descent: 0,
            line_height: 0,
        };
    };
    let ascent = scaled(&face, i32::from(face.ascender), style.size64);
    let descent = -scaled(&face, i32::from(face.descender), style.size64);
    Metrics {
        ascent,
        descent,
        line_height: ascent + descent + scaled(&face, i32::from(face.line_gap), style.size64),
    }
}

/// Distance from a label's top edge to its baseline, in whole pixels. UI
/// labels are positioned by their top edge like the VUI1 atlases they replace;
/// the baseline sits at 15/16 em so caps keep the old optical position.
pub fn baseline_offset(style: Style) -> usize {
    (usize::from(style.size64) * 15 / 16).div_ceil(64)
}

/// Line advance for stacked labels and wrapped text, in whole pixels.
pub fn line_height(style: Style) -> usize {
    (metrics(style).line_height.max(0) as usize).div_ceil(UNIT as usize)
}

/// Shapes `text` left to right: yields (byte offset, glyph, pen x in 1/256 px
/// before the glyph) and returns the total advance.
fn shape(face: &Face, style: Style, text: &[u8], mut visit: impl FnMut(usize, u16, i32) -> bool) -> i32 {
    let mut pen = 0i32;
    let mut previous: Option<u16> = None;
    for (offset, code) in chars(text) {
        let code = match code {
            0x09 => 0x20,
            0x00..=0x1f | 0x7f..=0x9f => continue,
            other => other,
        };
        let mut glyph = face.glyph_index(code);
        if glyph == 0 && code != 0x20 {
            glyph = face.glyph_index(u32::from('?'));
        }
        if let Some(left) = previous {
            pen += scaled(face, face.kerning(left, glyph), style.size64);
        }
        if !visit(offset, glyph, pen) {
            return pen;
        }
        pen += scaled(face, i32::from(face.advance(glyph)), style.size64);
        previous = Some(glyph);
    }
    pen
}

/// Advance width in 1/256 px.
pub fn measure_fine(style: Style, text: &[u8]) -> i32 {
    match face(style.weight) {
        Some(face) => shape(&face, style, text, |_, _, _| true) + if style.weight == Weight::Bold { 90 } else { 0 },
        None => 0,
    }
}

/// Advance width rounded up to whole pixels.
pub fn measure(style: Style, text: &[u8]) -> usize {
    (measure_fine(style, text).max(0) as usize).div_ceil(UNIT as usize)
}

/// Longest prefix (in bytes, on a character boundary) whose advance fits in
/// `width` px.
pub fn fit(style: Style, text: &[u8], width: usize) -> usize {
    let Some(face) = face(style.weight) else {
        return 0;
    };
    let limit = width as i32 * UNIT;
    let limit = limit - embolden(style.weight);
    let mut end = 0usize;
    let mut stopped = false;
    shape(&face, style, text, |offset, glyph, pen| {
        let last = pen + scaled(&face, i32::from(face.advance(glyph)), style.size64);
        if pen > limit || last > limit {
            // `shape` returns the pen before the rejected glyph, so the
            // caller must not treat that partial advance as "fits".
            stopped = true;
            return false;
        }
        end = offset + decode(text, offset).1;
        true
    });
    if stopped { end } else { text.len() }
}

const ELLIPSIS: &[u8] = "\u{2026}".as_bytes();

/// Writes `text`, truncated with an ellipsis when it exceeds `width`, into
/// `out` and returns the used length. `out` should hold `text.len() + 3`.
pub fn ellipsize<'a>(style: Style, text: &[u8], width: usize, out: &'a mut [u8]) -> &'a [u8] {
    if measure(style, text) <= width {
        let len = text.len().min(out.len());
        out[..len].copy_from_slice(&text[..len]);
        return &out[..len];
    }
    let room = width.saturating_sub(measure(style, ELLIPSIS));
    let mut keep = fit(style, text, room).min(out.len().saturating_sub(ELLIPSIS.len()));
    while keep > 0 && text[keep - 1] == b' ' {
        keep -= 1;
    }
    loop {
        out[..keep].copy_from_slice(&text[..keep]);
        out[keep..keep + ELLIPSIS.len()].copy_from_slice(ELLIPSIS);
        // Kerning against the ellipsis and pixel rounding can overshoot by a
        // pixel; drop characters until the whole run fits.
        if keep == 0 || measure(style, &out[..keep + ELLIPSIS.len()]) <= width {
            return &out[..keep + ELLIPSIS.len()];
        }
        keep -= 1;
        while keep > 0 && (text[keep] & 0xc0 == 0x80 || text[keep - 1] == b' ') {
            keep -= 1;
        }
    }
}

/// Greedy word wrap. Calls `line(start, end)` for each line's byte range
/// (trailing spaces excluded); words wider than `width` are broken between
/// characters. Explicit `\n` starts a new line. Returns the line count.
pub fn wrap(style: Style, text: &[u8], width: usize, mut line: impl FnMut(usize, usize)) -> usize {
    let mut count = 0usize;
    let mut start = 0usize;
    while start <= text.len() {
        let paragraph_end = text[start..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(text.len(), |p| start + p);
        let mut at = start;
        loop {
            let rest = &text[at..paragraph_end];
            if measure(style, rest) <= width {
                line(at, trim_end(text, at, paragraph_end));
                count += 1;
                break;
            }
            let fits = fit(style, rest, width).max(decode(rest, 0).1.min(rest.len()));
            let mut cut = rest[..fits].iter().rposition(|&b| b == b' ').map_or(fits, |p| p + 1);
            if cut == 0 {
                cut = fits;
            }
            line(at, trim_end(text, at, at + cut));
            count += 1;
            at += cut;
            while at < paragraph_end && text[at] == b' ' {
                at += 1;
            }
            if at >= paragraph_end {
                break;
            }
        }
        if paragraph_end >= text.len() {
            break;
        }
        start = paragraph_end + 1;
    }
    count
}

fn trim_end(text: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && text[end - 1] == b' ' {
        end -= 1;
    }
    end
}

// ---------------------------------------------------------------- cache --

/// Glyph cache size when the store lives in the aqua RAM arena (see
/// `adopt_store`).
pub const SLOTS: usize = 384;
pub const ARENA: usize = 40 * 1024;
/// Static fallback store for no-arena mode. Host builds keep the full size
/// so the AQ05 gates see the same cache; the console binary keeps a small
/// one (the console ELF staging band is 200 pages, U45 validate).
const FALLBACK_SLOTS: usize = if cfg!(test) { SLOTS } else { 32 };
const FALLBACK_ARENA: usize = if cfg!(test) { ARENA } else { 2 * 1024 };
const PHASES: i32 = 4;

/// Bytes `adopt_store` needs: entries, then the coverage arena.
pub const STORE_BYTES: usize = SLOTS * core::mem::size_of::<Entry>() + ARENA;

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    place: Placement,
    offset: u32,
}

const EMPTY: Entry = Entry {
    key: 0,
    place: Placement {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
    },
    offset: 0,
};

struct Cache {
    /// Arena-backed store (entries then coverage bytes) or null for the
    /// static fallback below.
    store: *mut u8,
    fallback_entries: [Entry; FALLBACK_SLOTS],
    used: usize,
    fallback_arena: [u8; FALLBACK_ARENA],
    arena_used: usize,
    raster: Raster,
    flushes: u32,
    rasterized: u32,
}

struct Shared {
    busy: AtomicBool,
    cache: UnsafeCell<Cache>,
}

// SAFETY: `busy` serialises every access to `cache` (including `store`).
unsafe impl Sync for Shared {}

/// Moves the glyph cache store (entries + coverage arena) to `store`, which
/// must hold `STORE_BYTES` bytes, 8-byte aligned, for the rest of the
/// process. The cache is flushed. False (nothing changed) when busy.
///
/// # Safety
/// `store` must stay mapped, writable and unaliased forever.
pub unsafe fn adopt_store(store: *mut u8) -> bool {
    if store.is_null() || store as usize % core::mem::align_of::<Entry>() != 0 {
        return false;
    }
    with_cache(|cache| {
        cache.store = store;
        cache.flush();
    })
    .is_some()
}

/// Whether the glyph cache uses an adopted (arena) store.
pub fn store_adopted() -> bool {
    with_cache(|cache| !cache.store.is_null()).unwrap_or(false)
}

static SHARED: Shared = Shared {
    busy: AtomicBool::new(false),
    cache: UnsafeCell::new(Cache {
        store: core::ptr::null_mut(),
        fallback_entries: [EMPTY; FALLBACK_SLOTS],
        used: 0,
        fallback_arena: [0; FALLBACK_ARENA],
        arena_used: 0,
        raster: Raster::new(),
        flushes: 0,
        rasterized: 0,
    }),
};

fn with_cache<R>(work: impl FnOnce(&mut Cache) -> R) -> Option<R> {
    if SHARED
        .busy
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return None;
    }
    // SAFETY: the flag above grants exclusive access until it is released.
    let result = work(unsafe { &mut *SHARED.cache.get() });
    SHARED.busy.store(false, Ordering::Release);
    Some(result)
}

/// Lends the shared rasterizer (flattened lines + band accumulators) to the
/// AQ06 icon filler so icons add no second copy of that working memory.
/// `None` while text is being drawn.
pub fn with_raster<R>(work: impl FnOnce(&mut Raster) -> R) -> Option<R> {
    with_cache(|cache| work(&mut cache.raster))
}

/// (glyphs rasterized, cache flushes, live entries, arena bytes) for tests
/// and serial reports.
pub fn cache_stats() -> (u32, u32, usize, usize) {
    with_cache(|cache| (cache.rasterized, cache.flushes, cache.used, cache.arena_used)).unwrap_or((0, 0, 0, 0))
}

fn key(weight: Weight, glyph: u16, size64: u16, phase: i32) -> u64 {
    1 | (u64::from(weight as u8) << 1)
        | ((phase as u64 & 0xff) << 8)
        | (u64::from(glyph) << 16)
        | (u64::from(size64) << 32)
}

impl Cache {
    fn slots(&self) -> usize {
        if self.store.is_null() { FALLBACK_SLOTS } else { SLOTS }
    }

    fn capacity(&self) -> usize {
        if self.store.is_null() { FALLBACK_ARENA } else { ARENA }
    }

    fn entries(&mut self) -> &mut [Entry] {
        if self.store.is_null() {
            &mut self.fallback_entries
        } else {
            // SAFETY: `adopt_store` contract: SLOTS aligned entries.
            unsafe { core::slice::from_raw_parts_mut(self.store as *mut Entry, SLOTS) }
        }
    }

    fn arena(&self) -> &[u8] {
        if self.store.is_null() {
            &self.fallback_arena
        } else {
            // SAFETY: `adopt_store` contract: ARENA bytes follow the entries.
            unsafe { core::slice::from_raw_parts(self.store.add(SLOTS * core::mem::size_of::<Entry>()), ARENA) }
        }
    }

    /// Coverage arena and rasterizer, borrowed together.
    fn arena_raster(&mut self) -> (&mut [u8], &mut Raster) {
        if self.store.is_null() {
            (&mut self.fallback_arena, &mut self.raster)
        } else {
            // SAFETY: as `arena`; disjoint from `raster`.
            let arena = unsafe {
                core::slice::from_raw_parts_mut(self.store.add(SLOTS * core::mem::size_of::<Entry>()), ARENA)
            };
            (arena, &mut self.raster)
        }
    }

    fn flush(&mut self) {
        self.entries().fill(EMPTY);
        self.used = 0;
        self.arena_used = 0;
        self.flushes = self.flushes.wrapping_add(1);
    }

    /// Finds or rasterizes a glyph; returns its entry.
    fn glyph(&mut self, face: &Face, weight: Weight, glyph: u16, size64: u16, phase: i32) -> Entry {
        let wanted = key(weight, glyph, size64, phase);
        let slots = self.slots();
        let mut slot = (wanted.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as usize % slots;
        loop {
            let entry = self.entries()[slot];
            if entry.key == wanted {
                return entry;
            }
            if entry.key == 0 {
                break;
            }
            slot = (slot + 1) % slots;
        }
        let ppem64 = i32::from(size64);
        let bold = embolden(weight);
        let need = crate::text_raster::placement(face, glyph, ppem64, phase, bold)
            .map_or(0, |p| p.width * p.height);
        if self.used * 4 >= slots * 3 || self.arena_used + need > self.capacity() {
            if self.used == 0 {
                // Larger than the whole (fallback) arena: draw nothing.
                return Entry { key: wanted, ..EMPTY };
            }
            self.flush();
            return self.glyph(face, weight, glyph, size64, phase);
        }
        let start = self.arena_used;
        let place = if need == 0 {
            None
        } else {
            let (arena, raster) = self.arena_raster();
            raster.rasterize(face, glyph, ppem64, phase, bold, &mut arena[start..start + need])
        };
        self.rasterized = self.rasterized.wrapping_add(1);
        let entry = Entry {
            key: wanted,
            place: place.unwrap_or(EMPTY.place),
            offset: start as u32,
        };
        if let Some(place) = place {
            self.arena_used += place.width * place.height;
        }
        self.entries()[slot] = entry;
        self.used += 1;
        entry
    }
}

/// Draws `text` with its top edge at `y` (see `baseline_offset`) starting at
/// pen position `x`. Coverage is blended over `behind`. Returns the advance in
/// whole pixels.
pub fn draw(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    text: &[u8],
    style: Style,
    colour: u32,
    behind: Paint,
) -> usize {
    draw_fine(pixels, x as i32 * UNIT, y + baseline_offset(style), text, style, colour, behind)
}

/// Draws with the pen at `x256` (1/256 px) and the baseline at `baseline`.
#[inline(never)]
pub fn draw_fine(
    pixels: &mut dyn Pixels,
    x256: i32,
    baseline: usize,
    text: &[u8],
    style: Style,
    colour: u32,
    behind: Paint,
) -> usize {
    let Some(face) = face(style.weight) else {
        return 0;
    };
    let (left, top, right, bottom) = pixels.bounds();
    let right = right.min(WIDTH) as i32;
    let bottom = bottom.min(HEIGHT) as i32;
    let left = left as i32;
    let top = top as i32;
    let advance = with_cache(|cache| {
        shape(&face, style, text, |_, glyph, pen| {
            let absolute = x256 + pen;
            let whole = absolute.div_euclid(UNIT);
            let phase = (absolute.rem_euclid(UNIT) * PHASES / UNIT) * (UNIT / PHASES);
            if whole > right {
                return false;
            }
            let entry = cache.glyph(&face, style.weight, glyph, style.size64, phase);
            let place = entry.place;
            if place.width == 0 {
                return true;
            }
            let ox = whole + place.left;
            let oy = baseline as i32 + place.top;
            let offset = entry.offset as usize;
            for gy in 0..place.height as i32 {
                let py = oy + gy;
                if py < top || py >= bottom {
                    continue;
                }
                let row = offset + gy as usize * place.width;
                for gx in 0..place.width as i32 {
                    let px = ox + gx;
                    if px < left || px >= right {
                        continue;
                    }
                    let coverage = cache.arena()[row + gx as usize];
                    if coverage != 0 {
                        let (px, py) = (px as usize, py as usize);
                        pixels.pixel(px, py, blend(colour, behind.at(px, py), coverage));
                    }
                }
            }
            true
        })
    })
    .unwrap_or(0);
    (advance.max(0) as usize).div_ceil(UNIT as usize)
}

/// Draws `text` inside a box of `width` px starting at `x`, aligned and
/// truncated with an ellipsis when needed. Returns the drawn width.
#[allow(clippy::too_many_arguments)]
pub fn draw_in(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    text: &[u8],
    style: Style,
    align: Align,
    colour: u32,
    behind: Paint,
) -> usize {
    let mut buffer = [0u8; 160];
    let shown = if text.len() + ELLIPSIS.len() <= buffer.len() {
        ellipsize(style, text, width, &mut buffer)
    } else {
        &text[..fit(style, text, width)]
    };
    let fine = measure_fine(style, shown);
    let room = width as i32 * UNIT;
    let start = match align {
        Align::Left => 0,
        // Centre on whole pixels so repeated draws stay stable.
        Align::Center => ((room - fine).max(0) / 2).div_euclid(UNIT) * UNIT,
        Align::Right => (room - fine).max(0),
    };
    draw_fine(
        pixels,
        x as i32 * UNIT + start,
        y + baseline_offset(style),
        shown,
        style,
        colour,
        behind,
    )
}

/// Draws wrapped text; returns the number of lines drawn (at most `max_lines`).
#[allow(clippy::too_many_arguments)]
pub fn draw_wrapped(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    width: usize,
    max_lines: usize,
    text: &[u8],
    style: Style,
    colour: u32,
    behind: Paint,
) -> usize {
    let height = line_height(style);
    let mut drawn = 0usize;
    wrap(style, text, width, |start, end| {
        if drawn < max_lines {
            draw(pixels, x, y + drawn * height, &text[start..end], style, colour, behind);
            drawn += 1;
        }
    });
    drawn
}
