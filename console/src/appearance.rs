//! Accent choices derive from a theme; accessible contrast takes precedence.
use crate::theme::Theme;
pub const COUNT: usize = 6;
pub fn colour(base: &Theme, index: u8) -> u32 {
    let dark = base.palette.paper < 0x808080;
    let pair = match index {
        1 => (0x1644b5, 0x78a9ff),
        2 => (0x006a43, 0x68dbae),
        3 => (0x865500, 0xffd36f),
        4 => (0xb32059, 0xff90b8),
        5 => (0x365169, 0x9fc4e3),
        _ => return base.palette.accent,
    };
    if dark { pair.1 } else { pair.0 }
}
pub fn swatch(index: usize) -> crate::layout::Rect {
    crate::layout::Rect::new(232 + index * 76, 392, 64, 28)
}
pub fn label(index: u8) -> &'static [u8] {
    match index {
        1 => b"Azul",
        2 => b"Verde",
        3 => b"Ocre",
        4 => b"Rosa",
        5 => b"Ardosia",
        _ => b"Tema",
    }
}
