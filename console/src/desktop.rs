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
    pub commands: crate::terminal_memory::Commands,
    pub terminal_generation: Option<u64>,
    theme: Theme,
    cells: [u8; COLS * ROWS],
    pub history: crate::scrollback::Scrollback,
    pub search: crate::terminal_search::Search,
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
            commands: crate::terminal_memory::Commands::new(),
            terminal_generation: Some(0),
            theme: crate::theme::LIGHT,
            cells: [b' '; COLS * ROWS],
            history: crate::scrollback::Scrollback::new(),
            search: crate::terminal_search::Search::new(),
            col: 0,
            row: 0,
            escape: 0,
            parameter: 0,
            echo_escape: 0,
            echo_term: 0,
        }
    }

    pub fn terminal_rows(&self)->usize{self.history.len+(0..ROWS).rfind(|r|self.cells[r*COLS..(r+1)*COLS].iter().any(|b|*b!=b' ')).map_or(1,|r|r+1)}
    pub fn terminal_line(&self,index:usize)->Option<&[u8]>{(index<self.terminal_rows()).then(||self.history.retained(&self.cells,index))}
    pub fn terminal_token(&self,index:usize)->Option<crate::terminal_memory::Row>{if index>=self.terminal_rows(){None}else{self.history.identity(index)}}
    pub fn terminal_jump(&mut self,row:crate::terminal_memory::Row)->Result<(),&'static str>{let at=self.history.locate(row).filter(|at|*at<self.terminal_rows()).ok_or("A linha saiu do historico ou o Terminal foi limpo.")?;self.history.offset=self.history.len.saturating_sub(at);Ok(())}
    pub fn terminal_empty_prompt(&self)->bool{self.escape==0&&self.echo_escape==0&&self.history.offset==0&&self.col==10&&self.cells[self.row*COLS..self.row*COLS+10]==*b"veridian> "&&self.cells[self.row*COLS+10..(self.row+1)*COLS].iter().all(|b|*b==b' ')}
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Change appearance only. Text, cursor, pending escapes and echo state survive.
    pub fn set_theme(&mut self, theme: &'static Theme) {
        self.theme = *theme;
    }

    pub fn set_accessible(&mut self, base: &Theme, settings: crate::accessibility::Settings) {
        self.theme = crate::accessibility::apply(base, settings);
    }
    pub fn set_personalization(&mut self, style: crate::desktop_style::Style, access: crate::accessibility::Settings) {
        self.theme = style.compose(&self.theme, access);
    }
    pub fn set_accent(&mut self, colour: u32) {
        self.theme.palette.accent = colour;
    }
    pub fn transcript(&self, out: &mut crate::buffer::Buffer<1024>) -> usize {
        crate::transcript::export(&self.history, &self.cells, out)
    }

    pub fn paint(&self, pixels: &mut impl Pixels) {
        self.paint_in(pixels, &layout::NATIVE);
    }
    pub fn paint_in(&self, pixels: &mut impl Pixels, layout: &layout::Layout) {
        components::scene(pixels, &self.theme, layout);
        self.repaint(pixels);
        components::toolbar(pixels, &self.theme, layout, 0);
        components::readiness(pixels, &self.theme, layout, true);
        self.history_controls(pixels, layout);
    }

    #[inline(never)]
    pub fn history_controls(&self, pixels: &mut impl Pixels, layout: &layout::Layout) {
        crate::controls::button(
            pixels,
            &self.theme,
            crate::transcript::button(layout),
            b"Nota",
            false,
        );
        crate::controls::button(
            pixels,
            &self.theme,
            crate::terminal_search::button(layout),
            b"Procurar",
            self.search.open,
        );
        for (x, label) in [(530, b"Acima" as &[u8]), (608, b"Abaixo"), (686, b"Direto")] {
            crate::controls::button(
                pixels,
                &self.theme,
                layout::Rect::new(x, layout.window.y + 8, 70, 24),
                label,
                x == 686 && self.history.offset == 0,
            );
        }
        if self.search.open {
            use crate::{controls, terminal_search as s};
            rect(
                pixels,
                32,
                508,
                736,
                20,
                Paint::Solid(self.theme.palette.paper),
            );
            controls::button(pixels, &self.theme, s::QUERY, b"", true);
            crate::canvas::label(
                pixels,
                40,
                510,
                self.search.query.value(),
                MONO,
                self.theme.palette.paper,
                Paint::Solid(self.theme.palette.accent),
            );
            rect(
                pixels,
                40 + self.search.query.cursor * 8,
                510,
                crate::accessibility::caret_width(&self.theme),
                16,
                Paint::Solid(self.theme.palette.paper),
            );
            controls::number(pixels, &self.theme, 320, 510, self.search.count as u64);
            controls::button(pixels, &self.theme, s::PREVIOUS, b"Anterior", false);
            controls::button(pixels, &self.theme, s::NEXT, b"Seguinte", false);
            controls::button(pixels, &self.theme, s::CLOSE, b"Fechar (Esc)", false);
        }
    }
    pub fn refresh_search(&mut self, advance: Option<bool>) {
        self.search.refresh(&self.history, &self.cells, advance);
        if let Some(hit) = self.search.selected {
            self.history.offset = self.history.len.saturating_sub(hit.row);
        }
    }
    pub fn search_event(&mut self, event: crate::desktop_events::Event) {
        use crate::{controls, desktop_events::Event as E, terminal_search as s};
        match event {
            E::Key(6) => {
                self.search.open = true;
                self.refresh_search(None);
            }
            E::Key(27) => self.search.open = false,
            E::Key(b'\n') | E::Navigate(crate::keyboard::Navigation::Down) => {
                self.refresh_search(Some(false))
            }
            E::Navigate(crate::keyboard::Navigation::Up) => self.refresh_search(Some(true)),
            E::Edit(key) => self.search.query.edit(key),
            E::Key(byte) => {
                if self.search.query.key(byte) {
                    self.search.selected = None;
                    self.refresh_search(None);
                }
            }
            E::Click(x, y) => {
                if controls::contains(s::PREVIOUS, x, y) {
                    self.refresh_search(Some(true));
                } else if controls::contains(s::NEXT, x, y) {
                    self.refresh_search(Some(false));
                } else if controls::contains(s::CLOSE, x, y) {
                    self.search.open = false;
                }
            }
            _ => {}
        }
    }
    pub fn scroll(&mut self, pages: i8) -> bool {
        self.history.scroll(pages)
    }

    #[inline(never)]
    pub fn toolbar(&self, pixels: &mut impl Pixels, active: u8) {
        components::toolbar(pixels, &self.theme, &layout::NATIVE, active);
    }

    #[inline(never)]
    pub fn readiness(&self, pixels: &mut impl Pixels, ready: bool) {
        components::readiness(pixels, &self.theme, &layout::NATIVE, ready);
    }

    fn cell(&self, pixels: &mut impl Pixels, col: usize, row: usize) {
        let selected = self
            .search
            .highlighted(self.history.len - self.history.offset + row, col);
        text(
            pixels,
            layout::NATIVE.terminal.x + col * CELL_WIDTH,
            layout::NATIVE.terminal.y + row * CELL_HEIGHT,
            &self.history.line(&self.cells, row)[col..col + 1],
            if selected {
                self.theme.palette.paper
            } else {
                self.theme.palette.ink
            },
            if selected {
                self.theme.palette.accent
            } else {
                self.theme.palette.paper
            },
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
        if self.history.offset != 0 || self.search.open {
            return;
        }
        rect(
            pixels,
            layout::NATIVE.terminal.x + self.col * CELL_WIDTH,
            layout::NATIVE.terminal.y
                + self.row * CELL_HEIGHT
                + if self.theme.strong_caret { 12 } else { 14 },
            CELL_WIDTH,
            if self.theme.strong_caret { 4 } else { 2 },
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
        self.terminal_generation=self.terminal_generation.and_then(|n|n.checked_add(1));
        self.search.invalidate();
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
    #[inline(never)]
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
        if (byte==b'\r'||byte==b'\n'&&self.echo_term!=b'\r')&&self.col>10&&self.cells[self.row*COLS..self.row*COLS+10]==*b"veridian> " {
            let _=self.commands.record(&self.cells[self.row*COLS+10..self.row*COLS+self.col]);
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
