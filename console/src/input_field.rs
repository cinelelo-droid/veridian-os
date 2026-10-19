//! Theme-aware horizontal field viewport shared by bounded native tool inputs.
use crate::{
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    layout::Rect,
    theme::Theme,
};
pub fn paint<const N: usize>(
    p: &mut dyn Pixels,
    t: &Theme,
    area: Rect,
    b: &Buffer<N>,
    active: bool,
) {
    controls::button(p, t, area, b"", active);
    let font = crate::fonts::UI;
    let cursor = b.cursor.min(b.len);
    let mut first = 0;
    while first < cursor && font.measure(&b.value()[first..cursor]) > area.width.saturating_sub(28)
    {
        first += 1;
    }
    let ink = if active {
        t.palette.paper
    } else {
        t.palette.ink
    };
    let paper = Paint::Solid(if active {
        t.palette.accent
    } else {
        t.palette.menu
    });
    let mut clip = crate::damage::Clip {
        pixels: p,
        area: Rect::new(
            area.x + 8,
            area.y + 4,
            area.width.saturating_sub(16),
            area.height.saturating_sub(8),
        ),
    };
    let mut x = area.x + 8;
    for &byte in &b.value()[first..] {
        canvas::label(&mut clip, x, area.y + 6, &[byte], font, ink, paper);
        x += font.measure(&[byte]);
        if x >= area.x + area.width - 8 {
            break;
        }
    }
    if active {
        canvas::rect(
            &mut clip,
            area.x + 8 + font.measure(&b.value()[first..cursor]),
            area.y + 7,
            crate::accessibility::caret_width(t),
            16,
            Paint::Solid(ink),
        );
    }
}
