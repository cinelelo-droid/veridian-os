//! Eight named queries with stable IDs. Contents are predicates, never copied files.
use crate::{buffer::Buffer, file_index::query_valid};
#[derive(Clone, Copy)]
pub struct Search {
    pub id: u64,
    pub name: Buffer<24>,
    pub query: Buffer<64>,
    pub scope: u8,
}
pub struct Library {
    pub entries: [Option<Search>; 8],
    pub len: usize,
    pub next: u64,
    pub version: u64,
}
impl Library {
    pub const fn new() -> Self {
        Self {
            entries: [None; 8],
            len: 0,
            next: 1,
            version: 0,
        }
    }
    pub fn at(&self, id: u64) -> Option<&Search> {
        self.entries[..self.len]
            .iter()
            .flatten()
            .find(|e| e.id == id)
    }
    fn valid(name: &[u8], query: &[u8], scope: u8) -> Result<(), &'static str> {
        if name.is_empty()
            || name.len() > 24
            || name.iter().all(|b| *b == b' ')
            || name.iter().any(|b| !(32..=126).contains(b))
        {
            return Err("Nome: 1 a 24 caracteres ASCII visiveis.");
        }
        query_valid(query, scope)
    }
    #[inline(never)]
    pub fn save(
        &mut self,
        name: &[u8],
        query: &[u8],
        scope: u8,
        replace: Option<u64>,
    ) -> Result<u64, &'static str> {
        Self::valid(name, query, scope)?;
        let version = self
            .version
            .checked_add(1)
            .ok_or("Revisoes de pesquisas esgotadas.")?;
        let (at, id, next) = if let Some(id) = replace {
            let at = self.entries[..self.len]
                .iter()
                .position(|e| e.is_some_and(|e| e.id == id))
                .ok_or("Pesquisa retirada; carrega novamente.")?;
            (at, id, self.next)
        } else {
            if self.len == 8 {
                return Err("Limite de oito pesquisas guardadas.");
            }
            let next = self
                .next
                .checked_add(1)
                .ok_or("Identidades de pesquisas esgotadas.")?;
            (self.len, self.next, next)
        };
        let mut entry = Search {
            id,
            name: Buffer::new(),
            query: Buffer::new(),
            scope,
        };
        entry.name.insert(name);
        entry.query.insert(query);
        self.entries[at] = Some(entry);
        if replace.is_none() {
            self.len += 1;
        }
        self.next = next;
        self.version = version;
        Ok(id)
    }
    #[inline(never)]
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let at = self.entries[..self.len]
            .iter()
            .position(|e| e.is_some_and(|e| e.id == id))
            .ok_or("Pesquisa retirada.")?;
        let version = self
            .version
            .checked_add(1)
            .ok_or("Revisoes de pesquisas esgotadas.")?;
        self.entries.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.entries[self.len] = None;
        self.version = version;
        Ok(())
    }
}
