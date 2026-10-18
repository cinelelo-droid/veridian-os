//! Bounded, provider-owned damage. One horizontal interval per 24-line band.
//! Invalidating an already visited band queues it again, without restarting others.
use crate::layout::{HEIGHT, Rect, WIDTH};

pub const LINES: usize = 24;
pub const BANDS: usize = HEIGHT.div_ceil(LINES);
const _: () = assert!(BANDS > 0 && BANDS <= 32 && WIDTH <= u16::MAX as usize);
const ALL: u32 = u32::MAX >> (32 - BANDS);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub strips: usize,
    /// Clipped scene area, not framebuffer stores (layers may overlap).
    pub pixels: usize,
    pub full: bool,
}

pub struct Damage {
    pending: u32,
    left: [u16; BANDS],
    right: [u16; BANDS],
    next: usize,
    work: Work,
}

impl Damage {
    pub const fn new() -> Self {
        Self {
            pending: 0,
            left: [WIDTH as u16; BANDS],
            right: [0; BANDS],
            next: 0,
            work: Work {
                strips: 0,
                pixels: 0,
                full: false,
            },
        }
    }
    pub fn full(&mut self) {
        self.pending = ALL;
        self.left.fill(0);
        self.right.fill(WIDTH as u16);
        self.work.full = true;
    }
    pub fn add(&mut self, area: Rect) {
        let left = area.x.min(WIDTH);
        let right = area.x.saturating_add(area.width).min(WIDTH);
        let top = area.y.min(HEIGHT);
        let bottom = area.y.saturating_add(area.height).min(HEIGHT);
        if left >= right || top >= bottom {
            return;
        }
        for band in top / LINES..=(bottom - 1) / LINES {
            self.left[band] = self.left[band].min(left as u16);
            self.right[band] = self.right[band].max(right as u16);
            self.pending |= 1 << band;
        }
    }
    pub fn idle(&self) -> bool {
        self.pending == 0
    }
    pub fn finishable(&self) -> bool {
        self.idle() && self.work.strips != 0
    }
    /// Round robin ensures continuous edits at the top cannot starve the bottom.
    pub fn take(&mut self) -> Option<Rect> {
        for offset in 0..BANDS {
            let band = (self.next + offset) % BANDS;
            if self.pending & (1 << band) == 0 {
                continue;
            }
            let area = Rect::new(
                self.left[band] as usize,
                band * LINES,
                (self.right[band] - self.left[band]) as usize,
                LINES.min(HEIGHT - band * LINES),
            );
            self.pending &= !(1 << band);
            self.left[band] = WIDTH as u16;
            self.right[band] = 0;
            self.next = (band + 1) % BANDS;
            self.work.strips = self.work.strips.saturating_add(1);
            self.work.pixels = self.work.pixels.saturating_add(area.width * area.height);
            return Some(area);
        }
        None
    }
    pub fn finish(&mut self) -> Option<Work> {
        if !self.idle() || self.work.strips == 0 {
            return None;
        }
        Some(core::mem::take(&mut self.work))
    }
}

/// The same exclusive two-axis clip is used by native composition and host proofs.
pub struct Clip<'a, P: ?Sized> {
    pub pixels: &'a mut P,
    pub area: Rect,
}
impl<P: crate::canvas::Pixels + ?Sized> crate::canvas::Pixels for Clip<'_, P> {
    fn pixel(&mut self, x: usize, y: usize, colour: u32) {
        let (left, top, right, bottom) = self.bounds();
        if x >= left && x < right && y >= top && y < bottom {
            self.pixels.pixel(x, y, colour);
        }
    }
    fn bounds(&self) -> (usize, usize, usize, usize) {
        let (left, top, right, bottom) = self.pixels.bounds();
        (
            left.max(self.area.x),
            top.max(self.area.y),
            right.min(self.area.x.saturating_add(self.area.width)),
            bottom.min(self.area.y.saturating_add(self.area.height)),
        )
    }
}
