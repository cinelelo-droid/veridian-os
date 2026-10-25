//! Bounded placement transactions. Undo/redo refuses changes made outside its chain.
use crate::session::{Arrangement, Session};
#[derive(Clone, Copy)]
pub struct Plan {
    pub before: Arrangement,
    pub after: Arrangement,
    pub version: u64,
    pub kind: u8,
}
#[derive(Clone, Copy)]
pub struct Record {
    pub id: u64,
    pub kind: u8,
    pub before: Arrangement,
    pub after: Arrangement,
}
pub struct History {
    pub entries: [Option<Record>; 4],
    pub len: usize,
    pub cursor: usize,
    pub version: u64,
    pub next: u64,
}
pub fn label(kind: u8) -> &'static [u8] {
    match kind {
        1 => b"Vistas",
        2 => b"Mover em lote",
        3 => b"Foco",
        4 => b"Importar layout",
        5 => b"Desfazer",
        6 => b"Refazer",
        _ => b"Disposicao",
    }
}
impl History {
    pub const fn new() -> Self {
        Self {
            entries: [None; 4],
            len: 0,
            cursor: 0,
            version: 0,
            next: 1,
        }
    }
    pub fn plan(&self, s: &Session, after: Arrangement, kind: u8) -> Result<Plan, &'static str> {
        let before = s.capture_arrangement();
        if before == after {
            return Err("Sem alteracoes na disposicao.");
        }
        Ok(Plan {
            before,
            after,
            version: self.version,
            kind,
        })
    }
    pub fn travel(&self, s: &Session, redo: bool) -> Result<Plan, &'static str> {
        let at = if redo {
            if self.cursor == self.len {
                return Err("Sem disposicao para refazer.");
            }
            self.cursor
        } else {
            self.cursor
                .checked_sub(1)
                .ok_or("Sem disposicao para desfazer.")?
        };
        let r = self.entries[at].unwrap();
        let expected = if redo { r.before } else { r.after };
        if s.capture_arrangement() != expected {
            return Err("O ambiente mudou fora deste historico; nada foi alterado.");
        }
        self.plan(
            s,
            if redo { r.after } else { r.before },
            if redo { 6 } else { 5 },
        )
    }
    #[inline(never)]
    pub fn apply(&mut self, s: &mut Session, p: Plan) -> Result<(), &'static str> {
        if p.version != self.version || p.before != s.capture_arrangement() {
            return Err("O ambiente mudou; prepara novamente o plano.");
        }
        let version = self
            .version
            .checked_add(1)
            .ok_or("Revisoes de disposicao esgotadas.")?;
        let mut next = self.next;
        match p.kind {
            1..=4 => {
                next = self
                    .next
                    .checked_add(1)
                    .ok_or("Identidades do historico esgotadas.")?;
            }
            5 | 6 => {
                let expected = self.travel(s, p.kind == 6)?;
                if expected.after != p.after {
                    return Err("Plano do historico indisponivel.");
                }
            }
            _ => return Err("Tipo de plano indisponivel."),
        }
        if p.before == p.after {
            return Err("Sem alteracoes na disposicao.");
        }
        s.restore_arrangement(&p.after)?;
        match p.kind {
            5 => self.cursor -= 1,
            6 => self.cursor += 1,
            _ => {
                self.len = self.cursor;
                if self.len == 4 {
                    self.entries.copy_within(1..4, 0);
                    self.len -= 1;
                }
                self.entries[self.len] = Some(Record {
                    id: self.next,
                    kind: p.kind,
                    before: p.before,
                    after: p.after,
                });
                self.len += 1;
                self.cursor = self.len;
                self.next = next;
                self.entries[self.len..].fill(None);
            }
        }
        self.version = version;
        Ok(())
    }
    pub fn clear(&mut self) -> Result<(), &'static str> {
        let version = self
            .version
            .checked_add(1)
            .ok_or("Revisoes de disposicao esgotadas.")?;
        self.entries.fill(None);
        self.len = 0;
        self.cursor = 0;
        self.version = version;
        Ok(())
    }
}
