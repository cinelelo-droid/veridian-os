//! Four metadata-only jobs share the existing exclusive document worker.
use crate::{
    document_ops::{Completion, Kind, Outcome},
    file_copy::Source,
    note_guard::Seal,
    notes::Notes,
};
pub const CAPACITY: usize = 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Save(Seal),
    Copy(Source),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}
#[derive(Clone, Copy)]
pub struct Item {
    pub operation: Operation,
    pub destination: [u8; 32],
    pub bytes: u64,
    pub state: State,
    pub detail: Option<&'static str>,
}
impl Item {
    pub const EMPTY: Self = Self {
        operation: Operation::Save(Seal::EMPTY),
        destination: [0; 32],
        bytes: 0,
        state: State::Cancelled,
        detail: None,
    };
    pub fn kind(&self) -> Kind {
        match self.operation {
            Operation::Save(_) => Kind::Save,
            Operation::Copy(s) => Kind::Copy(s),
        }
    }
    pub fn revision(&self) -> u64 {
        match self.operation {
            Operation::Save(s) => s.revision,
            _ => 0,
        }
    }
}
pub struct Queue {
    pub items: [Item; CAPACITY],
    pub len: usize,
    pub token: Option<usize>,
    pub current: usize,
    pub active: bool,
    pub paused: bool,
    pub generation: u64,
    pub status: Option<&'static str>,
}
impl Queue {
    pub const fn new() -> Self {
        Self {
            items: [Item::EMPTY; CAPACITY],
            len: 0,
            token: None,
            current: 0,
            active: false,
            paused: false,
            generation: 0,
            status: None,
        }
    }
    pub fn available(&self) -> Result<(), &'static str> {
        if self.token.is_some()
            || self.items[..self.len]
                .iter()
                .any(|j| j.state == State::Waiting)
        {
            Err("Termina ou cancela a fila antes de preparar outra.")
        } else {
            Ok(())
        }
    }
    pub fn pending(&self) -> Option<usize> {
        if !self.active || self.paused || self.token.is_some() {
            None
        } else {
            (0..self.len).find(|&i| self.items[i].state == State::Waiting)
        }
    }
    pub fn begin(&mut self) {
        self.items.fill(Item::EMPTY);
        self.len = 0;
        self.current = 0;
        self.token = None;
        self.active = false;
        self.paused = false;
        self.generation = self.generation.wrapping_add(1);
        self.status = Some("Plano pronto; Iniciar confirma a fila.");
    }
    pub fn resume(&mut self) {
        self.active = true;
        self.paused = false;
        self.status = Some("Fila ativa; falhas anteriores nao sao repetidas.");
        if self.token.is_none()
            && !self.items[..self.len]
                .iter()
                .any(|i| i.state == State::Waiting)
        {
            self.active = false;
            self.status = Some("Sem trabalhos por iniciar.");
        }
    }
    pub fn pause(&mut self) {
        self.paused = true;
        self.status = Some("Pausa entre operacoes; a atual termina normalmente.");
    }
    pub fn cancel(&mut self) {
        self.active = false;
        self.paused = false;
        for item in &mut self.items[..self.len] {
            if item.state == State::Waiting {
                item.state = State::Cancelled;
            }
        }
        self.status = Some("Por iniciar cancelados; a operacao atual e preservada.");
    }
    pub fn submitted(&mut self, i: usize, token: usize) {
        self.current = i;
        self.token = Some(token);
        self.items[i].state = State::Running;
        self.items[i].detail = None;
    }
    pub fn refuse(&mut self, i: usize, error: &'static str) {
        self.items[i].state = State::Failed;
        self.items[i].detail = Some(error);
        self.active = false;
        self.status = Some(error);
    }
    pub fn matches(&self, c: Completion) -> bool {
        let Some(token) = self.token else {
            return false;
        };
        let item = self.items[self.current];
        token == c.token
            && item.state == State::Running
            && item.kind() == c.kind
            && item.destination == c.name
            && item.revision() == c.revision
    }
    pub fn complete(&mut self, c: Completion) -> bool {
        if !self.accepts(c) {
            return false;
        }
        let item = &mut self.items[self.current];
        let outcome = match (item.kind(), c.outcome) {
            (Kind::Save, Outcome::Saved(n)) | (Kind::Copy(_), Outcome::Copied(n))
                if n == item.bytes =>
            {
                Ok(())
            }
            (Kind::Save, Outcome::SaveFailed(e)) => {
                Err(if e.creation == userland_rt::writer::Creation::NotCreated {
                    e.error.name()
                } else {
                    "Destino pode existir incompleto; verifica antes de agir."
                })
            }
            (Kind::Copy(_), Outcome::CopyFailed(e)) => Err(e.message()),
            _ => return false,
        };
        self.token = None;
        match outcome {
            Ok(()) => {
                item.state = State::Done;
                item.detail = Some("Concluido na RAM.");
            }
            Err(e) => {
                item.state = State::Failed;
                item.detail = Some(e);
                self.active = false;
            }
        }
        if self.token.is_none()
            && !self.items[..self.len]
                .iter()
                .any(|i| i.state == State::Waiting)
        {
            self.active = false;
        }
        self.status = Some(if outcome.is_ok() {
            "Operacao concluida; resultados na RAM."
        } else {
            "Fila parada por falha; continuar nao repete o trabalho."
        });
        true
    }
    pub fn accepts(&self, c: Completion) -> bool {
        self.matches(c)
            && match (self.items[self.current].kind(), c.outcome) {
                (Kind::Save, Outcome::Saved(n)) | (Kind::Copy(_), Outcome::Copied(n)) => {
                    n == self.items[self.current].bytes
                }
                (Kind::Save, Outcome::SaveFailed(_)) | (Kind::Copy(_), Outcome::CopyFailed(_)) => {
                    true
                }
                _ => false,
            }
    }
}
pub fn prefix(bytes: &[u8]) -> Result<(), &'static str> {
    if bytes.is_empty()
        || bytes.len() > 20
        || !bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
    {
        Err("Prefixo: 1 a 20 letras, numeros, ponto, - ou _.")
    } else {
        Ok(())
    }
}
pub fn destination(prefix: &[u8], tail: &[u8]) -> Result<[u8; 32], &'static str> {
    self::prefix(prefix)?;
    if prefix.len() + tail.len() > 32 {
        return Err("Nome de destino acima de 32 bytes.");
    }
    let mut name = [0; 32];
    name[..prefix.len()].copy_from_slice(prefix);
    name[prefix.len()..prefix.len() + tail.len()].copy_from_slice(tail);
    if !crate::recent_documents::valid_name(&name) {
        return Err("Nome de destino invalido.");
    }
    Ok(name)
}
pub fn pending(n: &Notes, tab: usize) -> Option<usize> {
    if tab == n.notebook.active {
        n.pending
    } else {
        n.notebook.slots[tab].pending
    }
}
#[inline(never)]
pub fn plan_notes(q: &mut Queue, n: &Notes, prefix: &[u8]) -> Result<(), &'static str> {
    q.available()?;
    self::prefix(prefix)?;
    for tab in 0..4 {
        if n.notebook.live[tab] {
            if pending(n, tab).is_some() {
                return Err("Espera pela gravacao de todas as notas.");
            }
            destination(prefix, &[b'-', b'1' + tab as u8, b'.', b't', b'x', b't'])?;
        }
    }
    q.begin();
    for tab in 0..4 {
        if n.notebook.live[tab] {
            let seal = Seal::capture(n, tab).unwrap();
            let destination =
                destination(prefix, &[b'-', b'1' + tab as u8, b'.', b't', b'x', b't']).unwrap();
            q.items[q.len] = Item {
                operation: Operation::Save(seal),
                destination,
                bytes: crate::note_guard::bytes(n, tab).len() as u64,
                state: State::Waiting,
                detail: None,
            };
            q.len += 1;
        }
    }
    Ok(())
}
#[inline(never)]
pub fn plan_copies(
    q: &mut Queue,
    sources: &[Option<Source>; 16],
    mask: u16,
    prefix: &[u8],
) -> Result<(), &'static str> {
    q.available()?;
    self::prefix(prefix)?;
    if mask == 0 || mask.count_ones() > CAPACITY as u32 {
        return Err("Escolhe entre um e quatro ficheiros.");
    }
    for i in 0..16 {
        if mask & (1 << i) != 0 {
            let source = sources[i].ok_or("Origem retirada; atualiza a captura.")?;
            if source.size > crate::file_copy::MAX as u64 {
                return Err("Cada copia admite ate 4096 bytes completos.");
            }
            if !crate::recent_documents::valid_name(&source.name) {
                return Err("Nome de origem invalido.");
            }
            let to = destination(prefix, crate::recent_documents::name(&source.name))?;
            if source.root == crate::files::Root::Ram && source.name == to {
                return Err("Origem e destino coincidem.");
            }
            for j in 0..i {
                if mask & (1 << j) != 0 && sources[j].is_some_and(|s| s.name == source.name) {
                    return Err("Os destinos repetem um nome.");
                }
            }
        }
    }
    q.begin();
    for i in 0..16 {
        if mask & (1 << i) != 0 {
            let source = sources[i].unwrap();
            q.items[q.len] = Item {
                operation: Operation::Copy(source),
                destination: destination(prefix, crate::recent_documents::name(&source.name))
                    .unwrap(),
                bytes: source.size,
                state: State::Waiting,
                detail: None,
            };
            q.len += 1;
        }
    }
    Ok(())
}
