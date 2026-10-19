//! Eight session contacts. Import validates every row before replacing the book.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    pub name: Buffer<24>,
    pub email: Buffer<48>,
    pub phone: Buffer<24>,
}
impl Contact {
    pub const EMPTY: Self = Self {
        name: Buffer::new(),
        email: Buffer::new(),
        phone: Buffer::new(),
    };
}
pub struct Book {
    pub entries: [Contact; 8],
    pub len: usize,
    pub selected: usize,
    pub draft: Contact,
    pub query: Buffer<32>,
    pub focus: usize,
    pub editing: Option<usize>,
    pub armed: u8,
    pub output: Buffer<1024>,
}
fn validate(c: &Contact) -> Result<(), &'static str> {
    if c.name.len == 0 || c.name.value().iter().all(|&b| b == b' ') {
        return Err("O nome do contacto e obrigatorio.");
    }
    for b in [c.name.value(), c.email.value(), c.phone.value()] {
        if b.iter().any(|v| !(32..=126).contains(v) || *v == b'|') {
            return Err("Campos ASCII; o separador | esta reservado.");
        }
    }
    if c.email.len > 0 {
        let b = c.email.value();
        let p = b.iter().position(|&v| v == b'@');
        if b.contains(&b' ')
            || p.is_none_or(|p| p == 0 || p + 1 == b.len() || b[p + 1..].contains(&b'@'))
        {
            return Err("Email: usa uma parte antes e depois de @, sem espacos.");
        }
    }
    Ok(())
}
impl Book {
    pub const fn new() -> Self {
        Self {
            entries: [Contact::EMPTY; 8],
            len: 0,
            selected: 0,
            draft: Contact::EMPTY,
            query: Buffer::new(),
            focus: 0,
            editing: None,
            armed: 0,
            output: Buffer::new(),
        }
    }
    pub fn matches(&self, i: usize) -> bool {
        i < self.len
            && (self.query.len == 0
                || [
                    self.entries[i].name.value(),
                    self.entries[i].email.value(),
                    self.entries[i].phone.value(),
                ]
                .iter()
                .any(|b| {
                    b.windows(self.query.len)
                        .any(|s| s.eq_ignore_ascii_case(self.query.value()))
                }))
    }
    pub fn visible(&self) -> usize {
        (0..self.len).filter(|&i| self.matches(i)).count()
    }
    pub fn at(&self, row: usize) -> Option<usize> {
        (0..self.len).filter(|&i| self.matches(i)).nth(row)
    }
    pub fn fresh(&mut self) {
        self.draft = Contact::EMPTY;
        self.editing = None;
        self.focus = 0;
        self.armed = 0;
    }
    pub fn begin(&mut self) -> Result<(), &'static str> {
        if !self.matches(self.selected) {
            return Err("Seleciona um contacto visivel.");
        }
        self.draft = self.entries[self.selected];
        self.editing = Some(self.selected);
        self.focus = 0;
        self.armed = 0;
        Ok(())
    }
    pub fn save(&mut self) -> Result<(), &'static str> {
        validate(&self.draft)?;
        let i = self.editing.unwrap_or(self.len);
        if i >= 8 {
            return Err("Agenda cheia: oito contactos.");
        }
        if self.entries[..self.len]
            .iter()
            .enumerate()
            .any(|(j, c)| j != i && c.name.value().eq_ignore_ascii_case(self.draft.name.value()))
        {
            return Err("Ja existe esse nome; edita o contacto existente.");
        }
        self.entries[i] = self.draft;
        if i == self.len {
            self.len += 1;
        }
        self.selected = i;
        self.editing = Some(i);
        self.armed = 0;
        Ok(())
    }
    pub fn remove(&mut self) -> Result<(), &'static str> {
        if !self.matches(self.selected) {
            return Err("Seleciona um contacto visivel.");
        }
        if self.armed != 1 {
            self.armed = 1;
            return Err("Volta a carregar em Apagar para confirmar.");
        }
        self.entries
            .copy_within(self.selected + 1..self.len, self.selected);
        self.len -= 1;
        self.entries[self.len] = Contact::EMPTY;
        self.selected = self.selected.min(self.len.saturating_sub(1));
        self.fresh();
        Ok(())
    }
    pub fn export(&mut self) {
        self.output.clear();
        self.output.insert(b"VERIDIAN-CONTACTS 1\n");
        for c in &self.entries[..self.len] {
            self.output.insert(c.name.value());
            self.output.insert(b"|");
            self.output.insert(c.email.value());
            self.output.insert(b"|");
            self.output.insert(c.phone.value());
            self.output.insert(b"\n");
        }
    }
    #[inline(never)]
    pub fn import(&mut self, b: &[u8]) -> Result<(), &'static str> {
        fn row(b: &[u8]) -> Result<Contact, &'static str> {
            let mut f = b.split(|&v| v == b'|');
            let mut c = Contact::EMPTY;
            for dst in [&mut c.name as &mut dyn Field, &mut c.email, &mut c.phone] {
                if !dst.put(f.next().ok_or("Linha de contacto incompleta.")?) {
                    return Err("Campo de contacto demasiado longo.");
                }
            }
            if f.next().is_some() {
                return Err("Linha com campos a mais.");
            }
            validate(&c)?;
            Ok(c)
        }
        // First pass validates syntax, count and uniqueness without a large stack copy.
        let mut lines = b.split(|&v| v == b'\n');
        if lines.next() != Some(b"VERIDIAN-CONTACTS 1") {
            return Err("Formato de contactos desconhecido.");
        }
        let body = &b[b
            .iter()
            .position(|&v| v == b'\n')
            .map_or(b.len(), |i| i + 1)..];
        let body = body.strip_suffix(b"\n").unwrap_or(body);
        let mut count = 0;
        if !body.is_empty() {
            for (i, line) in body.split(|&v| v == b'\n').enumerate() {
                let c = row(line)?;
                if i >= 8 {
                    return Err("Importacao excede oito contactos.");
                }
                for old in body.split(|&v| v == b'\n').take(i) {
                    if row(old)?.name.value().eq_ignore_ascii_case(c.name.value()) {
                        return Err("Nomes repetidos na importacao.");
                    }
                }
                count += 1;
            }
        }
        if self.len > 0 && (self.armed != 2 || self.output.value() != b) {
            if b.len() > 1024 {
                return Err("Importacao excede 1024 bytes.");
            }
            self.output.clear();
            self.output.insert(b);
            self.armed = 2;
            return Err("Importar de novo os mesmos dados substitui os contactos.");
        }
        self.entries.fill(Contact::EMPTY);
        self.len = count;
        if count > 0 {
            for (i, line) in body.split(|&v| v == b'\n').enumerate() {
                self.entries[i] = row(line)?;
            }
        }
        self.query.clear();
        self.selected = 0;
        self.fresh();
        Ok(())
    }
}
trait Field {
    fn put(&mut self, b: &[u8]) -> bool;
}
impl<const N: usize> Field for Buffer<N> {
    fn put(&mut self, b: &[u8]) -> bool {
        self.insert(b)
    }
}
