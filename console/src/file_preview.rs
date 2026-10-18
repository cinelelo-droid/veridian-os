//! Bounded content raster. File bytes never become terminal commands.
use crate::canvas::{Paint, Pixels, label, rect};
use crate::files::{NEXT, PREVIOUS, button, number};
use crate::fonts::{MONO, UI};
use crate::theme::Theme;

pub const NAME: crate::layout::Rect = crate::layout::Rect::new(428, 151, 316, 16);
pub const BINARY_LABEL: &[u8] = b"Dados binarios - hexadecimal";
pub const CAPACITY: usize = 1024;
pub const READ_MAX: u64 = 64 * 1024;
pub const COLUMNS: usize = 68;
pub const LINES: usize = 15;
pub const HEX_WIDTH: usize = 12;
const HEX: &[u8; 16] = b"0123456789ABCDEF";

#[derive(Clone, Copy)]
pub struct Data {
    pub bytes: [u8; CAPACITY],
    pub len: usize,
    pub total: u64,
    pub error: Option<&'static str>,
}
impl Data {
    pub const EMPTY: Self = Self {
        bytes: [0; CAPACITY],
        len: 0,
        total: 0,
        error: None,
    };
    pub fn failed(error: &'static str) -> Self {
        Self {
            error: Some(error),
            ..Self::EMPTY
        }
    }
    pub fn valid(&self) -> bool {
        self.total <= READ_MAX && self.len == self.total.min(CAPACITY as u64) as usize
    }
    pub fn text(&self) -> bool {
        self.bytes[..self.len]
            .iter()
            .all(|&b| matches!(b, 9 | 10 | 13 | 32..=126))
    }
    /// One pass: CRLF is one ending, tabs use four columns. An explicit newline
    /// just after an exact wrap does not invent an extra empty row.
    pub fn visit_lines(&self, mut sink: impl FnMut(usize, &[u8])) -> usize {
        self.visit_mode(false, &mut sink)
    }
    pub fn visit_mode(&self, hex: bool, mut sink: impl FnMut(usize, &[u8])) -> usize {
        if hex || !self.text() {
            for (index, chunk) in self.bytes[..self.len].chunks(HEX_WIDTH).enumerate() {
                let mut line = [b' '; 57];
                let offset = index * HEX_WIDTH;
                for digit in 0..4 {
                    line[digit] = HEX[(offset >> ((3 - digit) * 4)) & 15];
                }
                for (at, &byte) in chunk.iter().enumerate() {
                    line[6 + at * 3] = HEX[(byte >> 4) as usize];
                    line[7 + at * 3] = HEX[(byte & 15) as usize];
                    line[45 + at] = if (32..=126).contains(&byte) {
                        byte
                    } else {
                        b'.'
                    };
                }
                sink(index, &line);
            }
            return self.len.div_ceil(HEX_WIDTH);
        }
        let mut line = [b' '; COLUMNS];
        let (mut row, mut col) = (0, 0);
        let mut wrapped = false;
        let mut previous_cr = false;
        for &byte in &self.bytes[..self.len] {
            if byte == b'\n' && previous_cr {
                previous_cr = false;
                continue;
            }
            previous_cr = byte == b'\r';
            if byte == b'\n' || byte == b'\r' {
                if col != 0 || !wrapped {
                    sink(row, &line[..col]);
                    row += 1;
                }
                line.fill(b' ');
                col = 0;
                wrapped = false;
                continue;
            }
            let spaces = if byte == b'\t' { 4 - col % 4 } else { 1 };
            for _ in 0..spaces {
                line[col] = if byte == b'\t' { b' ' } else { byte };
                col += 1;
                wrapped = false;
                if col == COLUMNS {
                    sink(row, &line);
                    row += 1;
                    line.fill(b' ');
                    col = 0;
                    wrapped = true;
                }
            }
        }
        if col != 0 {
            sink(row, &line[..col]);
            row += 1;
        }
        row
    }
}

