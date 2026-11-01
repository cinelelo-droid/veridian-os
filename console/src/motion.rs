//! AQ10 — animation engine: timelines driven by the console's millisecond
//! clock, easing curves (cubic-bezier, critically/under-damped spring),
//! property tracks (position, scale, alpha) and the window transitions built
//! on them (open, close, minimise "genie-lite" into the Dock, restore, Dock
//! bounce). Integer only (no FPU, no heap), host-tested.
//!
//! Progress is Q16 (`UNIT` = 1.0). Animations are *time based*: a frame
//! samples every track at "now", so when TCG (or a slow paint) delays a frame
//! the animation skips ahead instead of slowing down, and it always ends on
//! its exact final value. `Pacer` spaces frames out and widens the interval
//! when frames are measured to cost more than the budget.

pub const UNIT: i32 = 1 << 16;

/// Pixel rectangle (exclusive right/bottom).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x0: x, y0: y, x1: x + w, y1: y + h }
    }
    pub const fn width(&self) -> i32 {
        self.x1 - self.x0
    }
    pub const fn height(&self) -> i32 {
        self.y1 - self.y0
    }
    pub fn union(self, o: Self) -> Self {
        if self.x0 >= self.x1 || self.y0 >= self.y1 {
            return o;
        }
        if o.x0 >= o.x1 || o.y0 >= o.y1 {
            return self;
        }
        Self { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    /// Rectangle scaled by `s` (Q16) about its centre.
    pub fn scaled(self, s: i32) -> Self {
        let cx2 = self.x0 + self.x1;
        let cy2 = self.y0 + self.y1;
        let w = mix_q16(0, self.width(), s);
        let h = mix_q16(0, self.height(), s);
        Self { x0: (cx2 - w) / 2, y0: (cy2 - h) / 2, x1: (cx2 - w) / 2 + w, y1: (cy2 - h) / 2 + h }
    }
}

/// `a + (b - a) × t` with t in Q16 (t may leave 0..UNIT: springs overshoot).
pub fn mix_q16(a: i32, b: i32, t: i32) -> i32 {
    let d = i64::from(b) - i64::from(a);
    let p = d * i64::from(t);
    // Round half away from zero symmetrically: an arithmetic shift floors,
    // so negative products are rounded on their magnitude.
    let r = if p >= 0 { (p + (1 << 15)) >> 16 } else { -((-p + (1 << 15)) >> 16) };
    let v = i64::from(a) + r;
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub fn mix_rect(a: Rect, b: Rect, t: i32) -> Rect {
    Rect { x0: mix_q16(a.x0, b.x0, t), y0: mix_q16(a.y0, b.y0, t), x1: mix_q16(a.x1, b.x1, t), y1: mix_q16(a.y1, b.y1, t) }
}

/// Hermite smoothstep on Q16.
pub fn smoothstep(t: i32) -> i32 {
    let t = i64::from(t.clamp(0, UNIT));
    ((t * t >> 16) * (3 * i64::from(UNIT) - 2 * t) >> 16) as i32
}

// ------------------------------------------------------------ cubic bezier

/// CSS `cubic-bezier(x1, y1, x2, y2)` with control values in Q16.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bezier {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

const fn q(milli: i32) -> i32 {
    ((milli as i64 * UNIT as i64 + 500) / 1000) as i32
}

/// CSS `ease-in-out` (0.42, 0, 0.58, 1).
pub const EASE_IN_OUT: Bezier = Bezier { x1: q(420), y1: 0, x2: q(580), y2: UNIT };
/// CSS `ease` (0.25, 0.1, 0.25, 1) — Core Animation's default timing.
pub const EASE: Bezier = Bezier { x1: q(250), y1: q(100), x2: q(250), y2: UNIT };
/// CSS `ease-out` (0, 0, 0.58, 1).
pub const EASE_OUT: Bezier = Bezier { x1: 0, y1: 0, x2: q(580), y2: UNIT };
/// CSS `ease-in` (0.42, 0, 1, 1).
pub const EASE_IN: Bezier = Bezier { x1: q(420), y1: 0, x2: UNIT, y2: UNIT };

impl Bezier {
    /// One coordinate at parameter s (Q16): 3(1-s)²s·p1 + 3(1-s)s²·p2 + s³.
    fn coord(p1: i32, p2: i32, s: i64) -> i64 {
        let u = i64::from(UNIT) - s;
        let a = 3 * (u * u >> 16) * s >> 16;
        let b = 3 * u * (s * s >> 16) >> 16;
        let c = (s * s >> 16) * s >> 16;
        (a * i64::from(p1) >> 16) + (b * i64::from(p2) >> 16) + c
    }

    /// Eased progress for linear time t (Q16): bisection on x(s) = t
    /// (monotonic for 0 ≤ x1, x2 ≤ 1), then y(s).
    pub fn at(&self, t: i32) -> i32 {
        if t <= 0 {
            return 0;
        }
        if t >= UNIT {
            return UNIT;
        }
        let (mut lo, mut hi) = (0i64, i64::from(UNIT));
        let target = i64::from(t);
        for _ in 0..20 {
            let mid = (lo + hi) / 2;
            if Self::coord(self.x1, self.x2, mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
            if hi - lo <= 1 {
                break;
            }
        }
        Self::coord(self.y1, self.y2, (lo + hi) / 2) as i32
    }
}

// ------------------------------------------------------------------ spring

/// Damped harmonic spring (mass 1), parametrised the SwiftUI way: `response`
/// is the undamped period in ms, `damping` the damping ratio in ‰
/// (1000 = critical; < 1000 overshoots and settles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spring {
    pub response_ms: u32,
    pub damping: u32,
}

/// macOS-like window spring: quick, small overshoot (~2-3 %).
pub const SPRING_WINDOW: Spring = Spring { response_ms: 380, damping: 760 };
/// Bouncier spring for the Dock icon hop.
pub const SPRING_BOUNCY: Spring = Spring { response_ms: 300, damping: 450 };
/// Critically damped (no overshoot).
pub const SPRING_SMOOTH: Spring = Spring { response_ms: 400, damping: 1000 };

const Q: u32 = 24;
const QONE: i64 = 1 << Q;
/// Integration step: 1 ms.
const STEPS_PER_S: i64 = 1000;

impl Spring {
    /// ω = 2π / response in Q24 rad/s.
    fn omega(&self) -> i64 {
        // 2π in Q24 = 105414357.
        105_414_357i64 * 1000 / i64::from(self.response_ms.max(10))
    }

    fn coefficients(&self) -> (i64, i64) {
        let w = self.omega();
        (w * w >> Q, 2 * i64::from(self.damping) * w / 1000)
    }

    /// Displacement after `ms` of semi-implicit Euler from x = 1, v = 0.
    fn state(&self, ms: u32) -> (i64, i64) {
        let (k, c) = self.coefficients();
        let (mut x, mut v) = (QONE, 0i64);
        for _ in 0..ms.min(10_000) {
            let a = -(k * x >> Q) - (c * v >> Q);
            v += a / STEPS_PER_S;
            x += v / STEPS_PER_S;
        }
        (x, v)
    }

    /// Progress toward the target (Q16), 0 at t = 0, may exceed UNIT.
    pub fn at_ms(&self, ms: u32) -> i32 {
        let (x, _) = self.state(ms);
        ((QONE - x) >> (Q - 16)) as i32
    }

    /// Time until the spring stays within 0.2 % of rest with negligible speed.
    pub fn settle_ms(&self) -> u32 {
        let (k, c) = self.coefficients();
        let (mut x, mut v) = (QONE, 0i64);
        let eps = QONE / 500;
        let mut quiet = 0u32;
        for ms in 0..5000u32 {
            let a = -(k * x >> Q) - (c * v >> Q);
            v += a / STEPS_PER_S;
            x += v / STEPS_PER_S;
            if x.abs() < eps && v.abs() < eps * 4 {
                quiet += 1;
                if quiet >= 20 {
                    return ms + 1 - 19;
                }
            } else {
                quiet = 0;
            }
        }
        5000
    }
}

// ------------------------------------------------------------ curve/track

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    Bezier(Bezier),
    Spring(Spring),
    /// Hop: rises with ease-out, falls with ease-in (0 → 1 → 0).
    Hop,
}

impl Curve {
    /// Eased progress at `elapsed` of `duration` ms.
    pub fn at(&self, elapsed: u32, duration: u32) -> i32 {
        if duration == 0 || elapsed >= duration {
            return match self {
                Curve::Hop => 0,
                _ => UNIT,
            };
        }
        let t = ((u64::from(elapsed) << 16) / u64::from(duration)) as i32;
        match self {
            Curve::Linear => t,
            Curve::Bezier(b) => b.at(t),
            Curve::Spring(s) => s.at_ms(elapsed),
            Curve::Hop => {
                if t < UNIT / 2 {
                    EASE_OUT.at(t * 2)
                } else {
                    UNIT - EASE_IN.at((t - UNIT / 2) * 2)
                }
            }
        }
    }
}

/// One animated property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub from: i32,
    pub to: i32,
    pub start: u64,
    pub delay: u32,
    pub duration: u32,
    pub curve: Curve,
}

