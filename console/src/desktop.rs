//! Bounded graphical terminal. A single console-provider thread owns this model.
pub const WIDTH: usize = 800;
pub const HEIGHT: usize = 600;
pub const COLS: usize = 92;
pub const ROWS: usize = 25;
const LEFT: usize = 32;
const TOP: usize = 132;
const BACKGROUND: u32 = 0x091820;
const WINDOW: u32 = 0x112832;
const INK: u32 = 0xdcece8;
const MUTED: u32 = 0x91aaa8;
const ACCENT: u32 = 0x44ddb0;
static FONT: &[u8] = include_bytes!("../../kernel/src/font8x16.raw");

pub trait Pixels {
    /// Caller positions are clipped by the canvas; sink validates its backing.
    fn pixel(&mut self, x: usize, y: usize, colour: u32);
}

fn rect(pixels: &mut impl Pixels, x: usize, y: usize, width: usize, height: usize, colour: u32) {
    for py in y..y.saturating_add(height).min(HEIGHT) {
        for px in x..x.saturating_add(width).min(WIDTH) {
            pixels.pixel(px, py, colour);
        }
    }
}

fn text(pixels: &mut impl Pixels, x: usize, y: usize, bytes: &[u8], fg: u32, bg: u32) {
    for (i, &byte) in bytes.iter().enumerate() {
        let x = x + i * 8;
        let byte = if (32..=126).contains(&byte) {
            byte
        } else {
            b'?'
        };
        let offset = (byte - 32) as usize * 16;
        for gy in 0..16 {
            for gx in 0..8 {
                if x + gx < WIDTH && y + gy < HEIGHT {
                    pixels.pixel(
                        x + gx,
                        y + gy,
                        if FONT[offset + gy] & (0x80 >> gx) != 0 {
                            fg
                        } else {
                            bg
                        },
                    );
                }
            }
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
        rect(pixels, 0, 0, WIDTH, HEIGHT, BACKGROUND);
        rect(pixels, 20, 24, 32, 32, ACCENT);
        text(pixels, 28, 32, b"V", BACKGROUND, ACCENT);
        text(pixels, 68, 24, b"VeridianOS", INK, BACKGROUND);
        text(
            pixels,
            68,
            44,
            b"O teu sistema. Os teus programas.",
            MUTED,
            BACKGROUND,
        );
        self.toolbar(pixels, 0);
        text(pixels, 664, 565, b"Teclado US", MUTED, BACKGROUND);
        rect(pixels, 20, 96, 760, 452, WINDOW);
        rect(pixels, 20, 96, 760, 28, 0x1c3b44);
        rect(pixels, 34, 107, 7, 7, ACCENT);
        text(pixels, 52, 102, b"Terminal", INK, 0x1c3b44);
        text(pixels, 596, 102, b"Pronto para trabalhar", MUTED, 0x1c3b44);
        self.repaint(pixels);
        text(
            pixels,
            24,
            565,
            b"F1 Ajuda   F2 Ficheiros   F3 Processos",
            MUTED,
            BACKGROUND,
        );
        text(
            pixels,
            24,
            583,
            b"Escreve comandos aqui. Ctrl+L limpa. Ctrl+U apaga a linha.",
            MUTED,
            BACKGROUND,
        );
    }

    pub fn toolbar(&self, pixels: &mut impl Pixels, active: u8) {
        for (index, label) in [b"F1  Ajuda" as &[u8], b"F2  Ficheiros", b"F3  Processos"]
            .iter()
            .enumerate()
        {
            let x = 20 + index * 176;
            let colour = if active == index as u8 + 1 {
                0x21584f
            } else {
                0x142f38
            };
            rect(pixels, x, 70, 164, 22, colour);
            text(
                pixels,
                x + 10,
                73,
                label,
                if active == index as u8 + 1 {
                    ACCENT
                } else {
                    INK
                },
                colour,
            );
        }
    }

    pub fn readiness(&self, pixels: &mut impl Pixels, ready: bool) {
        rect(pixels, 596, 102, 164, 16, 0x1c3b44);
        text(
            pixels,
            596,
            102,
            if ready {
                b"Pronto para trabalhar"
            } else {
                b"A iniciar..."
            },
            MUTED,
            0x1c3b44,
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
            if visible { ACCENT } else { WINDOW },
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
