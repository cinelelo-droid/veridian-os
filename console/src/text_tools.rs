//! Logical-line transformations preflight capacity before changing the document.
use crate::{
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    document::{Document, MAX},
    fonts::MONO,
    layout::Rect,
    theme::Theme,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Indent,
    Outdent,
    Upper,
    Lower,
}
pub struct Report {
    pub changed: bool,
    pub start: usize,
    pub end: usize,
}
pub fn apply(
    doc: &mut Document,
    selection: Option<(usize, usize)>,
    operation: Transform,
) -> Result<Report, &'static str> {
    let (a, b) = selection.unwrap_or((doc.text.cursor, doc.text.cursor));
    if a > b || b > doc.text.len {
        return Err("Selecao invalida.");
    }
    let (start, mut end) = if matches!(operation, Transform::Upper | Transform::Lower) && a != b {
        (a, b)
    } else {
        let start = crate::text_navigation::line(doc.text.value(), a).0;
        let last = if b > a { b - 1 } else { b };
        (
            start,
            crate::text_navigation::line(doc.text.value(), last).1,
        )
    };
    let mut changed = false;
    match operation {
        Transform::Upper | Transform::Lower => {
            for byte in &mut doc.text.bytes[start..end] {
                let next = if operation == Transform::Upper {
                    byte.to_ascii_uppercase()
                } else {
                    byte.to_ascii_lowercase()
                };
                changed |= next != *byte;
                *byte = next;
            }
        }
        Transform::Indent | Transform::Outdent => {
            let last = if end > start && doc.text.bytes[end - 1] == b'\n' {
                end - 1
            } else {
                end
            };
            let count = (start..=last)
                .filter(|&i| i == start || doc.text.bytes[i - 1] == b'\n')
                .count();
            if operation == Transform::Indent && count * 4 > MAX - doc.text.len {
                return Err("Limite de 1024 bytes; texto mantido.");
            }
            for at in (start..=last).rev() {
                if at != start && doc.text.bytes[at - 1] != b'\n' {
                    continue;
                }
                if operation == Transform::Indent {
                    let len = doc.text.len;
                    doc.text.bytes.copy_within(at..len, at + 4);
                    doc.text.bytes[at..at + 4].fill(b' ');
                    doc.text.len += 4;
                    end += 4;
                    changed = true;
                } else {
                    let remove = doc.text.bytes[at..end]
                        .iter()
                        .take(4)
                        .take_while(|&&b| b == b' ')
                        .count();
                    let len = doc.text.len;
                    doc.text.bytes.copy_within(at + remove..len, at);
                    doc.text.len -= remove;
                    end -= remove;
                    changed |= remove != 0;
                }
            }
        }
    }
    if changed {
        doc.text.bytes[doc.text.len..].fill(0);
        doc.text.cursor = end;
        doc.sync_cursor();
    }
    Ok(Report {
        changed,
        start,
        end,
    })
}
#[derive(Debug, PartialEq, Eq)]
pub struct Stats {
    pub words: usize,
    pub lines: usize,
    pub bytes: usize,
}
pub fn stats(bytes: &[u8]) -> Stats {
    let mut words = 0;
    let mut in_word = false;
    for &byte in bytes {
        let word = byte.is_ascii_alphanumeric() || byte == b'_';
        words += usize::from(word && !in_word);
        in_word = word;
    }
    Stats {
        words,
        lines: 1 + bytes.iter().filter(|&&b| b == b'\n').count(),
        bytes: bytes.len(),
    }
}
pub fn jump(doc: &mut Document, line: usize) -> Result<(), &'static str> {
    if line == 0 {
        return Err("As linhas comecam em 1.");
    }
    let mut current = 1;
    if line == 1 {
        doc.text.cursor = 0;
        doc.sync_cursor();
        return Ok(());
    }
    for (i, &b) in doc.text.value().iter().enumerate() {
        if b == b'\n' {
            current += 1;
            if current == line {
                doc.text.cursor = i + 1;
                doc.sync_cursor();
                return Ok(());
            }
        }
    }
    Err("Linha inexistente; cursor mantido.")
}
pub const OPEN: Rect = Rect::new(490, 470, 154, 26);
pub const FIELD: Rect = Rect::new(312, 210, 160, 28);
pub const GO: Rect = Rect::new(488, 210, 120, 28);
pub const CLOSE: Rect = Rect::new(488, 414, 120, 28);
pub const TOOLS: [(Rect, &[u8], Transform); 4] = [
    (Rect::new(188, 268, 192, 32), b"Indentar", Transform::Indent),
    (
        Rect::new(396, 268, 192, 32),
        b"Retirar recuo",
        Transform::Outdent,
    ),
    (
        Rect::new(188, 318, 192, 32),
        b"MAIUSCULAS",
        Transform::Upper,
    ),
    (
        Rect::new(396, 318, 192, 32),
        b"minusculas",
        Transform::Lower,
    ),
];
pub struct Panel {
    pub outline: bool,
    pub selected: usize,
    pub open: bool,
    pub line: Buffer<5>,
    pub error: Option<&'static str>,
}
impl Panel {
    pub const fn new() -> Self {
        Self {
            outline: false,
            selected: 0,
            open: false,
            line: Buffer::new(),
            error: None,
        }
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme, bytes: &[u8]) {
        if self.outline {
            crate::outline::paint(pixels, theme, bytes, self.selected);
            return;
        }
        let p = &theme.palette;
        canvas::rect(pixels, 168, 146, 464, 316, Paint::Solid(p.window_border));
        canvas::rect(pixels, 170, 148, 460, 312, Paint::Solid(p.paper));
        controls::text(pixels, theme, 188, 162, b"Ferramentas de texto", false);
        let s = stats(bytes);
        for (x, label, value) in [
            (188, b"Palavras" as &[u8], s.words),
            (330, b"Linhas", s.lines),
            (460, b"Bytes", s.bytes),
        ] {
            controls::text(pixels, theme, x, 184, label, true);
            controls::number(pixels, theme, x + 70, 184, value as u64);
        }
        controls::text(pixels, theme, 188, 216, b"Ir para linha", false);
        controls::button(pixels, theme, FIELD, b"", true);
        canvas::label(
            pixels,
            320,
            216,
            self.line.value(),
            MONO,
            p.paper,
            Paint::Solid(p.accent),
        );
        controls::button(pixels, theme, GO, b"Ir", false);
        for &(r, label, _) in &TOOLS {
            controls::button(pixels, theme, r, label, false);
        }
        controls::text(
            pixels,
            theme,
            188,
            366,
            b"Selecao ou linha atual. Uma etapa de desfazer.",
            true,
        );
        if let Some(e) = self.error {
            controls::text(pixels, theme, 188, 392, e.as_bytes(), true);
        }
        controls::button(pixels, theme, CLOSE, b"Fechar (Esc)", false);
    }
}
