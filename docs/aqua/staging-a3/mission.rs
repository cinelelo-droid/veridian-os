//! AQ11 — Mission Control model: grid layout of window thumbnails, hover and
//! click hit-testing, the animated open/close transition (AQ10 engine), the
//! blurred and dimmed wallpaper backdrop (low-resolution box-filtered copy,
//! bilinear upsampled) and box-filter downscaling of window surfaces into
//! thumbnail snapshots. Integer only, no heap; host-tested.
use crate::motion::{self, Curve, Quad, Rect, Track, UNIT};

pub const MAX_WINDOWS: usize = 6;
/// Backdrop resolution (1/8 of 800×600).
pub const BW: usize = 100;
pub const BH: usize = 75;
pub const BACKDROP_PIXELS: usize = BW * BH;
pub const LABEL_H: i32 = 22;
pub const OPEN_MS: u32 = 340;
pub const CLOSE_MS: u32 = 260;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// Caller identity (app id).
    pub id: u8,
    /// Where the window sits on the desktop (the transition starts here).
    pub home: Rect,
    /// Sampled live from the compositor surface, or a snapshot thumbnail.
    pub live: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Closed,
    Opening,
    Open,
    Closing,
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    pub phase: Phase,
    pub windows: [Option<Window>; MAX_WINDOWS],
    pub count: usize,
    pub cells: [Rect; MAX_WINDOWS],
    pub hover: Option<usize>,
    pub chosen: Option<usize>,
    pub progress: Track,
    pub dim: Track,
}

/// Fit `w×h` inside `cell` keeping the aspect ratio, centred.
pub fn fit(w: i32, h: i32, cell: Rect) -> Rect {
    let (cw, ch) = (cell.width().max(1), cell.height().max(1));
    let (w, h) = (w.max(1), h.max(1));
    let s = ((i64::from(cw) << 16) / i64::from(w)).min((i64::from(ch) << 16) / i64::from(h));
    let tw = ((i64::from(w) * s) >> 16) as i32;
    let th = ((i64::from(h) * s) >> 16) as i32;
    Rect::new(cell.x0 + (cw - tw) / 2, cell.y0 + (ch - th) / 2, tw, th)
}

/// Column count maximising thumbnail area for `n` windows of aspect wa:ha.
pub fn columns(n: usize, area: Rect, wa: i32, ha: i32) -> usize {
    if n <= 1 {
        return 1;
    }
    let mut best = (0i64, 1usize);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let cw = area.width() / cols as i32;
        let ch = area.height() / rows as i32 - LABEL_H;
        if cw <= 0 || ch <= 0 {
            continue;
        }
        let t = fit(wa, ha, Rect::new(0, 0, cw, ch));
        let size = i64::from(t.width()) * i64::from(t.height());
        if size > best.0 {
            best = (size, cols);
        }
    }
    best.1
}

/// Lay out windows in a grid over `area` with `gap` px between cells and a
/// label strip under each thumbnail; last row centred like macOS.
pub fn grid(homes: &[Rect], area: Rect, gap: i32, out: &mut [Rect]) {
    let n = homes.len().min(out.len());
    if n == 0 {
        return;
    }
    let (mut wa, mut ha) = (0i64, 0i64);
    for h in &homes[..n] {
        wa += i64::from(h.width());
        ha += i64::from(h.height());
    }
    let cols = columns(n, area, (wa / n as i64) as i32, (ha / n as i64) as i32);
    let rows = n.div_ceil(cols);
    let cw = (area.width() - gap * (cols as i32 - 1)) / cols as i32;
    let ch = (area.height() - gap * (rows as i32 - 1)) / rows as i32;
    for (i, home) in homes[..n].iter().enumerate() {
        let (r, c) = (i / cols, i % cols);
        let in_row = if r + 1 == rows { n - r * cols } else { cols };
        let row_w = in_row as i32 * cw + (in_row as i32 - 1) * gap;
        let x = area.x0 + (area.width() - row_w) / 2 + c as i32 * (cw + gap);
        let y = area.y0 + r as i32 * (ch + gap);
        let cell = Rect::new(x, y, cw, ch - LABEL_H);
        let mut t = fit(home.width(), home.height(), cell);
        // Never larger than 85 % of the real window.
        let cap = home.scaled(UNIT * 85 / 100);
        if t.width() > cap.width() {
            t = fit(home.width(), home.height(), Rect::new(cell.x0 + (cell.width() - cap.width()) / 2, cell.y0 + (cell.height() - cap.height()) / 2, cap.width(), cap.height()));
        }
        out[i] = t;
    }
}

