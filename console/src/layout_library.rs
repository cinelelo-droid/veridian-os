//! Four named arrangements; applying never reconstructs an application model.
use crate::{
    buffer::Buffer,
    session::{Arrangement, Session},
};
#[derive(Clone, Copy)]
pub struct Saved {
    pub name: Buffer<24>,
    pub arrangement: Arrangement,
}
pub struct Layouts {
    pub entries: [Option<Saved>; 4],
    pub selected: usize,
    pub name: Buffer<24>,
    pub armed: u8,
}
impl Layouts {
    pub const fn new() -> Self {
        Self {
            entries: [None; 4],
            selected: 0,
            name: Buffer::new(),
            armed: 0,
        }
    }
    pub fn select(&mut self, i: usize) {
        if i < 4 {
            self.selected = i;
            self.armed = 0;
            self.name = self.entries[i].map(|e| e.name).unwrap_or(Buffer::new());
        }
    }
    fn valid_name(&self) -> Result<(), &'static str> {
        let b = self.name.value();
        if b.is_empty() || b.iter().all(|&c| c == b' ') || b.iter().any(|c| !(32..=126).contains(c))
        {
            return Err("Nome do layout: 1 a 24 caracteres ASCII visiveis.");
        }
        Ok(())
    }
    pub fn save(&mut self, s: &Session) -> Result<(), &'static str> {
        self.valid_name()?;
        if self.entries[self.selected].is_some() && self.armed != 1 {
            self.armed = 1;
            return Err("Volta a guardar para substituir este layout.");
        }
        self.entries[self.selected] = Some(Saved {
            name: self.name,
            arrangement: s.capture_arrangement(),
        });
        self.armed = 0;
        Ok(())
    }
    pub fn rename(&mut self) -> Result<(), &'static str> {
        self.valid_name()?;
        let e = self.entries[self.selected]
            .as_mut()
            .ok_or("Guarda primeiro um layout nesta posicao.")?;
        e.name = self.name;
        self.armed = 0;
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), &'static str> {
        if self.entries[self.selected].is_none() {
            return Err("Posicao vazia.");
        }
        if self.armed != 2 {
            self.armed = 2;
            return Err("Volta a apagar para confirmar.");
        }
        self.entries[self.selected] = None;
        self.name.clear();
        self.armed = 0;
        Ok(())
    }
    pub fn apply(&mut self, s: &mut Session) -> Result<(), &'static str> {
        let e = self.entries[self.selected]
            .as_ref()
            .ok_or("Seleciona um layout guardado.")?;
        s.restore_arrangement(&e.arrangement)?;
        self.armed = 0;
        Ok(())
    }
}
