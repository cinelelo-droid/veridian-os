//! Terminal model and scene orchestration; appearance and actions live in separate modules.
pub use crate::canvas::{HEIGHT, Pixels, WIDTH};
use crate::canvas::{Paint, label, rect};
use crate::fonts::MONO;
use crate::layout::{CELL_HEIGHT, CELL_WIDTH};
pub use crate::layout::{COLS, ROWS};
use crate::theme::Theme;
use crate::{components, layout};

fn text(pixels: &mut impl Pixels, x: usize, y: usize, bytes: &[u8], fg: u32, bg: u32) {
    rect(
        pixels,
        x,
        y,
        bytes.len().saturating_mul(CELL_WIDTH),
        CELL_HEIGHT,
        Paint::Solid(bg),
    );
    label(pixels, x, y, bytes, MONO, fg, Paint::Solid(bg));
}

pub struct Desktop {
    theme: &'static Theme,
    cells: [u8; COLS * ROWS],
    pub history: crate::scrollback::Scrollback,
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
            theme: &crate::theme::LIGHT,
            cells: [b' '; COLS * ROWS],
            history: crate::scrollback::Scrollback::new(),
            col: 0,
            row: 0,
            escape: 0,
            parameter: 0,
            echo_escape: 0,
            echo_term: 0,
        }
    }

    pub fn theme(&self) -> &'static Theme {
        self.theme
    }

    /// Change appearance only. Text, cursor, pending escapes and echo state survive.
    pub fn set_theme(&mut self, theme: &'static Theme) {
        self.theme = theme;
    }

    pub fn paint(&self, pixels: &mut impl Pixels) {
        self.paint_in(pixels, &layout::NATIVE);
    }
    pub fn paint_in(&self, pixels: &mut impl Pixels, layout: &layout::Layout) {
        components::scene(pixels, self.theme, layout);
        self.repaint(pixels);
        components::toolbar(pixels, self.theme, layout, 0);
        components::readiness(pixels, self.theme, layout, true);
        self.history_controls(pixels, layout);
    }

    pub fn history_controls(&self, pixels: &mut impl Pixels, layout: &layout::Layout) {
        for (x, label) in [(530, b"Acima" as &[u8]), (608, b"Abaixo"), (686, b"Direto")] {
            crate::controls::button(
                pixels,
                self.theme,
                layout::Rect::new(x, layout.window.y + 8, 70, 24),
                label,
                x == 686 && self.history.offset == 0,
            );
        }
    }
    pub fn scroll(&mut self, pages: i8) -> bool {
        self.history.scroll(pages)
    }

    pub fn toolbar(&self, pixels: &mut impl Pixels, active: u8) {
        components::toolbar(pixels, self.theme, &layout::NATIVE, active);
    }

    pub fn readiness(&self, pixels: &mut impl Pixels, ready: bool) {
        components::readiness(pixels, self.theme, &layout::NATIVE, ready);
    }

    fn cell(&self, pixels: &mut impl Pixels, col: usize, row: usize) {
        text(
            pixels,
            layout::NATIVE.terminal.x + col * CELL_WIDTH,
            layout::NATIVE.terminal.y + row * CELL_HEIGHT,
            &self.history.line(&self.cells, row)[col..col + 1],
            self.theme.palette.ink,
            self.theme.palette.paper,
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
        if self.history.offset != 0 {
            return;
        }
        rect(
            pixels,
            layout::NATIVE.terminal.x + self.col * CELL_WIDTH,
            layout::NATIVE.terminal.y + self.row * CELL_HEIGHT + 14,
            CELL_WIDTH,
            2,
            Paint::Solid(if visible {
                self.theme.palette.accent
            } else {
                self.theme.palette.paper
            }),
        );
    }

    fn newline(&mut self, pixels: &mut impl Pixels) {
        self.col = 0;
        if self.row + 1 < ROWS {
            self.row += 1;
        } else {
            self.history.archive(&self.cells[..COLS]);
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
                    self.history.clear();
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
                if self.history.offset == 0 {
                    self.cell(pixels, self.col, self.row);
                }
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
        if self.history.scroll(0) {
            self.repaint(pixels);
        }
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
