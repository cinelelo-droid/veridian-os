//! Resident inactive drafts. A slot identity remains stable until its document closes.
use crate::{
    document::Document,
    document_ops::{Completion, Kind, Outcome},
    text_search::Search,
};
pub const CAPACITY: usize = crate::edit_history::DOCUMENTS;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Recovery,
    Full,
    Pending,
    Invalid,
}
impl Refusal {
    pub fn message(self) -> &'static str {
        match self {
            Self::Recovery => "Recuperacao indisponivel; documento mantido.",
            Self::Full => "Maximo de 4 notas abertas. Fecha um separador.",
            Self::Pending => "Espera pela gravacao deste documento.",
            Self::Invalid => "Separador indisponivel.",
        }
    }
}
pub struct Draft {
    pub document: Document,
    pub revision: u64,
    pub next_revision: u64,
    pub anchor: Option<usize>,
    pub search: Search,
    pub saved_revision: u64,
    pub name: [u8; 32],
    pub pending: Option<usize>,
    pub status: Option<&'static str>,
}
impl Draft {
    pub const fn new() -> Self {
        Self {
            document: Document::new(),
            revision: 1,
            next_revision: 1,
            anchor: None,
            search: Search::new(),
            saved_revision: 1,
            name: [0; 32],
            pending: None,
            status: None,
        }
    }
    pub fn dirty(&self) -> bool {
        self.revision != self.saved_revision
    }
    pub fn complete(&mut self, c: Completion) -> bool {
        complete(
            c,
            self.revision,
            &mut self.pending,
            &mut self.name,
            &mut self.saved_revision,
            &mut self.status,
        )
    }
}
/// Only inactive documents need storage here. The live document belongs to Notes.
/// Logical tab identities retain their indices while the three storage cells rotate.
pub struct DraftSlots {
    storage: [Draft; CAPACITY - 1],
    mapping: [u8; CAPACITY],
}
impl DraftSlots {
    const fn new() -> Self {
        Self {
            storage: [const { Draft::new() }; CAPACITY - 1],
            mapping: [255, 0, 1, 2],
        }
    }
    pub fn activate(&mut self, old: usize, next: usize) {
        self.mapping[old] = self.mapping[next];
        self.mapping[next] = 255;
    }
}
impl core::ops::Index<usize> for DraftSlots {
    type Output = Draft;
    fn index(&self, index: usize) -> &Draft {
        &self.storage[self.mapping[index] as usize]
    }
}
impl core::ops::IndexMut<usize> for DraftSlots {
    fn index_mut(&mut self, index: usize) -> &mut Draft {
        &mut self.storage[self.mapping[index] as usize]
    }
}
pub struct Notebook {
    pub slots: DraftSlots,
    pub live: [bool; CAPACITY],
    pub active: usize,
    pub labels: [u64; CAPACITY],
    pub next_label: u64,
}
impl Notebook {
    pub const fn new() -> Self {
        Self {
            slots: DraftSlots::new(),
            live: [true, false, false, false],
            active: 0,
            labels: [1, 0, 0, 0],
            next_label: 2,
        }
    }
    pub fn count(&self) -> usize {
        self.live.iter().filter(|&&v| v).count()
    }
    pub fn next(&self, reverse: bool) -> usize {
        for distance in 1..=CAPACITY {
            let i = (self.active
                + if reverse {
                    CAPACITY - distance
                } else {
                    distance
                })
                % CAPACITY;
            if self.live[i] {
                return i;
            }
        }
        self.active
    }
}
/// The transport has already checked full request identity. A pending token binds its draft.
pub fn complete(
    c: Completion,
    revision: u64,
    pending: &mut Option<usize>,
    name: &mut [u8; 32],
    saved_revision: &mut u64,
    status: &mut Option<&'static str>,
) -> bool {
    if c.kind != Kind::Save || *pending != Some(c.token) {
        return false;
    }
    *pending = None;
    *status = Some(match c.outcome {
        Outcome::Saved(_) => {
            *name = c.name;
            *saved_revision = c.revision;
            if revision != *saved_revision {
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
