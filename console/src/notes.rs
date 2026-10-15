//! Native note model/view. Saving copies a revision; later edits remain dirty.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    document::{Document, LINES},
    fonts::MONO,
    keyboard::{Edit, Navigation},
    layout::Rect,
    theme::Theme,
};
pub const NEW: Rect = Rect::new(486, 112, 124, 30);
pub const SAVE: Rect = Rect::new(622, 112, 128, 30);
pub const BODY: Rect = Rect::new(56, 170, 688, 264);
pub struct Notes {
    pub document: Document,
    pub revision: u64,
    pub saved_revision: u64,
    pub name: [u8; 32],
    pub pending: Option<usize>,
    pub status: Option<&'static str>,
}
impl Notes {
    pub const fn new() -> Self {
        Self {
            document: Document::new(),
            revision: 1,
            saved_revision: 1,
            name: [0; 32],
            pending: None,
            status: None,
        }
    }
    pub fn dirty(&self) -> bool {
        self.revision != self.saved_revision
    }
    pub fn reset(&mut self) {
        self.document = Document::new();
        self.revision = self.revision.wrapping_add(1).max(1);
        self.saved_revision = self.revision;
        self.name = [0; 32];
        self.status = None;
    }
    pub fn import(&mut self, data: &crate::file_preview::Data) -> Result<(), &'static str> {
        if self.pending.is_some() {
            return Err("Espera pela gravacao.");
        }
        if data.error.is_some() || !data.valid() || data.total != data.len as u64 || !data.text() {
            return Err("Apenas texto ASCII completo ate 1024 bytes.");
        }
        self.document.load(&data.bytes[..data.len])?;
        self.revision = self.revision.wrapping_add(1).max(1);
        self.saved_revision = 0;
        self.name = [0; 32];
        self.status = Some("Copia aberta. Guarda com um novo nome na RAM.");
        Ok(())
    }
    pub fn key(&mut self, byte: u8) {
        match self.document.key(byte) {
            Ok(true) => {
                self.revision = self.revision.wrapping_add(1).max(1);
                if self.pending.is_none() {
                    self.status = None;
                }
            }
            Ok(false) => {}
            Err(message) => self.status = Some(message),
        }
    }
    pub fn edit(&mut self, key: Edit) {
        self.document.edit(key);
    }
    pub fn navigate(&mut self, key: Navigation) {
        self.document.navigate(key);
    }
    pub fn click(&mut self, x: usize, y: usize) {
        if controls::contains(BODY, x, y) {
            self.document.point(
                self.document.top + y.saturating_sub(178) / 16,
                x.saturating_sub(64) / 8,
            );
        }
    }
    pub fn complete(&mut self, completion: crate::document_ops::Completion) -> bool {
        if completion.kind != crate::document_ops::Kind::Save
            || self.pending != Some(completion.token)
        {
            return false;
        }
        self.pending = None;
        use crate::document_ops::Outcome;
        self.status = Some(match completion.outcome {
            Outcome::Saved(_) => {
                self.name = completion.name;
                self.saved_revision = completion.revision;
                if self.dirty() {
                    "Copia guardada; ha alteracoes posteriores."
                } else {
                    "Guardado na RAM. Perde-se ao reiniciar."
                }
            }
            Outcome::SaveFailed(error) => match error.creation {
                userland_rt::writer::Creation::NotCreated => {
                    if error.error.name() == "exists" {
                        "Ja existe. Escolhe outro nome; rascunho mantido."
                    } else {
                        error.error.name()
                    }
                }
                _ => "O ficheiro pode conter dados. Rascunho mantido.",
            },
            _ => "Resultado inesperado; rascunho mantido.",
        });
        true
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(p.paper));
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(32);
        controls::name_label(
            pixels,
            56,
            118,
            if len == 0 {
                b"Sem nome"
            } else {
                &self.name[..len]
            },
            290,
            p.ink,
            Paint::Solid(p.paper),
        );
        controls::text(
            pixels,
            theme,
            368,
            118,
            if self.dirty() {
                b"Alterado"
            } else {
                b"Sem alteracoes"
            },
            true,
        );
        controls::button(pixels, theme, NEW, b"Novo", false);
        controls::button(
            pixels,
            theme,
            SAVE,
            if self.pending.is_some() {
                b"A guardar..."
            } else {
                b"Guardar como"
            },
            false,
        );
        controls::text(
            pixels,
            theme,
            56,
            147,
            b"Texto ASCII - 1024 bytes por nota - gravacao na RAM",
            true,
        );
        canvas::rect(pixels, 56, 165, 688, 1, Paint::Solid(p.window_rule));
        if self.document.text.len == 0 {
            controls::text(pixels, theme, 64, 178, b"Escreve aqui a tua nota...", true);
        }
        self.document.visit(|_, row, col, byte| {
            if row >= self.document.top && row < self.document.top + LINES {
                if let Some(byte @ 32..=126) = byte {
                    canvas::label(
                        pixels,
                        64 + col * 8,
                        178 + (row - self.document.top) * 16,
                        &[byte],
                        MONO,
                        p.ink,
                        Paint::Solid(p.paper),
                    );
                }
            }
        });
        let (row, col) = self.document.position();
        if row >= self.document.top && row < self.document.top + LINES {
            canvas::rect(
                pixels,
                64 + col * 8,
                178 + (row - self.document.top) * 16,
                2,
                14,
                Paint::Solid(p.accent),
            );
        }
        controls::text(pixels, theme, 56, 446, b"Bytes", true);
        controls::number(pixels, theme, 104, 446, self.document.text.len as u64);
        controls::text(pixels, theme, 240, 446, b"Linha", true);
        controls::number(pixels, theme, 288, 446, (row + 1) as u64);
        controls::text(pixels, theme, 368, 446, b"Coluna", true);
        controls::number(pixels, theme, 424, 446, (col + 1) as u64);
        controls::text(
            pixels,
            theme,
            56,
            476,
            self.status
                .unwrap_or("Ctrl+S guarda como. Ctrl+N cria uma nova nota.")
                .as_bytes(),
            true,
        );
    }
}