const IDLE: Track = Track { from: 0, to: 0, start: 0, delay: 0, duration: 0, curve: Curve::Linear };

impl Mission {
    pub const fn new() -> Self {
        Self {
            phase: Phase::Closed,
            windows: [None; MAX_WINDOWS],
            count: 0,
            cells: [Rect { x0: 0, y0: 0, x1: 0, y1: 0 }; MAX_WINDOWS],
            hover: None,
            chosen: None,
            progress: IDLE,
            dim: IDLE,
        }
    }

    pub fn is_shown(&self) -> bool {
        self.phase != Phase::Closed
    }

    fn dim_now(&self, now: u64) -> i32 {
        if self.phase == Phase::Closed { 0 } else { self.dim.value(now).clamp(0, 255) }
    }

    /// Open over `area` (screen minus menu bar and Dock).
    pub fn open(&mut self, windows: &[Window], area: Rect, now: u64) {
        self.count = windows.len().min(MAX_WINDOWS);
        let mut homes = [Rect::default(); MAX_WINDOWS];
        for i in 0..MAX_WINDOWS {
            self.windows[i] = if i < self.count { Some(windows[i]) } else { None };
            if let Some(w) = self.windows[i] {
                homes[i] = w.home;
            }
        }
        grid(&homes[..self.count], area, 28, &mut self.cells);
        let from = if self.phase == Phase::Closing { self.progress.value(now) } else { 0 };
        let dim_from = self.dim_now(now);
        self.progress = Track::new(from, UNIT, now, OPEN_MS, Curve::Spring(motion::SPRING_WINDOW));
        self.dim = Track::new(dim_from, 255, now, OPEN_MS, Curve::Bezier(motion::EASE_OUT));
        self.phase = Phase::Opening;
        self.hover = None;
        self.chosen = None;
    }

    /// Close, optionally choosing window `chosen` (it flies home on top).
    pub fn close(&mut self, chosen: Option<usize>, now: u64) {
        if !self.is_shown() {
            return;
        }
        self.chosen = chosen.filter(|&i| i < self.count);
        let from = self.progress.value(now).min(UNIT);
        let dim_from = self.dim_now(now);
        self.progress = Track::new(from, 0, now, CLOSE_MS, Curve::Bezier(motion::EASE_IN_OUT));
        self.dim = Track::new(dim_from, 0, now, CLOSE_MS, Curve::Bezier(motion::EASE_IN));
        self.phase = Phase::Closing;
    }

    /// Advance phases; true while still moving.
    pub fn tick(&mut self, now: u64) -> bool {
        match self.phase {
            Phase::Opening if self.progress.done(now) && self.dim.done(now) => {
                self.phase = Phase::Open;
                false
            }
            Phase::Closing if self.progress.done(now) && self.dim.done(now) => {
                self.phase = Phase::Closed;
                false
            }
            Phase::Opening | Phase::Closing => true,
            _ => false,
        }
    }

    /// Where window `i` is drawn at `now` (home ↔ grid cell).
    pub fn quad(&self, i: usize, now: u64) -> Quad {
        let Some(w) = self.windows[i] else { return Quad::from_rect(Rect::default()) };
        let t = match self.phase {
            Phase::Closed => 0,
            Phase::Open => UNIT,
            _ => self.progress.value(now),
        };
        if w.live || self.chosen == Some(i) {
            Quad::from_rect(motion::mix_rect(w.home, self.cells[i], t))
        } else {
            let small = self.cells[i].scaled(UNIT * 85 / 100);
            Quad::from_rect(motion::mix_rect(small, self.cells[i], t.clamp(0, UNIT * 11 / 10)))
        }
    }

