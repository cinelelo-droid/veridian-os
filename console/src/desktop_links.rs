//! Session shortcuts retain stable source identities, never copies of their payloads.
use crate::buffer::Buffer;
pub const CAPACITY: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Note,
    Clip,
    Recovery,
    Notice,
    App,
    Tool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub kind: Kind,
    pub slot: u8,
    pub identity: u64,
}
impl Target {
    pub const fn new(kind: Kind, slot: usize, identity: u64) -> Self {
        Self {
            kind,
            slot: slot as u8,
            identity,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Link {
    pub identity: u64,
    pub target: Target,
    pub name: Buffer<24>,
}
pub struct Library {
    pub entries: [Option<Link>; CAPACITY],
    pub len: usize,
    next: u64,
}
impl Library {
    pub const fn new() -> Self {
        Self {
            entries: [None; CAPACITY],
            len: 0,
            next: 0,
        }
    }
    pub fn find(&self, id: u64) -> Option<usize> {
        (0..self.len).find(|&i| self.entries[i].is_some_and(|e| e.identity == id))
    }
    pub fn add(&mut self, target: Target, label: &[u8]) -> Result<u64, &'static str> {
        if let Some(link) = self.entries.iter().flatten().find(|e| e.target == target) {
            return Ok(link.identity);
        }
        if self.len == CAPACITY {
            return Err("Atalhos: maximo de oito; remove um primeiro.");
        }
        let identity = self
            .next
            .checked_add(1)
            .ok_or("Identidades de atalhos esgotadas.")?;
        if label.iter().any(|b| !(32..=126).contains(b)) {
            return Err("Nome de origem invalido para um atalho.");
        }
        let mut name = Buffer::new();
        name.insert(&label[..label.len().min(24)]);
        if name.len == 0 || name.value().iter().all(|&b| b == b' ') {
            name.clear();
            name.insert(b"Atalho");
        }
        self.entries[self.len] = Some(Link {
            identity,
            target,
            name,
        });
        self.len += 1;
        self.next = identity;
        Ok(identity)
    }
    pub fn rename(&mut self, id: u64, name: &[u8]) -> Result<(), &'static str> {
        let i = self
            .find(id)
            .ok_or("Atalho retirado; seleciona novamente.")?;
        if name.is_empty()
            || name.len() > 24
            || name.iter().all(|&b| b == b' ')
            || name.iter().any(|b| !(32..=126).contains(b))
        {
            return Err("Nome: 1 a 24 caracteres ASCII visiveis.");
        }
        let link = self.entries[i].as_mut().unwrap();
        link.name.clear();
        link.name.insert(name);
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let i = self
            .find(id)
            .ok_or("Atalho retirado; seleciona novamente.")?;
        self.entries.copy_within(i + 1..self.len, i);
        self.len -= 1;
        self.entries[self.len] = None;
        Ok(())
    }
}
