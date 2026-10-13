//! Fixed native desktop: pastel wallpaper, rounded terminal and functional keyboard dock.
use crate::canvas::{self, Paint, label, rect, rounded, shadow, stroke};
pub use crate::canvas::{HEIGHT, Pixels, WIDTH};
use crate::fonts::{MONO, UI};
pub const COLS: usize = 92;
pub const ROWS: usize = 25;
const LEFT: usize = 32;
const TOP: usize = 100;
const BACKGROUND: u32 = canvas::MENU;
const WINDOW: u32 = canvas::WINDOW;
const INK: u32 = canvas::INK;
const MUTED: u32 = 0x797889;
const ACCENT: u32 = canvas::ACCENT;

fn text(pixels: &mut impl Pixels, x: usize, y: usize, bytes: &[u8], fg: u32, bg: u32) {
    // A fixed cell is cleared first; cropped anti-aliased glyphs cannot leave
    // stale ink behind during erasure, scrolling or cursor repaint.
    rect(
        pixels,
        x,
        y,
        bytes.len().saturating_mul(8),
        16,
        Paint::Solid(bg),
    );
    label(pixels, x, y, bytes, MONO, fg, Paint::Solid(bg));
}

fn icon(pixels: &mut impl Pixels, x: usize, y: usize, app: u8, behind: Paint) {
    let (top, bottom) = match app {
        4 => (0x46516a, 0x222a3b),
        2 => (0x62c3ff, 0x287bef),
        3 => (0x434a62, 0x242c40),
        _ => (0xa496fb, 0x7061e5),
    };
    let face = Paint::Gradient(top, bottom, y, 36);
    rounded(pixels, x, y, 36, 36, 9, face, behind);
    match app {
        4 => {
            stroke(pixels, (x + 9, y + 12), (x + 15, y + 18), 2, 0xffffff, face);
            stroke(pixels, (x + 15, y + 18), (x + 9, y + 24), 2, 0xffffff, face);
            stroke(
                pixels,
                (x + 19, y + 24),
                (x + 26, y + 24),
                2,
                0xcad6ef,
                face,
            );
        }
        2 => {
            rounded(pixels, x + 6, y + 9, 11, 7, 2, Paint::Solid(0xdff4ff), face);
            rounded(
                pixels,
                x + 6,
                y + 13,
                24,
                15,
                3,
                Paint::Gradient(0xffffff, 0xcfeaff, y + 13, 15),
                face,
            );
            rect(pixels, x + 10, y + 18, 16, 1, Paint::Solid(0x9fcbf7));
        }
        3 => {
            for offset in [11, 18, 25] {
                rect(pixels, x + 6, y + offset, 24, 1, Paint::Solid(0x4c566e));
                rect(pixels, x + offset, y + 6, 1, 24, Paint::Solid(0x4c566e));
            }
            for (a, b) in [
                ((6, 23), (11, 23)),
                ((11, 23), (15, 15)),
                ((15, 15), (19, 26)),
                ((19, 26), (24, 10)),
                ((24, 10), (29, 16)),
            ] {
                stroke(
                    pixels,
                    (x + a.0, y + a.1),
                    (x + b.0, y + b.1),
                    2,
                    0x7de7c2,
                    face,
                );
            }
        }
        _ => {
            // The question mark is an icon path, independent of UI font size.
            for (a, b) in [
                ((13, 12), (15, 9)),
                ((15, 9), (21, 9)),
                ((21, 9), (24, 12)),
                ((24, 12), (24, 16)),
                ((24, 16), (18, 21)),
                ((18, 21), (18, 23)),
            ] {
                stroke(
                    pixels,
                    (x + a.0, y + a.1),
                    (x + b.0, y + b.1),
                    2,
                    0xffffff,
                    face,
                );
            }
            rounded(
                pixels,
                x + 17,
                y + 27,
                3,
                3,
                1,
                Paint::Solid(0xffffff),
                face,
            );
        }
    }
}

pub struct Desktop {
    cells: [u8; COLS * ROWS],
    col: usize,
    row: usize,
    escape: u8,
    parameter: u16,
    echo_escape: u8,
    echo_term: u8,
}

