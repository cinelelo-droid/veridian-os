//! Two-phase replacement over all four documents. No document changes during planning.
use crate::{
    buffer::Buffer,
    note_guard::{self, Seal},
    notes::Notes,
};
pub struct Replace {
    pub query: Buffer<64>,
    pub value: Buffer<128>,
    planned_query: Buffer<64>,
    planned_value: Buffer<128>,
    planned_case: bool,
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
            planned_query: Buffer::new(),
            planned_value: Buffer::new(),
            planned_case: false,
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
        self.planned_query = self.query;
        self.planned_value = self.value;
        self.planned_case = self.case_sensitive;
        self.live = n.notebook.live;
        for i in 0..4 {
            if self.live[i] {
                self.seals[i] = Seal::capture(n, i)?;
                let bytes = note_guard::bytes(n, i);
                let (matches, changed) = measure(
                    bytes,
                    self.planned_query.value(),
                    self.planned_value.value(),
                    self.planned_case,
                )?;
                self.matches[i] = matches;
                self.changed[i] = changed;
                if self.changed[i] {
                    self.seals[i].writable(n)?;
                }
            }
        }
        self.ready = true;
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        self.apply_with(n, &mut Buffer::new())
    }
    /// Reuse the panel scratch space; planning holds no resident output copies.
    pub fn apply_with(
        &mut self,
        n: &mut Notes,
        output: &mut Buffer<1024>,
    ) -> Result<(), &'static str> {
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
                render(
                    n.document.text.value(),
                    self.planned_query.value(),
                    self.planned_value.value(),
                    self.planned_case,
                    output,
                )
                .expect("preflighted replacement source");
                n.apply_bytes(output.value(), true)
                    .expect("preflighted bounded replacement");
            }
        }
        n.switch_tab(active).expect("original live tab");
        self.ready = false;
        Ok(())
    }
}

#[inline(never)]
fn measure(
    bytes: &[u8],
    query: &[u8],
    value: &[u8],
    case: bool,
) -> Result<(usize, bool), &'static str> {
    let mut at = 0;
    let mut size = bytes.len();
    let mut matches = 0;
    let mut changed = false;
    while at < bytes.len() {
        if hit(bytes, at, query, case) {
            size = size + value.len() - query.len();
            matches += 1;
            changed |= &bytes[at..at + query.len()] != value;
            at += query.len();
        } else {
            at += 1;
        }
    }
    if size > 1024 {
        return Err("Uma nota excederia 1024 bytes; nenhuma foi alterada.");
    }
    Ok((matches, changed))
}

fn hit(bytes: &[u8], at: usize, query: &[u8], case: bool) -> bool {
    bytes.get(at..at + query.len()).is_some_and(|b| {
        if case {
            b == query
        } else {
            b.eq_ignore_ascii_case(query)
        }
    })
}

#[inline(never)]
fn render(
    bytes: &[u8],
    query: &[u8],
    value: &[u8],
    case: bool,
    out: &mut Buffer<1024>,
) -> Result<usize, &'static str> {
    out.clear();
    let mut at = 0;
    let mut matches = 0;
    while at < bytes.len() {
        let hit = hit(bytes, at, query, case);
        let part = if hit { value } else { &bytes[at..at + 1] };
        if !out.insert(part) {
            return Err("Uma nota excederia 1024 bytes; nenhuma foi alterada.");
        }
        if hit {
            matches += 1;
            at += query.len();
        } else {
            at += 1;
        }
    }
    Ok(matches)
}
