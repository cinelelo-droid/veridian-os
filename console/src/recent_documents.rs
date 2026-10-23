//! Successful file operations become bounded, stable references; never payload copies.
use crate::file_places::Place;
pub const CAPACITY: usize = 12;
pub const READER_NAMES: [&[u8]; 5] = [
    b"Notas",
    b"Markdown",
    b"Tabela CSV",
    b"Arvore JSON",
    b"Hexadecimal",
];
#[derive(Clone, Copy)]
pub struct Entry {
    pub id: u64,
    pub place: Place,
    pub bytes: u64,
    pub pinned: bool,
    pub reader: u8,
}
pub struct Library {
    pub entries: [Option<Entry>; CAPACITY],
    pub len: usize,
    next: u64,
    pub generation: u64,
}
pub fn name(raw: &[u8; 32]) -> &[u8] {
    &raw[..raw.iter().position(|&b| b == 0).unwrap_or(32)]
}
pub fn valid_name(raw: &[u8; 32]) -> bool {
    let n = name(raw);
    !n.is_empty()
        && n != b"."
        && n != b".."
        && raw[n.len()..].iter().all(|&b| b == 0)
        && n.iter()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
}
pub fn suggested(raw: &[u8; 32]) -> u8 {
    let n = name(raw);
    let ext = n.rsplit(|&b| b == b'.').next().unwrap_or(n);
    if ext.eq_ignore_ascii_case(b"md") {
        1
    } else if ext.eq_ignore_ascii_case(b"csv") {
        2
    } else if ext.eq_ignore_ascii_case(b"json") {
        3
    } else {
        0
    }
}
impl Library {
    pub const fn new() -> Self {
        Self {
            entries: [None; CAPACITY],
            len: 0,
            next: 0,
            generation: 0,
        }
    }
    pub fn find(&self, id: u64) -> Option<usize> {
        (0..self.len).find(|&i| self.entries[i].is_some_and(|e| e.id == id))
    }
    pub fn place(&self, place: Place) -> Option<Entry> {
        self.entries[..self.len]
            .iter()
            .flatten()
            .find(|e| e.place == place)
            .copied()
    }
    pub fn visit(&mut self, place: Place, bytes: u64) -> Result<u64, &'static str> {
        if !valid_name(&place.name) {
            return Err("Nome de ficheiro invalido.");
        }
        let existing = self.entries[..self.len]
            .iter()
            .position(|e| e.is_some_and(|e| e.place == place));
        let (at, mut entry) = if let Some(i) = existing {
            (i, self.entries[i].unwrap())
        } else {
            let i = if self.len < CAPACITY {
                self.len
            } else {
                (0..self.len)
                    .rev()
                    .find(|&i| !self.entries[i].unwrap().pinned)
                    .ok_or("Biblioteca cheia de documentos fixos.")?
            };
            let id = self
                .next
                .checked_add(1)
                .ok_or("Identidades de documentos esgotadas.")?;
            self.next = id;
            if self.len < CAPACITY {
                self.len += 1;
            }
            (
                i,
                Entry {
                    id,
                    place,
                    bytes,
                    pinned: false,
                    reader: suggested(&place.name),
                },
            )
        };
        entry.bytes = bytes;
        self.entries.copy_within(0..at, 1);
        self.entries[0] = Some(entry);
        self.generation = self.generation.wrapping_add(1);
        Ok(entry.id)
    }
    pub fn pin(&mut self, id: u64) -> Result<(), &'static str> {
        let i = self
            .find(id)
            .ok_or("Documento retirado; seleciona novamente.")?;
        self.entries[i].as_mut().unwrap().pinned ^= true;
        self.generation = self.generation.wrapping_add(1);
        Ok(())
    }
    pub fn reader(&mut self, id: u64) -> Result<(), &'static str> {
        let i = self
            .find(id)
            .ok_or("Documento retirado; seleciona novamente.")?;
        let e = self.entries[i].as_mut().unwrap();
        e.reader = (e.reader + 1) % 5;
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let i = self
            .find(id)
            .ok_or("Documento retirado; seleciona novamente.")?;
        self.entries.copy_within(i + 1..self.len, i);
        self.len -= 1;
        self.entries[self.len] = None;
        self.generation = self.generation.wrapping_add(1);
        Ok(())
    }
    pub fn clear_unpinned(&mut self) {
        let mut end = 0;
        for i in 0..self.len {
            if self.entries[i].unwrap().pinned {
                self.entries[end] = self.entries[i];
                end += 1;
            }
        }
        self.entries[end..].fill(None);
        self.len = end;
        self.generation = self.generation.wrapping_add(1);
    }
    pub fn matches(e: Entry, q: &[u8], pinned: bool) -> bool {
        (!pinned || e.pinned)
            && q.split(u8::is_ascii_whitespace)
                .filter(|q| !q.is_empty())
                .all(|q| {
                    [
                        name(&e.place.name),
                        e.place.root.path().as_bytes(),
                        READER_NAMES[e.reader as usize],
                    ]
                    .iter()
                    .any(|b| crate::desktop_hub::matches(b, q))
                })
    }
}