impl Desktop {
    pub const fn new() -> Self {
        Self {
            cells: [b' '; COLS * ROWS],
            col: 0,
            row: 0,
            escape: 0,
            parameter: 0,
            echo_escape: 0,
            echo_term: 0,
        }
    }

    pub fn paint(&self, pixels: &mut impl Pixels) {
        rect(pixels, 0, 0, WIDTH, HEIGHT, Paint::Wallpaper);
        rect(pixels, 0, 0, WIDTH, 28, Paint::Solid(BACKGROUND));
        rect(pixels, 0, 27, WIDTH, 1, Paint::Solid(0xe4e1ed));
        stroke(
            pixels,
            (17, 10),
            (22, 19),
            2,
            ACCENT,
            Paint::Solid(BACKGROUND),
        );
        stroke(
            pixels,
            (22, 19),
            (27, 10),
            2,
            ACCENT,
            Paint::Solid(BACKGROUND),
        );
        label(
            pixels,
            39,
            4,
            b"VeridianOS",
            UI,
            INK,
            Paint::Solid(BACKGROUND),
        );
        label(
            pixels,
            693,
            4,
            b"Teclado US",
            UI,
            MUTED,
            Paint::Solid(BACKGROUND),
        );
        shadow(pixels, 24, 58, 752, 450, 14);
        canvas::rounded_border(
            pixels,
            24,
            58,
            752,
            450,
            14,
            Paint::Solid(0xd7d4e2),
            Paint::Wallpaper,
            Some((38, 72, 724, 422)),
        );
        rounded(
            pixels,
            25,
            59,
            750,
            448,
            13,
            Paint::Title,
            Paint::Solid(0xd7d4e2),
        );
        rect(pixels, 25, 95, 750, 1, Paint::Solid(0xe5e3ec));
        for (x, colour) in [(40, 0xfa6b64), (59, 0xf5c14f), (78, 0x60c68c)] {
            rounded(pixels, x, 73, 11, 11, 5, Paint::Solid(colour), Paint::Title);
        }
        self.repaint(pixels);
        let hint = b"Ctrl+L limpa. Ctrl+U apaga a linha.";
        label(
            pixels,
            (WIDTH - UI.measure(hint)) / 2,
            510,
            hint,
            UI,
            0x77758e,
            Paint::Wallpaper,
        );
        shadow(pixels, 212, 530, 376, 62, 18);
        self.toolbar(pixels, 0);
        self.readiness(pixels, true);
    }

    pub fn toolbar(&self, pixels: &mut impl Pixels, active: u8) {
        let title = match active {
            1 => b"Ajuda" as &[u8],
            2 => b"Ficheiros",
            3 => b"Processos",
            _ => b"Terminal",
        };
        rect(pixels, 122, 0, 124, 27, Paint::Solid(BACKGROUND));
        label(pixels, 137, 4, title, UI, INK, Paint::Solid(BACKGROUND));
        rect(pixels, 296, 65, 208, 24, Paint::Title);
        label(
            pixels,
            (WIDTH - UI.measure(title)) / 2,
            69,
            title,
            UI,
            0x666574,
            Paint::Title,
        );
        rounded(pixels, 212, 530, 376, 62, 18, Paint::Dock, Paint::Wallpaper);
        for (index, (app, name)) in [
            (4, b"F4 Terminal" as &[u8]),
            (2, b"F2 Ficheiros"),
            (3, b"F3 Processos"),
            (1, b"F1 Ajuda"),
        ]
        .iter()
        .enumerate()
        {
            let x = 250 + index * 88;
            let selected = active == *app || (active == 0 && *app == 4);
            let behind = if selected {
                rounded(
                    pixels,
                    x - 4,
                    531,
                    44,
                    44,
                    12,
                    Paint::Selection,
                    Paint::Dock,
                );
                Paint::Selection
            } else {
                Paint::Dock
            };
            icon(pixels, x, 535, *app, behind);
            if selected {
                rounded(pixels, x + 16, 572, 4, 3, 1, Paint::Solid(ACCENT), behind);
            }
            label(
                pixels,
                x + 18 - UI.measure(name) / 2,
                575,
                name,
                UI,
                if selected { 0x454359 } else { 0x787687 },
                Paint::Dock,
            );
        }
    }