impl Track {
    pub fn new(from: i32, to: i32, start: u64, duration: u32, curve: Curve) -> Self {
        let duration = match curve {
            Curve::Spring(s) => s.settle_ms(),
            _ => duration,
        };
        Self { from, to, start, delay: 0, duration, curve }
    }
    pub fn delayed(mut self, delay: u32) -> Self {
        self.delay = delay;
        self
    }
    pub fn progress(&self, now: u64) -> i32 {
        let since = now.saturating_sub(self.start);
        if since < u64::from(self.delay) {
            return 0;
        }
        let e = (since - u64::from(self.delay)).min(u64::from(u32::MAX)) as u32;
        self.curve.at(e, self.duration)
    }
    pub fn value(&self, now: u64) -> i32 {
        mix_q16(self.from, self.to, self.progress(now))
    }
    pub fn end(&self) -> u64 {
        self.start + u64::from(self.delay) + u64::from(self.duration)
    }
    pub fn done(&self, now: u64) -> bool {
        now >= self.end()
    }
}

// ---------------------------------------------------------------- pacing

/// Frame pacing for an emulated machine: a frame is due every `interval` ms;
/// frames costing more than the interval widen it (up to `max`), cheap frames
/// narrow it back toward `min` (60 Hz). Time-based tracks make drops harmless.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pacer {
    pub min: u32,
    pub max: u32,
    pub interval: u32,
    pub last: u64,
    pub frames: u32,
    pub dropped: u32,
}

