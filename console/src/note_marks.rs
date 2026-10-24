//! Named references to exact note revisions. Retired references never retarget.
use crate::{buffer::Buffer, note_guard::Seal, notes::Notes};
#[derive(Clone, Copy)]
pub struct Mark {
    pub id: u64,
    pub name: Buffer<24>,
    pub source: Seal,
    pub offset: usize,
}
pub struct Marks {
    pub entries: [Option<Mark>; 8],
    pub len: usize,
    pub next: u64,
}
impl Marks {
    pub const fn new() -> Self {
        Self {
            entries: [None; 8],
            len: 0,
            next: 1,
        }
    }
    pub fn by_id(&self, id: u64) -> Option<&Mark> {
        self.entries[..self.len]
            .iter()
            .flatten()
            .find(|m| m.id == id)
    }
    pub fn save(
        &mut self,
        n: &Notes,
        name: &[u8],
        source: Seal,
        offset: usize,
        replace: Option<u64>,
    ) -> Result<u64, &'static str> {
        if source.label == u64::MAX || source.revision == u64::MAX {
            return Err("Identidades de notas esgotadas.");
        }
        source.check(n)?;
        if offset > crate::note_guard::bytes(n, source.tab).len() {
            return Err("Posicao fora da nota.");
        }
        if name.is_empty()
            || name.len() > 24
            || name.iter().all(|c| *c == b' ')
            || name.iter().any(|c| !(32..=126).contains(c))
        {
            return Err("Nome: 1 a 24 caracteres ASCII visiveis.");
        }
        let index = if let Some(id) = replace {
            self.entries[..self.len]
                .iter()
                .position(|m| m.is_some_and(|m| m.id == id))
                .ok_or("Marcador retirado.")?
        } else {
            if self.len == 8 {
                return Err("Limite de oito marcadores.");
            }
            self.len
        };
        let next = if replace.is_some() {
            self.next
        } else {
            self.next
                .checked_add(1)
                .ok_or("Identidades de marcadores esgotadas.")?
        };
        let id = replace.unwrap_or(self.next);
        let mut name_buf = Buffer::new();
        name_buf.insert(name);
        self.entries[index] = Some(Mark {
            id,
            name: name_buf,
            source,
            offset,
        });
        self.len += usize::from(replace.is_none());
        self.next = next;
        Ok(id)
    }
    pub fn remove(&mut self, id: u64) -> Result<(), &'static str> {
        let at = self.entries[..self.len]
            .iter()
            .position(|m| m.is_some_and(|m| m.id == id))
            .ok_or("Marcador retirado.")?;
        self.entries.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.entries[self.len] = None;
        Ok(())
    }
}