    pub fn alpha(&self, i: usize, now: u64) -> u8 {
        match self.windows[i] {
            Some(w) if w.live || self.chosen == Some(i) => 255,
            Some(_) => self.dim_now(now) as u8,
            None => 0,
        }
    }

    /// Backdrop dim/blur mix 0..255.
    pub fn veil(&self, now: u64) -> u8 {
        self.dim_now(now) as u8
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        if !matches!(self.phase, Phase::Open | Phase::Opening) {
            return None;
        }
        (0..self.count).find(|&i| {
            let c = self.cells[i];
            x >= c.x0 - 4 && x < c.x1 + 4 && y >= c.y0 - 4 && y < c.y1 + LABEL_H
        })
    }

    /// Pointer moved: (previous, new) hover when it changed.
    pub fn pointer(&mut self, x: i32, y: i32) -> Option<(Option<usize>, Option<usize>)> {
        let h = self.hit(x, y);
        if h == self.hover {
            return None;
        }
        let old = self.hover;
        self.hover = h;
        Some((old, h))
    }

    /// Keyboard: move the hover through the grid, wrapping.
    pub fn step(&mut self, delta: i32) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        let cur = self.hover.map_or(-1, |h| h as i32);
        self.hover = Some((cur + delta).rem_euclid(self.count as i32) as usize);
        self.hover
    }
}

impl Default for Mission {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------- backdrop

/// Low-res blurred wallpaper: each pixel is the mean of 16 taps of an 8×8
/// block of `at(x, y)`, then three radius-2 box passes (≈ gaussian σ≈16 px
/// at screen scale).
pub fn build_backdrop(at: &mut dyn FnMut(usize, usize) -> u32, out: &mut [u32], scratch: &mut [u32]) {
    for by in 0..BH {
        for bx in 0..BW {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let c = at(bx * 8 + sx * 2 + 1, by * 8 + sy * 2 + 1);
                    r += (c >> 16) & 255;
                    g += (c >> 8) & 255;
                    b += c & 255;
                }
            }
            out[by * BW + bx] = ((r / 16) << 16) | ((g / 16) << 8) | (b / 16);
        }
    }
    for _ in 0..3 {
        for y in 0..BH {
            blur_line(&mut out[y * BW..], 1, BW, 2, scratch);
        }
        for x in 0..BW {
            blur_line(&mut out[x..], BW, BH, 2, scratch);
        }
    }
}

/// Box blur of one RGB line with edge-extended borders.
fn blur_line(line: &mut [u32], step: usize, n: usize, r: usize, scratch: &mut [u32]) {
    let w = (2 * r + 1) as u32;
    for i in 0..n {
        let (mut rr, mut gg, mut bb) = (0u32, 0u32, 0u32);
        for k in 0..2 * r + 1 {
            let j = (i + k).saturating_sub(r).min(n - 1);
            let c = line[j * step];
            rr += (c >> 16) & 255;
            gg += (c >> 8) & 255;
            bb += c & 255;
        }
        scratch[i] = ((rr / w) << 16) | ((gg / w) << 8) | (bb / w);
    }
    for i in 0..n {
        line[i * step] = scratch[i];
    }
}