impl Pacer {
    pub const fn new() -> Self {
        Self { min: 16, max: 120, interval: 16, last: 0, frames: 0, dropped: 0 }
    }
    pub fn reset(&mut self, now: u64) {
        self.last = now.saturating_sub(u64::from(self.interval));
        self.frames = 0;
        self.dropped = 0;
    }
    /// The first frame after `reset` is always due: `reset` near boot time
    /// cannot back-date `last` below 0 (u64), which made `due(0)` false.
    pub fn due(&self, now: u64) -> bool {
        self.frames == 0 || now >= self.last + u64::from(self.interval)
    }
    /// A frame started at `start` and finished at `end`.
    pub fn record(&mut self, start: u64, end: u64) {
        let cost = end.saturating_sub(start).min(10_000) as u32;
        let gap = start.saturating_sub(self.last).min(100_000) as u32;
        if self.frames > 0 && gap > self.interval * 2 {
            self.dropped += gap / self.interval.max(1) - 1;
        }
        self.frames += 1;
        self.last = start;
        if cost > self.interval {
            self.interval = (cost + cost / 4).min(self.max);
        } else if cost * 2 < self.interval {
            self.interval = (self.interval - self.interval / 8).max(self.min).max(cost);
        }
    }
}

impl Default for Pacer {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------- transitions

/// Destination trapezoid of a layer: top edge `tl..tr` at row `top`, bottom
/// edge `bl..br` at row `bottom` (x in 24.8). `bend` makes the sides follow a
/// smoothstep instead of a straight line (genie).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    pub top: i32,
    pub bottom: i32,
    pub tl: i32,
    pub tr: i32,
    pub bl: i32,
    pub br: i32,
    pub bend: bool,
}

