//! Shared modal presentation and filename field; no service calls or mutation.
use crate::{
    buffer::Buffer,
    canvas::{self, Paint, Pixels},
    controls,
    fonts::MONO,
    keyboard::Edit,
    layout::Rect,
    theme::Theme,
};
pub const CANCEL: Rect = Rect::new(324, 360, 124, 32);
pub const CONFIRM: Rect = Rect::new(460, 360, 140, 32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Save,
    New,
    Import,
    Remove,
    CloseTab,
    Copy(crate::file_copy::Source),
}
pub struct Dialog {
    pub kind: Kind,
    pub name: Buffer<32>,
    pub error: Option<&'static str>,
}
impl Dialog {
    pub fn new(kind: Kind, name: [u8; 32]) -> Self {
        let mut field = Buffer::new();
        let len = name.iter().position(|&b| b == 0).unwrap_or(32);
        field.insert(&name[..len]);
        Self {
            kind,
            name: field,
            error: None,
        }
    }
    pub fn valid_name(&self) -> bool {
        self.name.len != 0
            && self
                .name
                .value()
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
            && self.name.value() != b"."
            && self.name.value() != b".."
    }
    pub fn key(&mut self, byte: u8) {
        if matches!(self.kind, Kind::Save | Kind::Copy(_)) {
            if !self.name.key(byte) && (32..=126).contains(&byte) {
                self.error = Some("Maximo de 32 caracteres.");
            } else {
                self.error = None;
            }
        }
    }
    pub fn edit(&mut self, key: Edit) {
        if matches!(self.kind, Kind::Save | Kind::Copy(_)) {
            self.name.edit(key);
        }
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        canvas::rect(pixels, 176, 160, 448, 260, Paint::Solid(p.window_border));
        canvas::rect(pixels, 178, 162, 444, 256, Paint::Solid(p.paper));
        let (title, message, action): (&[u8], &[u8], &[u8]) = match self.kind {
            Kind::Copy(_) => (
                b"Copiar para a RAM",
                b"Copia completa ate 4096 bytes; escolhe um novo nome.",
                b"Copiar",
            ),
            Kind::Save => (
                b"Guardar como" as &[u8],
                b"Novo ficheiro na RAM; nao substitui nomes existentes." as &[u8],
                b"Guardar" as &[u8],
            ),
            Kind::New | Kind::Import => (
                b"Descartar o rascunho atual?",
                b"As alteracoes por guardar serao perdidas.",
                b"Descartar",
            ),
            Kind::CloseTab => (
                b"Fechar documento alterado?",
                b"As alteracoes deste separador serao perdidas.",
                b"Fechar",
            ),
            Kind::Remove => (
                b"Remover ficheiro da RAM?",
                b"Esta acao remove o nome indicado.",
                b"Remover",
            ),
        };
        controls::text(pixels, theme, 200, 184, title, false);
        controls::text(pixels, theme, 200, 214, message, true);
        if matches!(self.kind, Kind::Save | Kind::Copy(_)) {
            canvas::rect(pixels, 200, 242, 400, 34, Paint::Solid(p.accent));
            canvas::rect(pixels, 201, 243, 398, 32, Paint::Solid(p.paper));
            canvas::label(
                pixels,
                212,
                251,
                self.name.value(),
                MONO,
                p.ink,
                Paint::Solid(p.paper),
            );
            canvas::rect(
                pixels,
                212 + self.name.cursor * 8,
                251,
                crate::accessibility::caret_width(theme),
                14,
                Paint::Solid(p.accent),
            );
            controls::text(
                pixels,
                theme,
                200,
                288,
                b"Local: tmp: (RAM, perde-se ao reiniciar)",
                true,
            );
        } else if matches!(self.kind, Kind::Remove | Kind::CloseTab) {
            controls::name_label(
                pixels,
                200,
                254,
                self.name.value(),
                400,
                p.ink,
                Paint::Solid(p.paper),
            );
        }
        if let Some(error) = self.error {
            controls::text(pixels, theme, 200, 320, error.as_bytes(), true);
        }
        controls::button(pixels, theme, CANCEL, b"Cancelar", false);
        controls::button(pixels, theme, CONFIRM, action, true);
    }
}
