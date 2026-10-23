//! Bounded command and output references. IDs never wrap or silently retarget.
use crate::buffer::Buffer;
pub const CAP: usize = 8;
pub fn valid_command(b: &[u8]) -> bool {
    !b.is_empty()
        && b.len() <= 64
        && b.iter().all(|c| (32..=126).contains(c))
        && b.iter().any(|c| *c != b' ')
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub name: Buffer<24>,
    pub command: Buffer<64>,
}
#[derive(Clone, Copy)]
pub struct Commands {
    pub rows: [Option<Entry>; CAP],
    pub len: usize,
    pub next: u64,
    pub generation: u64,
}
impl Commands {
    pub const fn new() -> Self {
        Self {
            rows: [None; CAP],
            len: 0,
            next: 1,
            generation: 0,
        }
    }
    pub fn by_id(&self, id: u64) -> Option<&Entry> {
        self.rows[..self.len].iter().flatten().find(|e| e.id == id)
    }
    pub fn save(
        &mut self,
        name: &[u8],
        command: &[u8],
        replace: Option<u64>,
    ) -> Result<u64, &'static str> {
        if name.is_empty()
            || name.len() > 24
            || name.iter().all(|c| *c == b' ')
            || name.iter().any(|c| !(32..=126).contains(c))
        {
            return Err("Nome: 1 a 24 caracteres visiveis.");
        }
        if !valid_command(command) {
            return Err("Comando: 1 a 64 caracteres ASCII, sem Enter.");
        }
        let at = if let Some(id) = replace {
            self.rows[..self.len]
                .iter()
                .position(|e| e.is_some_and(|e| e.id == id))
                .ok_or("O comando foi retirado.")?
        } else {
            if self.len == CAP {
                return Err("Biblioteca cheia: oito comandos.");
            }
            self.len
        };
        let id = replace.unwrap_or(self.next);
        let next = if replace.is_some() {
            self.next
        } else {
            self.next
                .checked_add(1)
                .ok_or("Identidades de comandos esgotadas.")?
        };
        let mut e = Entry {
            id,
            name: Buffer::new(),
            command: Buffer::new(),
        };
        e.name.insert(name);
        e.command.insert(command);
        self.rows[at] = Some(e);
        self.len += usize::from(replace.is_none());
        self.next = next;
        self.generation = self.generation.wrapping_add(1);
        Ok(id)
    }
    pub fn record(&mut self, command: &[u8]) -> Result<(), &'static str> {
        if !valid_command(command) {
            return Err("Historico: apenas linhas completas ate 64 caracteres.");
        }
        if let Some(at) = self.rows[..self.len]
            .iter()
            .position(|e| e.is_some_and(|e| e.command.value() == command))
        {
            let e = self.rows[at];
            self.rows.copy_within(0..at, 1);
            self.rows[0] = e;
            self.generation = self.generation.wrapping_add(1);
            return Ok(());
        }
        let next = self
            .next
            .checked_add(1)
            .ok_or("Identidades de comandos esgotadas.")?;
        let mut e = Entry {
            id: self.next,
            name: Buffer::new(),
            command: Buffer::new(),
        };
        e.command.insert(command);
        self.rows.copy_within(0..CAP - 1, 1);
        self.rows[0] = Some(e);
        self.len = (self.len + 1).min(CAP);
        self.next = next;
        self.generation = self.generation.wrapping_add(1);
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let at = self.rows[..self.len]
            .iter()
            .position(|e| e.is_some_and(|e| e.id == id))
            .ok_or("O comando foi retirado.")?;
        self.rows.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.rows[self.len] = None;
        self.generation = self.generation.wrapping_add(1);
        Ok(())
    }
    pub fn clear(&mut self) {
        self.rows = [None; CAP];
        self.len = 0;
        self.generation = self.generation.wrapping_add(1);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub era: u64,
    pub number: u64,
}
#[derive(Clone, Copy)]
pub struct Mark {
    pub id: u64,
    pub name: Buffer<24>,
    pub row: Row,
}
pub struct Marks {
    pub rows: [Option<Mark>; 8],
    pub len: usize,
    pub next: u64,
}
impl Marks {
    pub const fn new() -> Self {
        Self {
            rows: [None; 8],
            len: 0,
            next: 1,
        }
    }
    pub fn add(&mut self, name: &[u8], row: Row) -> Result<(), &'static str> {
        if self.len == 8 {
            return Err("Limite de oito marcadores.");
        }
        if name.is_empty()
            || name.len() > 24
            || name.iter().all(|b| *b == b' ')
            || name.iter().any(|b| !(32..=126).contains(b))
        {
            return Err("Nome do marcador invalido.");
        }
        let next = self
            .next
            .checked_add(1)
            .ok_or("Identidades de marcadores esgotadas.")?;
        let mut m = Mark {
            id: self.next,
            name: Buffer::new(),
            row,
        };
        m.name.insert(name);
        self.rows[self.len] = Some(m);
        self.len += 1;
        self.next = next;
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let at = self.rows[..self.len]
            .iter()
            .position(|m| m.is_some_and(|m| m.id == id))
            .ok_or("Marcador retirado.")?;
        self.rows.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.rows[self.len] = None;
        Ok(())
    }
}