impl Quad {
    pub fn from_rect(r: Rect) -> Self {
        Self { top: r.y0, bottom: r.y1, tl: r.x0 << 8, tr: r.x1 << 8, bl: r.x0 << 8, br: r.x1 << 8, bend: false }
    }
    /// Pixel bounds (what the quad can touch).
    pub fn bounds(&self) -> Rect {
        let x0 = self.tl.min(self.bl) >> 8;
        let x1 = (self.tr.max(self.br) + 255) >> 8;
        Rect { x0, y0: self.top, x1, y1: self.bottom }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Open,
    Close,
    Minimise,
    Restore,
}

/// One frame of a window transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub quad: Quad,
    pub opacity: u8,
    /// Shadow drawn (plain scale) or not (genie warp).
    pub shadow: bool,
    pub done: bool,
}

/// A window transition between its home rectangle and its scaled self
/// (open/close) or the Dock icon (minimise/restore).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub kind: Kind,
    pub home: Rect,
    pub dock: Rect,
    pub start: u64,
    pub scale: Track,
    pub alpha: Track,
    pub genie: Track,
}

pub const OPEN_MS: u32 = 260;
pub const CLOSE_MS: u32 = 200;
pub const GENIE_MS: u32 = 520;

impl Transition {
    pub fn open(home: Rect, now: u64) -> Self {
        Self {
            kind: Kind::Open,
            home,
            dock: home,
            start: now,
            scale: Track::new(q(900), UNIT, now, 0, Curve::Spring(SPRING_WINDOW)),
            alpha: Track::new(0, 255, now, OPEN_MS * 2 / 3, Curve::Bezier(EASE_OUT)),
            genie: Track::new(0, 0, now, 0, Curve::Linear),
        }
    }
    pub fn close(home: Rect, now: u64) -> Self {
        Self {
            kind: Kind::Close,
            home,
            dock: home,
            start: now,
            scale: Track::new(UNIT, q(900), now, CLOSE_MS, Curve::Bezier(EASE_IN)),
            alpha: Track::new(255, 0, now, CLOSE_MS, Curve::Bezier(EASE_IN)),
            genie: Track::new(0, 0, now, 0, Curve::Linear),
        }
    }
    pub fn minimise(home: Rect, dock: Rect, now: u64) -> Self {
        Self {
            kind: Kind::Minimise,
            home,
            dock,
            start: now,
            scale: Track::new(UNIT, UNIT, now, 0, Curve::Linear),
            alpha: Track::new(255, 200, now, GENIE_MS, Curve::Bezier(EASE_IN)),
            genie: Track::new(0, UNIT, now, GENIE_MS, Curve::Bezier(EASE_IN_OUT)),
        }
    }
    pub fn restore(home: Rect, dock: Rect, now: u64) -> Self {
        Self {
            kind: Kind::Restore,
            home,
            dock,
            start: now,
            scale: Track::new(UNIT, UNIT, now, 0, Curve::Linear),
            alpha: Track::new(200, 255, now, GENIE_MS, Curve::Bezier(EASE_OUT)),
            genie: Track::new(UNIT, 0, now, GENIE_MS, Curve::Bezier(EASE_IN_OUT)),
        }
    }

    pub fn end(&self) -> u64 {
        self.scale.end().max(self.alpha.end()).max(self.genie.end())
    }

    pub fn frame(&self, now: u64) -> Frame {
        let done = now >= self.end();
        let opacity = self.alpha.value(now).clamp(0, 255) as u8;
        match self.kind {
            Kind::Open | Kind::Close => {
                Frame { quad: Quad::from_rect(self.home.scaled(self.scale.value(now))), opacity, shadow: true, done }
            }
            Kind::Minimise | Kind::Restore => {
                let g = self.genie.value(now);
                Frame { quad: genie(self.home, self.dock, g), opacity, shadow: g <= 0, done }
            }
        }
    }
}