    pub fn readiness(&self, pixels: &mut impl Pixels, ready: bool) {
        rect(pixels, 576, 0, 102, 27, Paint::Solid(BACKGROUND));
        rounded(
            pixels,
            583,
            11,
            6,
            6,
            3,
            Paint::Solid(if ready { 0x65af8a } else { 0xb7accd }),
            Paint::Solid(BACKGROUND),
        );
        label(
            pixels,
            597,
            4,
            if ready { b"Pronto" } else { b"A iniciar" },
            UI,
            MUTED,
            Paint::Solid(BACKGROUND),
        );
    }

    fn cell(&self, pixels: &mut impl Pixels, col: usize, row: usize) {
        text(
            pixels,
            LEFT + col * 8,
            TOP + row * 16,
            &self.cells[row * COLS + col..row * COLS + col + 1],
            INK,
            WINDOW,
        );
    }

    fn repaint(&self, pixels: &mut impl Pixels) {
        for row in 0..ROWS {
            for col in 0..COLS {
                self.cell(pixels, col, row);
            }
        }
        self.cursor(pixels, true);
    }

    fn cursor(&self, pixels: &mut impl Pixels, visible: bool) {
        rect(
            pixels,
            LEFT + self.col * 8,
            TOP + self.row * 16 + 14,
            8,
            2,
            Paint::Solid(if visible { ACCENT } else { WINDOW }),
        );
    }

    fn newline(&mut self, pixels: &mut impl Pixels) {
        self.col = 0;
        if self.row + 1 < ROWS {
            self.row += 1;
        } else {
            self.cells.copy_within(COLS.., 0);
            self.cells[(ROWS - 1) * COLS..].fill(b' ');
            self.repaint(pixels);
        }
    }

    pub fn write(&mut self, pixels: &mut impl Pixels, byte: u8) {
        self.cursor(pixels, false);
        if self.escape != 0 {
            if self.escape == 1 {
                self.escape = if byte == b'[' { 2 } else { 0 };
                self.parameter = 0;
            } else if byte.is_ascii_digit() {
                self.parameter = self
                    .parameter
                    .saturating_mul(10)
                    .saturating_add(u16::from(byte - b'0'));
            } else if byte == b';' {
                self.parameter = 0;
            } else {
                if byte == b'J' && self.parameter == 2 {
                    self.cells.fill(b' ');
                    self.col = 0;
                    self.row = 0;
                    self.repaint(pixels);
                } else if byte == b'H' {
                    self.col = 0;
                    self.row = 0;
                }
                self.escape = 0;
            }
            self.cursor(pixels, true);
            return;
        }
        match byte {
            0x1b => self.escape = 1,
            b'\r' => self.col = 0,
            b'\n' => self.newline(pixels),
            0x08 => self.col = self.col.saturating_sub(1),
            b'\t' => {
                let spaces = 8 - self.col % 8;
                for _ in 0..spaces {
                    self.write(pixels, b' ');
                }
            }
            32..=126 => {
                self.cells[self.row * COLS + self.col] = byte;
                self.cell(pixels, self.col, self.row);
                if self.col + 1 == COLS {
                    self.newline(pixels);
                } else {
                    self.col += 1;
                }
            }
            _ => {}
        }
        self.cursor(pixels, true);
    }

    /// Input echo belongs to READ; edits/control actions are displayed by
    /// the shell's existing WRITE erasure/redraw sequence, avoiding double erase.
    pub fn echo(&mut self, pixels: &mut impl Pixels, byte: u8) {
        if self.echo_escape != 0 {
            self.echo_escape = match self.echo_escape {
                1 if byte == b'[' || byte == b'O' => 2,
                2 if !(0x40..=0x7e).contains(&byte) => 2,
                _ => 0,
            };
            return;
        }
        if byte == 0x1b {
            self.echo_escape = 1;
            return;
        }
        match byte {
            b'\r' => {
                self.write(pixels, b'\r');
                self.write(pixels, b'\n');
                self.echo_term = b'\r';
            }
            b'\n' if self.echo_term == b'\r' => self.echo_term = 0,
            b'\n' => {
                self.write(pixels, b'\r');
                self.write(pixels, b'\n');
            }
            32..=126 => {
                self.echo_term = 0;
                self.write(pixels, byte);
            }
            _ => {}
        }
    }
}
