//! Non-overlapping ASCII replacement with complete capacity preflight.
//! The editor records the whole operation as one history boundary.
use crate::{
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    document::Document,
    layout::Rect,
    theme::Theme,
};
pub const QUERY: Rect = Rect::new(202, 264, 392, 28);
pub const VALUE: Rect = Rect::new(202, 314, 392, 28);
pub const ONE: Rect = Rect::new(202, 352, 120, 28);
pub const ALL: Rect = Rect::new(330, 352, 136, 28);
pub const CLOSE: Rect = Rect::new(474, 352, 120, 28);
pub struct Panel {
    pub open: bool,
    pub replacement_focus: bool,
    pub value: Buffer<32>,
    pub error: Option<&'static str>,
    pub count: usize,
}
impl Panel {
    pub const fn new() -> Self {
        Self {
            open: false,
            replacement_focus: false,
            value: Buffer::new(),
            error: None,
            count: 0,
        }
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme, query: &[u8]) {
        let p = &theme.palette;
        canvas::rect(pixels, 178, 208, 440, 224, Paint::Solid(p.window_border));
        canvas::rect(pixels, 180, 210, 436, 220, Paint::Solid(p.paper));
        controls::text(pixels, theme, 202, 220, b"Procurar e substituir", false);
        controls::text(
            pixels,
            theme,
            202,
            244,
            b"Procurar (ignora maiusculas)",
            true,
        );
        controls::text(pixels, theme, 202, 294, b"Substituir por", true);
        for (area, bytes, active) in [
            (QUERY, query, !self.replacement_focus),
            (VALUE, self.value.value(), self.replacement_focus),
        ] {
            controls::button(pixels, theme, area, b"", active);
            controls::name_label(
                pixels,
                area.x + 8,
                area.y + 6,
                bytes,
                area.width - 16,
                if active { p.paper } else { p.ink },
                Paint::Solid(if active { p.accent } else { p.menu }),
            );
        }
        controls::button(pixels, theme, ONE, b"Substituir", false);
        controls::button(pixels, theme, ALL, b"Todas (Ctrl+R)", false);
        controls::button(pixels, theme, CLOSE, b"Fechar (Esc)", false);
        if let Some(error) = self.error {
            controls::text(pixels, theme, 202, 390, error.as_bytes(), true);
        } else {
            controls::number(pixels, theme, 202, 390, self.count as u64);
            controls::text(
                pixels,
                theme,
                232,
                390,
                b"substituicoes; Tab muda de campo",
                true,
            );
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub matches: usize,
    pub changed: bool,
}
pub fn apply(
    doc: &mut Document,
    query: &[u8],
    value: &[u8],
    all: bool,
    boundary: usize,
) -> Result<Report, &'static str> {
    if query.is_empty() {
        return Err("Escreve primeiro o texto a procurar.");
    }
    if value
        .iter()
        .any(|&b| b != b'\n' && !(32..=126).contains(&b))
    {
        return Err("Apenas texto ASCII completo.");
    }
    let matches = |text: &[u8], at: usize| {
        text.get(at..at.saturating_add(query.len()))
            .is_some_and(|s| s.eq_ignore_ascii_case(query))
    };
    let first = if all {
        0
    } else {
        let end = boundary.min(doc.text.len);
        match (end..doc.text.len)
            .chain(0..end)
            .find(|&i| matches(doc.text.value(), i))
        {
            Some(at) => at,
            None => {
                return Ok(Report {
                    matches: 0,
                    changed: false,
                });
            }
        }
    };
    let mut count = 0;
    let mut at = first;
    while at < doc.text.len {
        if matches(doc.text.value(), at) {
            count += 1;
            if !all {
                break;
            }
            at += query.len();
        } else {
            at += 1;
        }
    }
    let removed = count * query.len();
    let added = count
        .checked_mul(value.len())
        .ok_or("Limite de 1024 bytes.")?;
    if added > crate::document::MAX - (doc.text.len - removed) {
        return Err("Limite de 1024 bytes.");
    }
    let mut changed = false;
    at = first;
    for _ in 0..count {
        while !matches(doc.text.value(), at) {
            at += 1;
        }
        changed |= doc.replace(at, at + query.len(), value)?;
        doc.text.cursor = at + value.len();
        at += value.len();
    }
    doc.sync_cursor();
    Ok(Report {
        matches: count,
        changed,
    })
}