/// Bilinear sample of the backdrop at screen pixel (x, y).
#[inline(always)]
pub fn backdrop_at(buf: &[u32], x: usize, y: usize) -> u32 {
    // Low-res pixel centres sit at 8k + 4 → (x - 3.5) / 8 in 24.8.
    let fx = (x as i32 * 32 - 112).clamp(0, (BW as i32 - 1) * 256);
    let fy = (y as i32 * 32 - 112).clamp(0, (BH as i32 - 1) * 256);
    let (x0, y0) = ((fx >> 8) as usize, (fy >> 8) as usize);
    let (x1, y1) = ((x0 + 1).min(BW - 1), (y0 + 1).min(BH - 1));
    let (ax, ay) = ((fx & 255) as u32, (fy & 255) as u32);
    let mix = |a: u32, b: u32, t: u32| -> u32 {
        let mut o = 0;
        for s in [16, 8, 0] {
            let ca = (a >> s) & 255;
            let cb = (b >> s) & 255;
            o |= ((ca * (256 - t) + cb * t + 128) >> 8) << s;
        }
        o
    };
    let top = mix(buf[y0 * BW + x0], buf[y0 * BW + x1], ax);
    let bot = mix(buf[y1 * BW + x0], buf[y1 * BW + x1], ax);
    mix(top, bot, ay)
}

/// Desktop colour veiled toward the blurred backdrop darkened to 62 %.
#[inline(always)]
pub fn veil(desktop: u32, blurred: u32, veil: u8) -> u32 {
    let v = u32::from(veil);
    let mut o = 0;
    for s in [16, 8, 0] {
        let d = (desktop >> s) & 255;
        let b = ((blurred >> s) & 255) * 158 / 255;
        o |= ((d * (255 - v) + b * v + 127) / 255) << s;
    }
    o
}

// ------------------------------------------------------------- snapshots

/// Exact box-mean downscale of a `sw×sh` surface (stride `sstride`) into a
/// `dw×dh` thumbnail (stride `dw`).
pub fn downscale(src: &[u32], sw: usize, sh: usize, sstride: usize, dst: &mut [u32], dw: usize, dh: usize) {
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return;
    }
    for ty in 0..dh {
        let y0 = ty * sh / dh;
        let y1 = ((ty + 1) * sh / dh).max(y0 + 1).min(sh);
        for tx in 0..dw {
            let x0 = tx * sw / dw;
            let x1 = ((tx + 1) * sw / dw).max(x0 + 1).min(sw);
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for y in y0..y1 {
                for x in x0..x1 {
                    let c = src[y * sstride + x];
                    r += (c >> 16) & 255;
                    g += (c >> 8) & 255;
                    b += c & 255;
                    n += 1;
                }
            }
            let h = n / 2;
            dst[ty * dw + tx] = (((r + h) / n) << 16) | (((g + h) / n) << 8) | ((b + h) / n);
        }
    }
}

/// Anti-aliased rounded ring (hover highlight) just outside `r`: coverage of
/// pixel (x, y) with 4×4 supersampling.
pub fn ring_coverage(r: Rect, radius: i32, width: i32, x: i32, y: i32) -> u8 {
    let mut hits = 0u32;
    for sy in 0..4 {
        for sx in 0..4 {
            let px = x * 8 + sx * 2 + 1;
            let py = y * 8 + sy * 2 + 1;
            let outer = inside_rounded(r.x0 * 8 - width * 8, r.y0 * 8 - width * 8, r.x1 * 8 + width * 8, r.y1 * 8 + width * 8, (radius + width) * 8, px, py);
            let inner = inside_rounded(r.x0 * 8, r.y0 * 8, r.x1 * 8, r.y1 * 8, radius * 8, px, py);
            if outer && !inner {
                hits += 1;
            }
        }
    }
    (hits * 255 / 16) as u8
}

fn inside_rounded(x0: i32, y0: i32, x1: i32, y1: i32, rad: i32, px: i32, py: i32) -> bool {
    if px < x0 || px >= x1 || py < y0 || py >= y1 {
        return false;
    }
    let cx = if px < x0 + rad { x0 + rad } else if px >= x1 - rad { x1 - rad } else { return true };
    let cy = if py < y0 + rad { y0 + rad } else if py >= y1 - rad { y1 - rad } else { return true };
    let (dx, dy) = (i64::from(px - cx), i64::from(py - cy));
    dx * dx + dy * dy <= i64::from(rad) * i64::from(rad)
}