/// Keep a prefix while the SDK validates the complete stream and cleanup.
pub struct Capture {
    data: Data,
    seen: u64,
}
impl Capture {
    pub const fn new() -> Self {
        Self {
            data: Data::EMPTY,
            seen: 0,
        }
    }
    pub fn append(&mut self, bytes: &[u8]) {
        let take = bytes.len().min(CAPACITY - self.data.len);
        self.data.bytes[self.data.len..self.data.len + take].copy_from_slice(&bytes[..take]);
        self.data.len += take;
        self.seen = self.seen.saturating_add(bytes.len() as u64);
    }
    pub fn finish(mut self, result: Result<u64, &'static str>) -> Data {
        match result {
            Ok(total) if total == self.seen && total <= READ_MAX => {
                self.data.total = total;
                self.data
            }
            Ok(_) => Data::failed("protocol"),
            Err(error) => Data::failed(error),
        }
    }
}

pub struct Preview {
    pub hex: bool,
    pub name: [u8; 32],
    pub loading: bool,
    pub data: Data,
    pub page: usize,
}
impl Preview {
    pub fn new(name: [u8; 32]) -> Self {
        Self {
            hex: false,
            name,
            loading: true,
            data: Data::EMPTY,
            page: 0,
        }
    }
    pub fn apply(&mut self, data: Data) {
        self.data = if let Some(error) = data.error {
            Data::failed(error)
        } else if !data.valid() {
            Data::failed("protocol")
        } else {
            data
        };
        self.loading = false;
        self.page = 0;
    }
    pub fn pages(&self) -> usize {
        self.data
            .visit_mode(self.hex, |_, _| {})
            .div_ceil(LINES)
            .max(1)
    }
    pub fn advance(&mut self, forward: bool) -> bool {
        let next = if forward {
            (self.page + 1).min(self.pages() - 1)
        } else {
            self.page.saturating_sub(1)
        };
        let changed = next != self.page;
        self.page = next;
        changed
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        let paper = Paint::Solid(p.paper);
        let name = &self.name[..self.name.iter().position(|&b| b == 0).unwrap_or(32)];
        crate::files::name_label(pixels, NAME.x, NAME.y, name, NAME.width, p.ink, paper);
        label(
            pixels,
            200,
            151,
            if self.loading || self.data.error.is_some() {
                b"Leitura"
            } else if self.data.text() && !self.hex {
                b"Texto"
            } else {
                BINARY_LABEL
            },
            UI,
            p.muted,
            paper,
        );
        rect(pixels, 188, 172, 568, 1, Paint::Solid(p.window_rule));
        if self.loading {
            label(pixels, 224, 192, b"A ler o conteudo...", UI, p.muted, paper);
        } else if let Some(error) = self.data.error {
            label(pixels, 224, 192, b"Nao foi possivel ler:", UI, p.ink, paper);
            label(pixels, 224, 216, error.as_bytes(), UI, p.muted, paper);
            label(
                pixels,
                224,
                246,
                b"R tenta de novo. Esc volta a lista.",
                UI,
                p.muted,
                paper,
            );
        } else if self.data.len == 0 {
            label(
                pixels,
                224,
                192,
                b"Este ficheiro esta vazio.",
                UI,
                p.muted,
                paper,
            );
        } else {
            self.data.visit_mode(self.hex, |row, line| {
                if row / LINES == self.page {
                    label(
                        pixels,
                        200,
                        175 + row % LINES * 16,
                        line,
                        MONO,
                        p.ink,
                        paper,
                    );
                }
            });
        }
        if !self.loading && self.data.error.is_none() {
            let mut digits = [0; 20];
            let mut x = 192;
            for text in [
                number(self.data.total, &mut digits),
                b" bytes" as &[u8],
                if self.data.total > CAPACITY as u64 {
                    b". Amostra: 1024 bytes."
                } else {
                    b". Conteudo completo."
                },
            ] {
                label(pixels, x, 429, text, UI, p.muted, paper);
                x += UI.measure(text);
            }
        }
        if self.pages() > 1 {
            button(pixels, PREVIOUS, b"<", false, theme);
            button(pixels, NEXT, b">", false, theme);
        }
        rect(pixels, 188, 464, 568, 1, Paint::Solid(p.window_rule));
        label(
            pixels,
            192,
            474,
            b"Esc volta a lista. Setas mudam de pagina.",
            UI,
            p.muted,
            paper,
        );
    }
}