/// "Genie-lite": at progress g the bottom edge has already shrunk toward the
/// Dock icon (leading), the top edge follows later (lagging), the sides bend
/// along a smoothstep and the whole window slides down into the icon.
pub fn genie(home: Rect, dock: Rect, g: i32) -> Quad {
    if g <= 0 {
        return Quad::from_rect(home);
    }
    let g = g.min(UNIT);
    let lead = (g * 9 / 4).min(UNIT);
    let lag = smoothstep(g);
    let fall = smoothstep(((g - UNIT * 2 / 5).max(0) * 5 / 3).min(UNIT));
    let bl = mix_q16(home.x0 << 8, dock.x0 << 8, lead);
    let br = mix_q16(home.x1 << 8, dock.x1 << 8, lead);
    let tl = mix_q16(home.x0 << 8, dock.x0 << 8, lag);
    let tr = mix_q16(home.x1 << 8, dock.x1 << 8, lag);
    let top = mix_q16(home.y0, dock.y0, fall);
    let bottom = mix_q16(home.y1, dock.y1, (lead / 2 + fall / 2).min(UNIT)).max(top + 1);
    Quad { top, bottom, tl, tr: tr.max(tl + 256), bl, br: br.max(bl + 256), bend: true }
}

/// Dock bounce while an app launches: `count` hops, each lower than the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounce {
    pub start: u64,
    pub period: u32,
    pub count: u32,
    pub height: i32,
}

impl Bounce {
    pub fn new(now: u64, count: u32) -> Self {
        Self { start: now, period: 420, count, height: 18 }
    }
    /// Upward offset in pixels (≥ 0).
    pub fn offset(&self, now: u64) -> i32 {
        let e = now.saturating_sub(self.start);
        if e >= u64::from(self.period) * u64::from(self.count) {
            return 0;
        }
        let hop = (e / u64::from(self.period)) as u32;
        let within = (e % u64::from(self.period)) as u32;
        let h = self.height * (self.count - hop) as i32 / self.count as i32;
        mix_q16(0, h, Curve::Hop.at(within, self.period))
    }
    pub fn done(&self, now: u64) -> bool {
        now.saturating_sub(self.start) >= u64::from(self.period) * u64::from(self.count)
    }
}

// --------------------------------------------------------------- timeline

pub const MAX_ACTIVE: usize = 8;

/// Fixed-capacity timeline: transitions keyed by a layer id.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    pub items: [Option<(u8, Transition)>; MAX_ACTIVE],
    pub started: u32,
    pub finished: u32,
}

impl Timeline {
    pub const fn new() -> Self {
        Self { items: [None; MAX_ACTIVE], started: 0, finished: 0 }
    }
    /// Start (or replace) the transition for `id`.
    pub fn start(&mut self, id: u8, t: Transition) -> bool {
        let slot = match self.items.iter().position(|s| matches!(s, Some((i, _)) if *i == id)) {
            Some(i) => i,
            None => match self.items.iter().position(|s| s.is_none()) {
                Some(i) => i,
                None => return false,
            },
        };
        self.items[slot] = Some((id, t));
        self.started += 1;
        true
    }
    pub fn get(&self, id: u8) -> Option<&Transition> {
        self.items.iter().flatten().find(|(i, _)| *i == id).map(|(_, t)| t)
    }
    pub fn active(&self) -> bool {
        self.items.iter().any(|s| s.is_some())
    }
    /// Drop finished transitions; returns how many ended.
    pub fn reap(&mut self, now: u64) -> usize {
        let mut n = 0;
        for s in self.items.iter_mut() {
            if matches!(s, Some((_, t)) if now >= t.end()) {
                *s = None;
                n += 1;
            }
        }
        self.finished += n as u32;
        n
    }
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new()
    }
}
