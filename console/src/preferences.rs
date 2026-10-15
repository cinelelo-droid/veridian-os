//! Session preferences, theme catalogue and keyboard focus; no persistence claim.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    keyboard::Navigation,
    layout::Rect,
    theme::{self, Theme},
};
pub const APPEARANCE: Rect = Rect::new(52, 118, 140, 32);
pub const INFORMATION: Rect = Rect::new(52, 162, 140, 32);
pub const RESET: Rect = Rect::new(232, 432, 200, 32);
pub fn choice(index: usize) -> Rect {
    Rect::new(232 + (index % 2) * 250, 192, 222, 160)
}
pub struct Preferences {
    pub information: bool,
    pub focused: usize,
}
impl Preferences {
    pub const fn new() -> Self {
        Self {
            information: false,
            focused: 0,
        }
    }
    pub fn key(&mut self, byte: u8) -> Option<usize> {
        match byte {
            b'1'..=b'9' => {
                let index = (byte - b'1') as usize;
                if index < theme::THEMES.len() {
                    self.focused = index;
                    return Some(index);
                }
            }
            b'0' => {
                self.focused = 0;
                return Some(0);
            }
            b'\t' => self.information = !self.information,
            b'\r' | b'\n' if !self.information => return Some(self.focused),
            _ => {}
        }
        None
    }
    pub fn navigate(&mut self, key: Navigation) {
        self.focused = match key {
            Navigation::Up | Navigation::PageUp => self.focused.saturating_sub(1),
            Navigation::Down | Navigation::PageDown => {
                (self.focused + 1).min(theme::THEMES.len() - 1)
            }
        };
    }
    pub fn click(&mut self, x: usize, y: usize) -> Option<usize> {
        if controls::contains(APPEARANCE, x, y) {
            self.information = false;
        }
        if controls::contains(INFORMATION, x, y) {
            self.information = true;
        }
        if !self.information {
            for index in
                (self.focused / 2 * 2)..((self.focused / 2 * 2 + 2).min(theme::THEMES.len()))
            {
                if controls::contains(choice(index), x, y) {
                    self.focused = index;
                    return Some(index);
                }
            }
            if controls::contains(RESET, x, y) {
                self.focused = 0;
                return Some(0);
            }
        }
        None
    }
    pub fn paint(&self, pixels: &mut impl Pixels, current: &Theme) {
        let p = &current.palette;
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(p.paper));
        controls::button(pixels, current, APPEARANCE, b"Aparencia", !self.information);
        controls::button(
            pixels,
            current,
            INFORMATION,
            b"Sobre o sistema",
            self.information,
        );
        if self.information {
            for (index, line) in [
                b"VeridianOS" as &[u8],
                b"Ambiente de trabalho nativo",
                b"Ecra: 800 x 600",
                b"Teclado: US",
                b"Preferencias guardadas nesta sessao",
                b"F1 abre a ajuda e os atalhos",
            ]
            .iter()
            .enumerate()
            {
                controls::text(pixels, current, 232, 124 + index * 44, line, index != 0);
            }
            return;
        }
        controls::text(pixels, current, 232, 124, b"Escolhe o teu ambiente", false);
        controls::text(
            pixels,
            current,
            232,
            152,
            b"A mudanca aplica-se a todas as aplicacoes.",
            true,
        );
        for (index, theme) in theme::THEMES
            .iter()
            .enumerate()
            .skip(self.focused / 2 * 2)
            .take(2)
        {
            let area = choice(index);
            let selected = theme.name == current.name;
            canvas::rounded(
                pixels,
                area.x,
                area.y,
                area.width,
                area.height,
                10,
                Paint::Solid(if selected { p.accent } else { p.window_rule }),
                Paint::Solid(p.paper),
            );
            canvas::rect(
                pixels,
                area.x + 4,
                area.y + 4,
                area.width - 8,
                112,
                Paint::Wallpaper(theme.wallpaper),
            );
            canvas::rounded(
                pixels,
                area.x + 26,
                area.y + 22,
                area.width - 52,
                72,
                7,
                Paint::Solid(theme.palette.paper),
                Paint::Wallpaper(theme.wallpaper),
            );
            canvas::rect(
                pixels,
                area.x + 38,
                area.y + 40,
                65,
                3,
                Paint::Solid(theme.palette.accent),
            );
            canvas::rect(
                pixels,
                area.x + 38,
                area.y + 52,
                106,
                2,
                Paint::Solid(theme.palette.muted),
            );
            controls::button_on(
                pixels,
                current,
                Rect::new(area.x + 4, area.y + 120, area.width - 8, 36),
                theme.name,
                selected,
                Paint::Solid(if selected { p.accent } else { p.window_rule }),
            );
            if self.focused == index {
                canvas::rect(
                    pixels,
                    area.x + 8,
                    area.y + area.height + 8,
                    area.width - 16,
                    2,
                    Paint::Solid(p.accent),
                );
            }
        }
        controls::text(
            pixels,
            current,
            232,
            392,
            b"1 Claro   2 Escuro   Setas + Enter para escolher",
            true,
        );
        controls::button(pixels, current, RESET, b"0 Repor preferencias", false);
    }
}
