//! Small shared controls: the same rectangles drive painting and hit testing.
use crate::{
    canvas::{self, Paint, Pixels},
    fonts::UI,
    layout::Rect,
    theme::Theme,
};
pub fn contains(area: Rect, x: usize, y: usize) -> bool {
    x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height
}
#[inline(never)]
pub fn text(pixels: &mut dyn Pixels, theme: &Theme, x: usize, y: usize, bytes: &[u8], muted: bool) {
    let p = &theme.palette;
    canvas::label(
        pixels,
        x,
        y,
        bytes,
        UI,
        if muted { p.muted } else { p.ink },
        Paint::Solid(p.paper),
    );
}
#[inline(never)]
pub fn button(pixels: &mut dyn Pixels, theme: &Theme, area: Rect, label: &[u8], selected: bool) {
    button_on(
        pixels,
        theme,
        area,
        label,
        selected,
        Paint::Solid(theme.palette.paper),
    );
}

#[inline(never)]
pub fn button_on(
    pixels: &mut dyn Pixels,
    theme: &Theme,
    area: Rect,
    label: &[u8],
    selected: bool,
    behind: Paint,
) {
    let p = &theme.palette;
    let (ink, bg) = if selected {
        (p.paper, p.accent)
    } else {
        (p.ink, p.menu)
    };
    canvas::rounded(
        pixels,
        area.x,
        area.y,
        area.width,
        area.height,
        7,
        Paint::Solid(bg),
        behind,
    );
    canvas::label(
        pixels,
        area.x + (area.width - UI.measure(label)) / 2,
        area.y + (area.height - 16) / 2,
        label,
        UI,
        ink,
        Paint::Solid(bg),
    );
}
#[inline(never)]
pub fn number(pixels: &mut dyn Pixels, theme: &Theme, x: usize, y: usize, mut value: u64) {
    let mut bytes = [0; 20];
    let mut at = bytes.len();
    loop {
        at -= 1;
        bytes[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    text(pixels, theme, x, y, &bytes[at..], false);
}

#[inline(never)]
pub fn name_label(
    pixels: &mut dyn Pixels,
    x: usize,
    y: usize,
    text: &[u8],
    width: usize,
    ink: u32,
    paper: Paint,
) {
    if UI.measure(text) <= width {
        canvas::label(pixels, x, y, text, UI, ink, paper);
        return;
    }
    let mut len = text.len();
    let dots = UI.measure(b"...");
    while len > 0 && UI.measure(&text[..len]) + dots > width {
        len -= 1;
    }
    canvas::label(pixels, x, y, &text[..len], UI, ink, paper);
    canvas::label(
        pixels,
        x + UI.measure(&text[..len]),
        y,
        b"...",
        UI,
        ink,
        paper,
    );
}
