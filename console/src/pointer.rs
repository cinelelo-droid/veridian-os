//! Small provider-owned pointer overlay. Restore it before any scene mutation.
use crate::canvas::Pixels;
use crate::layout::{HEIGHT, WIDTH};
use crate::theme::Theme;

pub const SIZE: (usize, usize) = (14, 20);
// Original arrow masks:bit0 is the leftmost pixel, zero is transparent.
const OUTLINE: [u16; 20] = [
    0x0001, 0x0003, 0x0007, 0x000f, 0x001f, 0x003f, 0x007f, 0x00ff, 0x01ff, 0x03ff, 0x07ff, 0x0fff,
    0x1fff, 0x007f, 0x00f7, 0x01e3, 0x03c1, 0x0380, 0x0100, 0x0000,
];
const FACE: [u16; 20] = [
    0, 0, 0x0002, 0x0006, 0x000e, 0x001e, 0x003e, 0x007e, 0x00fe, 0x01fe, 0x03fe, 0x07fe, 0x003e,
    0x0036, 0x0062, 0x00c0, 0x0180, 0x0100, 0, 0,
];

pub trait Surface: Pixels {
    fn read_pixel(&self, x: usize, y: usize) -> u32;
}

pub fn colour(theme: &Theme, x: usize, y: usize) -> Option<u32> {
    if x >= SIZE.0 || y >= SIZE.1 || OUTLINE[y] & (1 << x) == 0 {
        return None;
    }
    Some(if FACE[y] & (1 << x) != 0 {
        theme.palette.paper
    } else {
        theme.palette.ink
    })
}

pub struct Pointer {
    x: usize,
    y: usize,
    visible: bool,
    saved: [u32; SIZE.0 * SIZE.1],
}

impl Pointer {
    pub const fn new() -> Self {
        Self {
            x: 0,
            y: 0,
            visible: false,
            saved: [0; SIZE.0 * SIZE.1],
        }
    }

    pub fn hide(&mut self, surface: &mut impl Surface) {
        if !self.visible {
            return;
        }
        for y in 0..SIZE.1.min(HEIGHT - self.y) {
            for x in 0..SIZE.0.min(WIDTH - self.x) {
                if OUTLINE[y] & (1 << x) != 0 {
                    surface.pixel(self.x + x, self.y + y, self.saved[y * SIZE.0 + x]);
                }
            }
        }
        self.visible = false;
    }

    pub fn show(&mut self, surface: &mut impl Surface, theme: &Theme, x: usize, y: usize) {
        self.hide(surface);
        self.x = x.min(WIDTH - 1);
        self.y = y.min(HEIGHT - 1);
        for y in 0..SIZE.1.min(HEIGHT - self.y) {
            for x in 0..SIZE.0.min(WIDTH - self.x) {
                if let Some(colour) = colour(theme, x, y) {
                    self.saved[y * SIZE.0 + x] = surface.read_pixel(self.x + x, self.y + y);
                    surface.pixel(self.x + x, self.y + y, colour);
                }
            }
        }
        self.visible = true;
    }
}
