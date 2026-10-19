//! Named, reusable copies, deliberately separate from transient clipboard history.
use crate::{buffer::Buffer, note_guard::Seal, notes::Notes};
#[derive(Clone, Copy)]
pub struct Snippet {
    pub name: Buffer<24>,
    pub text: Buffer<256>,
}
const EMPTY: Snippet = Snippet {
    name: Buffer::new(),
    text: Buffer::new(),
};
pub struct Library {
    pub entries: [Snippet; 8],
    pub len: usize,
    pub selected: usize,
    pub name: Buffer<24>,
    pub armed: bool,
}
impl Library {
    pub const fn new() -> Self {
        Self {
            entries: [EMPTY; 8],
            len: 0,
            selected: 0,
            name: Buffer::new(),
            armed: false,
        }
    }
    fn check_name(&self, except: Option<usize>) -> Result<(), &'static str> {
        let name = self.name.value();
        if name.is_empty()
            || name.iter().all(|&b| b == b' ')
            || name.iter().any(|b| !(32..=126).contains(b))
        {
            return Err("Nome do trecho: 1 a 24 caracteres ASCII visiveis.");
        }
        if self.entries[..self.len]
            .iter()
            .enumerate()
            .any(|(i, e)| Some(i) != except && e.name.value().eq_ignore_ascii_case(name))
        {
            return Err("Ja existe um trecho com esse nome.");
        }
        Ok(())
    }
    pub fn select(&mut self, i: usize) {
        if i < self.len {
            self.selected = i;
            self.name = self.entries[i].name;
            self.armed = false;
        }
    }
    pub fn capture(&mut self, n: &Notes, update: bool) -> Result<(), &'static str> {
        if update && self.selected >= self.len {
            return Err("Seleciona um trecho para atualizar.");
        }
        self.check_name(update.then_some(self.selected))?;
        if !update && self.len == 8 {
            return Err("Biblioteca cheia: oito trechos.");
        }
        let (a, b) = n.selection().unwrap_or((0, n.document.text.len));
        let text = &n.document.text.value()[a..b];
        if text.is_empty() || text.len() > 256 {
            return Err("Seleciona entre 1 e 256 bytes na nota.");
        }
        let i = if update { self.selected } else { self.len };
        let e = &mut self.entries[i];
        e.text.clear();
        e.text.insert(text);
        e.name = self.name;
        if !update {
            self.len += 1;
        }
        self.selected = i;
        self.armed = false;
        Ok(())
    }
    pub fn rename(&mut self) -> Result<(), &'static str> {
        if self.selected >= self.len {
            return Err("Seleciona um trecho.");
        }
        self.check_name(Some(self.selected))?;
        self.entries[self.selected].name = self.name;
        self.armed = false;
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), &'static str> {
        if self.selected >= self.len {
            return Err("Seleciona um trecho.");
        }
        if !self.armed {
            self.armed = true;
            return Err("Volta a carregar em Apagar para confirmar.");
        }
        self.entries
            .copy_within(self.selected + 1..self.len, self.selected);
        self.len -= 1;
        self.entries[self.len] = EMPTY;
        self.name.clear();
        self.selected = self.selected.min(self.len.saturating_sub(1));
        self.armed = false;
        if self.len > 0 {
            self.select(self.selected);
        }
        Ok(())
    }
    pub fn text(&self) -> Result<&[u8], &'static str> {
        if self.selected >= self.len {
            Err("Seleciona um trecho.")
        } else {
            Ok(self.entries[self.selected].text.value())
        }
    }
    pub fn insert(&self, n: &mut Notes) -> Result<(), &'static str> {
        Seal::capture(n, n.notebook.active)?.writable(n)?;
        n.apply_bytes(self.text()?, false)
    }
}
