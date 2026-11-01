//! AQ06: SF-Symbols-style vector icon set.
//!
//! Each symbol is compact path data on a 24-unit design grid expressed in
//! tenths (0..=240), drawn with round caps/joins by `icon_raster` at any
//! pixel size with anti-aliasing. Line weight follows the regular SF
//! Symbols weight (~1.7 grid units). Original drawings for VeridianOS; no
//! Apple artwork is copied.

use crate::canvas::{Paint, Pixels};
use crate::icon_raster::{self, Ink, Mode, Painter};

/// Design grid edge (24 units in tenths).
pub const GRID: i32 = 240;
/// Regular stroke weight in grid tenths.
const W: i16 = 17;

/// One drawing command; coordinates in grid tenths.
#[derive(Clone, Copy)]
pub enum Cmd {
    /// Open round-capped polyline (width, points).
    Line(i16, &'static [(i16, i16)]),
    /// Closed round-joined polygon outline.
    Loop(i16, &'static [(i16, i16)]),
    /// Filled polygon.
    Fill(&'static [(i16, i16)]),
    /// Filled path: M/L/Q/Z.
    Path(&'static [Op]),
    /// Filled disc (cx, cy, r).
    Disc(i16, i16, i16),
    /// Circle outline (cx, cy, r, width).
    Ring(i16, i16, i16, i16),
    /// Arc (cx, cy, r, from, to, width) in 32-step directions.
    Arc(i16, i16, i16, i16, i16, i16),
    /// Filled rounded rectangle (x, y, w, h, r).
    Box(i16, i16, i16, i16, i16),
    /// Rounded-rectangle outline (x, y, w, h, r, width).
    Frame(i16, i16, i16, i16, i16, i16),
    /// Gear (cx, cy, outer, inner, teeth hole radius).
    Gear(i16, i16, i16, i16, i16),
    /// Makes the next command subtract from what is drawn so far.
    Cut,
}

#[derive(Clone, Copy)]
pub enum Op {
    M(i16, i16),
    L(i16, i16),
    Q(i16, i16, i16, i16),
    Z,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Symbol {
    Folder,
    Doc,
    Terminal,
    Gear,
    Magnifier,
    Wifi,
    Battery,
    Bell,
    Trash,
    Calculator,
    Note,
    Chart,
    Question,
    Sliders,
    Clock,
    Lock,
    Power,
    Person,
    House,
    Plus,
    Logo,
}

pub const ALL: [Symbol; 21] = [
    Symbol::Folder,
    Symbol::Doc,
    Symbol::Terminal,
    Symbol::Gear,
    Symbol::Magnifier,
    Symbol::Wifi,
    Symbol::Battery,
    Symbol::Bell,
    Symbol::Trash,
    Symbol::Calculator,
    Symbol::Note,
    Symbol::Chart,
    Symbol::Question,
    Symbol::Sliders,
    Symbol::Clock,
    Symbol::Lock,
    Symbol::Power,
    Symbol::Person,
    Symbol::House,
    Symbol::Plus,
    Symbol::Logo,
];

use Cmd::*;

pub fn data(symbol: Symbol) -> &'static [Cmd] {
    match symbol {
        Symbol::Folder => &[
            Loop(W, &[(25, 55), (92, 55), (114, 78), (215, 78), (215, 190), (25, 190)]),
            Line(W, &[(25, 105), (215, 105)]),
        ],
        Symbol::Doc => &[
            Loop(W, &[(50, 20), (140, 20), (190, 70), (190, 220), (50, 220)]),
            Line(W, &[(140, 20), (140, 70), (190, 70)]),
            Line(W, &[(85, 120), (155, 120)]),
            Line(W, &[(85, 155), (155, 155)]),
            Line(W, &[(85, 188), (130, 188)]),
        ],
        Symbol::Terminal => &[
            Frame(15, 35, 210, 170, 30, W),
            Line(W, &[(60, 90), (95, 120), (60, 150)]),
            Line(W, &[(115, 152), (170, 152)]),
        ],
        Symbol::Gear => &[Gear(120, 120, 108, 80, 36)],
        Symbol::Magnifier => &[Ring(100, 100, 66, 20), Line(24, &[(150, 150), (210, 210)])],
        Symbol::Wifi => &[
            Arc(120, 195, 150, 20, 28, 20),
            Arc(120, 195, 100, 20, 28, 20),
            Arc(120, 195, 52, 20, 28, 20),
            Disc(120, 195, 17),
        ],
        Symbol::Battery => &[
            Frame(10, 70, 190, 100, 26, 15),
            Box(32, 92, 112, 56, 10),
            Box(207, 100, 22, 40, 9),
        ],
        Symbol::Bell => &[
            Path(&[
                Op::M(120, 25),
                Op::Q(190, 28, 190, 105),
                Op::L(190, 150),
                Op::L(215, 182),
                Op::L(25, 182),
                Op::L(50, 150),
                Op::L(50, 105),
                Op::Q(50, 28, 120, 25),
                Op::Z,
            ]),
            Disc(120, 205, 24),
        ],
        Symbol::Trash => &[
            Line(W, &[(30, 58), (210, 58)]),
            Line(W, &[(88, 58), (95, 28), (145, 28), (152, 58)]),
            Line(W, &[(55, 60), (70, 215), (170, 215), (185, 60)]),
            Line(15, &[(100, 95), (104, 180)]),
            Line(15, &[(140, 95), (136, 180)]),
        ],
        Symbol::Calculator => &[
            Frame(40, 15, 160, 210, 30, W),
            Box(70, 45, 100, 42, 8),
            Disc(85, 130, 14),
            Disc(120, 130, 14),
            Disc(155, 130, 14),
            Disc(85, 178, 14),
            Disc(120, 178, 14),
            Disc(155, 178, 14),
        ],
        Symbol::Note => &[
            Frame(30, 30, 180, 180, 30, W),
            Line(W, &[(68, 90), (172, 90)]),
            Line(W, &[(68, 125), (172, 125)]),
            Line(W, &[(68, 160), (128, 160)]),
        ],
        Symbol::Chart => &[Line(
            20,
            &[(15, 130), (62, 130), (88, 55), (130, 195), (160, 100), (180, 130), (225, 130)],
        )],
        Symbol::Question => &[
            Ring(120, 120, 104, W),
            Arc(120, 98, 36, 16, 33, 20),
            Line(20, &[(156, 105), (121, 128), (120, 145)]),
            Disc(120, 178, 14),
        ],
        Symbol::Sliders => &[
            Line(15, &[(25, 60), (215, 60)]),
            Line(15, &[(25, 120), (215, 120)]),
            Line(15, &[(25, 180), (215, 180)]),
            Disc(150, 60, 24),
            Disc(80, 120, 24),
            Disc(170, 180, 24),
        ],
        Symbol::Clock => &[Ring(120, 120, 104, W), Line(W, &[(120, 58), (120, 122), (166, 148)])],
        Symbol::Lock => &[
            Arc(120, 98, 48, 16, 32, 20),
            Line(20, &[(72, 98), (72, 118)]),
            Line(20, &[(168, 98), (168, 118)]),
            Box(42, 110, 156, 112, 22),
            Cut,
            Disc(120, 158, 16),
        ],
        Symbol::Power => &[Arc(120, 132, 85, 27, 53, 20), Line(20, &[(120, 25), (120, 118)])],
        Symbol::Person => &[
            Disc(120, 78, 45),
            Path(&[Op::M(35, 218), Op::Q(35, 135, 120, 135), Op::Q(205, 135, 205, 218), Op::Z]),
        ],
        Symbol::House => &[
            Line(W, &[(20, 118), (120, 30), (220, 118)]),
            Line(W, &[(48, 100), (48, 212), (192, 212), (192, 100)]),
            Line(W, &[(98, 212), (98, 150), (142, 150), (142, 212)]),
        ],
        Symbol::Plus => &[Line(20, &[(120, 35), (120, 205)]), Line(20, &[(35, 120), (205, 120)])],
        // AQ07: VeridianOS mark for the system menu (a filled "V" leaf).
        Symbol::Logo => &[
            Path(&[Op::M(18, 34), Op::Q(78, 30, 120, 150), Op::Q(162, 30, 222, 34), Op::Q(170, 110, 120, 222), Op::Q(70, 110, 18, 34), Op::Z]),
            Cut,
            Path(&[Op::M(84, 70), Op::Q(110, 100, 120, 150), Op::Q(100, 120, 84, 70), Op::Z]),
        ],
    }
}

/// Maps grid tenths into surface 1/256 px for a symbol box at
/// (`ox`, `oy`) (1/256 px) of `size256` (1/256 px) edge.
#[derive(Clone, Copy)]
pub struct Frame256 {
    pub ox: i32,
    pub oy: i32,
    pub size: i32,
}

impl Frame256 {
    pub fn v(&self, g: i16) -> i32 {
        i32::from(g) * self.size / GRID
    }
    pub fn p(&self, (x, y): (i16, i16)) -> (i32, i32) {
        (self.ox + self.v(x), self.oy + self.v(y))
    }
}

fn points<const N: usize>(frame: Frame256, list: &[(i16, i16)], out: &mut [(i32, i32); N]) -> usize {
    let count = list.len().min(N);
    for (slot, &point) in out.iter_mut().zip(list.iter()) {
        *slot = frame.p(point);
    }
    count
}

/// Draws `commands` into the painter's current layer (not yet painted).
pub fn trace(painter: &mut Painter, frame: Frame256, commands: &[Cmd]) {
    let mut mode = Mode::Union;
    let mut buffer = [(0i32, 0i32); 12];
    for command in commands {
        if let Cut = command {
            mode = Mode::Cut;
            continue;
        }
        painter.begin();
        match *command {
            Line(width, list) | Loop(width, list) => {
                let n = points(frame, list, &mut buffer);
                // Keep a visible minimum weight at tiny sizes.
                let w = frame.v(width).max(icon_raster::px(1));
                painter.stroke(&buffer[..n], w, matches!(command, Loop(..)));
            }
            Fill(list) => {
                let n = points(frame, list, &mut buffer);
                painter.polygon(&buffer[..n]);
            }
            Path(ops) => {
                for op in ops {
                    match *op {
                        Op::M(x, y) => painter.move_to(frame.p((x, y))),
                        Op::L(x, y) => painter.line_to(frame.p((x, y))),
                        Op::Q(cx, cy, x, y) => painter.quad_to(frame.p((cx, cy)), frame.p((x, y))),
                        Op::Z => painter.close(),
                    }
                }
            }
            Disc(x, y, r) => painter.circle(frame.p((x, y)), frame.v(r)),
            Ring(x, y, r, width) => {
                let c = frame.p((x, y));
                let half = frame.v(width).max(icon_raster::px(1)) / 2;
                painter.circle(c, frame.v(r) + half);
                painter.circle_dir(c, (frame.v(r) - half).max(0), true);
            }
            Arc(x, y, r, from, to, width) => {
                let w = frame.v(width).max(icon_raster::px(1));
                painter.arc(frame.p((x, y)), frame.v(r), i32::from(from), i32::from(to), w);
            }
            Box(x, y, w, h, r) => {
                let (px, py) = frame.p((x, y));
                painter.round_rect(px, py, frame.v(w), frame.v(h), frame.v(r), 256);
            }
            Frame(x, y, w, h, r, width) => {
                let (px, py) = frame.p((x, y));
                let sw = frame.v(width).max(icon_raster::px(1));
                painter.round_rect_outline(px, py, frame.v(w), frame.v(h), frame.v(r), sw);
            }
            Gear(x, y, outer, inner, hole) => {
                let c = frame.p((x, y));
                let (ro, ri) = (frame.v(outer), frame.v(inner));
                let at = |k: i32, r: i32| {
                    let (cos, sin) = icon_raster::direction(k);
                    (c.0 + r * cos / 4096, c.1 + r * sin / 4096)
                };
                // Eight teeth, 22.5 deg wide with radial flanks.
                painter.move_to(at(-1, ri));
                for tooth in 0..8 {
                    let k = tooth * 4;
                    painter.line_to(at(k - 1, ri));
                    painter.line_to(at(k - 1, ro));
                    painter.line_to(at(k + 1, ro));
                    painter.line_to(at(k + 1, ri));
                }
                painter.close();
                painter.circle_dir(c, frame.v(hole), true);
            }
            Cut => {}
        }
        painter.end(mode);
        mode = Mode::Union;
    }
}

/// Draws `symbol` in a `size` px box at (`x`, `y`) in `colour` over
/// `behind`. Returns false when nothing could be drawn.
pub fn draw(pixels: &mut dyn Pixels, x: usize, y: usize, size: usize, symbol: Symbol, colour: u32, behind: Paint) -> bool {
    let edge = (size + 2).min(icon_raster::EDGE);
    icon_raster::render(pixels, x as i32 - 1, y as i32 - 1, edge, edge, behind, |painter| {
        let frame = Frame256 {
            ox: icon_raster::px(1),
            oy: icon_raster::px(1),
            size: icon_raster::px(size as i32),
        };
        trace(painter, frame, data(symbol));
        painter.paint(Ink::Solid(colour), 255);
    })
}
