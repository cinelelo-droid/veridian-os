//! Two-phase replacement over all four documents. No document changes during planning.
use crate::{
    buffer::Buffer,
    note_guard::{self, Seal},
    notes::Notes,
};
pub struct Replace {
    pub query: Buffer<64>,
    pub value: Buffer<128>,
    pub outputs: [Buffer<1024>; 4],
    pub seals: [Seal; 4],
    pub live: [bool; 4],
    pub matches: [usize; 4],
    pub changed: [bool; 4],
    pub ready: bool,
    pub case_sensitive: bool,
    pub value_focus: bool,
}
impl Replace {
    pub const fn new() -> Self {
        Self {
            query: Buffer::new(),
            value: Buffer::new(),
            outputs: [Buffer::new(); 4],
            seals: [Seal::EMPTY; 4],
            live: [false; 4],
            matches: [0; 4],
            changed: [false; 4],
            ready: false,
            case_sensitive: false,
            value_focus: false,
        }
    }
    pub fn total(&self) -> usize {
        self.matches.iter().sum()
    }
    pub fn plan(&mut self, n: &Notes) -> Result<(), &'static str> {
        self.ready = false;
        self.matches = [0; 4];
        self.changed = [false; 4];
        self.outputs.fill(Buffer::new());
        if self.query.len == 0 {
            return Err("Escreve o texto a procurar.");
        }
        if self
            .query
            .value()
            .iter()
            .chain(self.value.value())
            .any(|b| !(32..=126).contains(b))
        {
            return Err("Pesquisa e substituicao: ASCII numa linha.");
        }
        self.live = n.notebook.live;
        for i in 0..4 {
            if self.live[i] {
                self.seals[i] = Seal::capture(n, i)?;
                let bytes = note_guard::bytes(n, i);
                let out = &mut self.outputs[i];
                let mut at = 0;
                while at < bytes.len() {
                    let hit = bytes.get(at..at + self.query.len).is_some_and(|b| {
                        if self.case_sensitive {
                            b == self.query.value()
                        } else {
                            b.eq_ignore_ascii_case(self.query.value())
                        }
                    });
                    if hit {
                        if !out.insert(self.value.value()) {
                            return Err("Uma nota excederia 1024 bytes; nenhuma foi alterada.");
                        }
                        self.matches[i] += 1;
                        at += self.query.len;
                    } else {
                        if !out.insert(&bytes[at..at + 1]) {
                            return Err("Uma nota excederia 1024 bytes; nenhuma foi alterada.");
                        }
                        at += 1;
                    }
                }
                self.changed[i] = out.value() != bytes;
                if self.changed[i] {
                    self.seals[i].writable(n)?;
                }
            }
        }
        self.ready = true;
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Prepara primeiro a pre-visualizacao.");
        }
        if self.live != n.notebook.live {
            return Err("Os separadores mudaram; prepara novamente.");
        }
        for i in 0..4 {
            if self.live[i] {
                self.seals[i].check(n)?;
                if self.changed[i] {
                    self.seals[i].writable(n)?;
                }
            }
        }
        // Every fallible condition is validated above. The provider serializes events;
        // no I/O, allocation or callback can interleave this commit loop.
        let active = n.notebook.active;
        for i in 0..4 {
            if self.changed[i] {
                n.switch_tab(i).expect("preflighted live tab");
                n.apply_bytes(self.outputs[i].value(), true)
                    .expect("preflighted bounded replacement");
            }
        }
        n.switch_tab(active).expect("original live tab");
        self.ready = false;
        Ok(())
    }
}
