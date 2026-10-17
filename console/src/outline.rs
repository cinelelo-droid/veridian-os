//! Live ASCII heading/task index; stores no second copy of a document.
use crate::{
    canvas::{Paint, Pixels},
    controls,
    layout::Rect,
    theme::Theme,
};
pub const OPEN: Rect = Rect::new(652, 470, 92, 26);
pub const TOGGLE: Rect = Rect::new(188, 414, 184, 28);
pub struct Entry<'a> {
    pub start: usize,
    pub label: &'a [u8],
    pub task: Option<usize>,
}
pub struct Entries<'a> {
    bytes: &'a [u8],
    offset: usize,
}
pub fn entries(bytes: &[u8]) -> Entries<'_> {
    Entries { bytes, offset: 0 }
}
impl<'a> Iterator for Entries<'a> {
    type Item = Entry<'a>;
    #[inline(never)]
    fn next(&mut self) -> Option<Self::Item> {
        while self.offset <= self.bytes.len() {
            let rest = &self.bytes[self.offset..];
            let len = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
            let line = &rest[..len];
            let start = self.offset;
            self.offset += line.len() + 1;
            let indent = line.iter().take_while(|&&b| b == b' ').count();
            let text = &line[indent..];
            let hashes = text.iter().take_while(|&&b| b == b'#').count();
            if (1..=6).contains(&hashes) && text.get(hashes) == Some(&b' ') {
                return Some(Entry {
                    start,
                    label: &text[hashes + 1..],
                    task: None,
                });
            }
            if text.len() >= 6
                && matches!(text[0], b'-' | b'*')
                && &text[1..3] == b" ["
                && matches!(text[3], b' ' | b'x' | b'X')
                && &text[4..6] == b"] "
            {
                return Some(Entry {
                    start,
                    label: &text[2..],
                    task: Some(start + indent + 3),
                });
            }
            continue;
        }
        None
    }
}
pub fn row(index: usize) -> Rect {
    Rect::new(188, 194 + index * 26, 420, 24)
}
#[inline(never)]
pub fn paint(pixels: &mut impl Pixels, theme: &Theme, bytes: &[u8], selected: usize) {
    let p = &theme.palette;
    crate::canvas::rect(pixels, 168, 146, 464, 316, Paint::Solid(p.window_border));
    crate::canvas::rect(pixels, 170, 148, 460, 312, Paint::Solid(p.paper));
    controls::text(
        pixels,
        theme,
        188,
        162,
        b"Estrutura: titulos e tarefas",
        false,
    );
    let top = selected / 8 * 8;
    for (i, entry) in entries(bytes).skip(top).take(8).enumerate() {
        let r = row(i);
        controls::button(pixels, theme, r, b"", top + i == selected);
        controls::name_label(
            pixels,
            r.x + 8,
            r.y + 4,
            entry.label,
            r.width - 16,
            if top + i == selected { p.paper } else { p.ink },
            Paint::Solid(if top + i == selected {
                p.accent
            } else {
                p.menu
            }),
        );
    }
    if entries(bytes).next().is_none() {
        controls::text(
            pixels,
            theme,
            188,
            202,
            b"Usa # Titulo ou - [ ] tarefa no texto.",
            true,
        );
    }
    controls::button(pixels, theme, TOGGLE, b"Alternar tarefa (Espaco)", false);
    controls::button(pixels, theme, crate::text_tools::CLOSE, b"Fechar", false);
    controls::text(
        pixels,
        theme,
        188,
        444,
        b"Setas / PageUp / PageDown. Enter vai ao texto.",
        true,
    );
}
