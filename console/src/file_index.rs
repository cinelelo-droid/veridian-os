//! Complete directory observations from the existing, token-checked file browser.
//! References identify observed paths, not inodes. Contents and free space are unknown.
use crate::{
    file_places::Place,
    files::{MAX, Root, Row, Snapshot},
};
pub fn root_index(root: Root) -> usize {
    usize::from(root == Root::Ram)
}
pub fn scope(root: Root, filter: u8) -> bool {
    filter == 0 || filter == root_index(root) as u8 + 1
}
pub const ROOTS: [Root; 2] = [Root::Disk, Root::Ram];
#[derive(Clone, Copy)]
pub struct Entry {
    pub id: u64,
    pub row: Row,
}
impl Entry {
    pub const EMPTY: Self = Self {
        id: 0,
        row: Row::EMPTY,
    };
}
pub struct Listing {
    pub entries: [Entry; MAX],
    pub len: usize,
    pub ready: bool,
    pub sequence: u64,
    pub token: usize,
}
impl Listing {
    pub const fn new() -> Self {
        Self {
            entries: [Entry::EMPTY; MAX],
            len: 0,
            ready: false,
            sequence: 0,
            token: 0,
        }
    }
}
pub struct Index {
    pub current: [Listing; 2],
    pub base: [Listing; 2],
    pub base_ready: bool,
    pub epoch: u64,
    pub next: u64,
    pub errors: [Option<&'static str>; 2],
}
#[derive(Clone, Copy)]
pub struct Delta {
    pub place: Place,
    pub before: u64,
    pub after: u64,
    pub before_flags: u8,
    pub after_flags: u8,
    pub kind: u8,
}
pub fn flags(row: &Row) -> u8 {
    1 | u8::from(row.directory) * 2 | u8::from(row.executable) * 4
}
pub fn delta_name(kind: u8) -> &'static [u8] {
    match kind {
        1 => b"Novo",
        2 => b"Ausente",
        3 => b"Metadados",
        4 => b"Reobservado",
        _ => b"Desconhecido",
    }
}
fn equal(a: &Row, b: &Row) -> bool {
    a.name == b.name
        && a.size == b.size
        && a.directory == b.directory
        && a.executable == b.executable
}
fn find<'a>(listing: &'a Listing, name: &[u8; 32]) -> Option<&'a Entry> {
    listing.entries[..listing.len]
        .iter()
        .find(|r| r.row.name == *name)
}
pub fn query_valid(query: &[u8], filter: u8) -> Result<(), &'static str> {
    if filter > 2 || query.len() > 64 || query.iter().any(|b| !(32..=126).contains(b)) {
        return Err("Filtro ASCII ate 64 caracteres e ambito valido.");
    }
    let (mut min, mut max) = (0, u64::MAX);
    for term in query.split(|b| *b == b' ').filter(|s| !s.is_empty()) {
        if let Some(n) = term.strip_prefix(b"min:") {
            min = min
                .max(crate::preview_tools::unsigned(n).ok_or("min: exige um inteiro sem sinal.")?);
        } else if let Some(n) = term.strip_prefix(b"max:") {
            max = max
                .min(crate::preview_tools::unsigned(n).ok_or("max: exige um inteiro sem sinal.")?);
        } else if let Some(ext) = term.strip_prefix(b"ext:") {
            if ext.is_empty() || ext.contains(&b':') {
                return Err("ext: exige uma extensao literal.");
            }
        } else if let Some(t) = term.strip_prefix(b"type:") {
            if !matches!(t, b"file" | b"dir" | b"exec") {
                return Err("type: aceita file, dir ou exec.");
            }
        } else if term.contains(&b':') || term == b"!" {
            return Err("Termo de pesquisa desconhecido.");
        }
    }
    if min > max {
        return Err("O tamanho minimo excede o maximo.");
    }
    Ok(())
}
pub fn valid(root: Root, s: &Snapshot) -> Result<(), &'static str> {
    if let Some(e) = s.error {
        return Err(e);
    }
    if s.len > MAX {
        return Err("Listagem acima de 16 entradas.");
    }
    for (i, row) in s.rows[..s.len].iter().enumerate() {
        let n = row.name();
        if n.is_empty()
            || n.iter().any(|b| !(32..=126).contains(b))
            || row.name[n.len()..].iter().any(|b| *b != 0)
            || s.rows[..i].iter().any(|a| a.name == row.name)
        {
            return Err("Nomes repetidos ou invalidos na listagem.");
        }
        let mut path = [0; 36];
        path[..4].copy_from_slice(root.path().as_bytes());
        path[4..4 + n.len()].copy_from_slice(n);
        let text =
            core::str::from_utf8(&path[..4 + n.len()]).map_err(|_| "Nome de ficheiro invalido.")?;
        userland_rt::streams::path(text).map_err(|_| "Nome de ficheiro invalido.")?;
    }
    Ok(())
}
impl Index {
    pub const fn new() -> Self {
        Self {
            current: [const { Listing::new() }; 2],
            base: [const { Listing::new() }; 2],
            base_ready: false,
            epoch: 0,
            next: 1,
            errors: [None; 2],
        }
    }
    pub fn ready(&self) -> u8 {
        u8::from(self.current[0].ready) | u8::from(self.current[1].ready) * 2
    }
    #[inline(never)]
    pub fn observe(
        &mut self,
        root: Root,
        token: usize,
        s: &Snapshot,
    ) -> Result<bool, &'static str> {
        valid(root, s)?;
        if token == 0 {
            return Err("Leitura sem identidade de pedido.");
        }
        let i = root_index(root);
        let old = &self.current[i];
        if old.ready && old.token == token {
            if old.len == s.len
                && old.entries[..old.len]
                    .iter()
                    .zip(&s.rows[..s.len])
                    .all(|(a, b)| equal(&a.row, b))
            {
                return Ok(false);
            }
            return Err("O mesmo pedido apresentou listagens diferentes.");
        }
        let epoch = self
            .epoch
            .checked_add(1)
            .ok_or("Revisoes do indice esgotadas.")?;
        let sequence = old
            .sequence
            .checked_add(1)
            .ok_or("Sequencias de leitura esgotadas.")?;
        let mut ids = [0u64; MAX];
        let mut next = self.next;
        for (n, row) in s.rows[..s.len].iter().enumerate() {
            ids[n] = if let Some(e) = find(old, &row.name) {
                e.id
            } else {
                let id = next;
                next = next
                    .checked_add(1)
                    .ok_or("Referencias de ficheiros esgotadas.")?;
                id
            };
        }
        let current = &mut self.current[i];
        for n in 0..s.len {
            current.entries[n] = Entry {
                id: ids[n],
                row: s.rows[n],
            };
        }
        current.entries[s.len..].fill(Entry::EMPTY);
        current.len = s.len;
        current.sequence = sequence;
        current.token = token;
        current.ready = true;
        self.epoch = epoch;
        self.next = next;
        self.errors[i] = None;
        Ok(true)
    }
    pub fn lookup(&self, id: u64) -> Option<(Root, &Entry)> {
        ROOTS.iter().copied().find_map(|root| {
            self.current[root_index(root)].entries[..self.current[root_index(root)].len]
                .iter()
                .find(|e| e.id == id && id != 0)
                .map(|e| (root, e))
        })
    }
    pub fn at(&self, query: &[u8], filter: u8, n: usize) -> Option<(Root, &Entry)> {
        if query_valid(query, filter).is_err() {
            return None;
        }
        ROOTS
            .iter()
            .copied()
            .filter(|r| scope(*r, filter))
            .flat_map(|root| {
                self.current[root_index(root)].entries[..self.current[root_index(root)].len]
                    .iter()
                    .filter(move |e| crate::preview_tools::matches(&e.row, query))
                    .map(move |e| (root, e))
            })
            .nth(n)
    }
    pub fn count(&self, query: &[u8], filter: u8) -> usize {
        (0..32)
            .take_while(|n| self.at(query, filter, *n).is_some())
            .count()
    }
    pub fn pin(&mut self) -> Result<(), &'static str> {
        if self.ready() != 3 || self.errors.iter().any(Option::is_some) {
            return Err("Atualiza Disco e RAM antes de fixar a base.");
        }
        let epoch = self
            .epoch
            .checked_add(1)
            .ok_or("Revisoes do indice esgotadas.")?;
        for i in 0..2 {
            self.base[i]
                .entries
                .copy_from_slice(&self.current[i].entries);
            self.base[i].len = self.current[i].len;
            self.base[i].ready = true;
            self.base[i].sequence = self.current[i].sequence;
            self.base[i].token = self.current[i].token;
        }
        self.base_ready = true;
        self.epoch = epoch;
        Ok(())
    }
    pub fn clear_base(&mut self) -> Result<(), &'static str> {
        let next = self
            .epoch
            .checked_add(1)
            .ok_or("Revisoes do indice esgotadas.")?;
        self.base_ready = false;
        self.epoch = next;
        Ok(())
    }
    pub fn delta(&self, query: &[u8], filter: u8, n: usize) -> Option<Delta> {
        if !self.base_ready || query_valid(query, filter).is_err() {
            return None;
        }
        let mut count = 0;
        for root in ROOTS.into_iter().filter(|r| scope(*r, filter)) {
            let i = root_index(root);
            let (base, current) = (&self.base[i], &self.current[i]);
            for after in &current.entries[..current.len] {
                let before = find(base, &after.row.name);
                let kind = match before {
                    None => 1,
                    Some(b) if !equal(&b.row, &after.row) => 3,
                    Some(b) if b.id != after.id => 4,
                    _ => continue,
                };
                if !crate::preview_tools::matches(&after.row, query) {
                    continue;
                }
                if count == n {
                    return Some(Delta {
                        place: Place {
                            root,
                            name: after.row.name,
                        },
                        before: before.map_or(0, |e| e.row.size),
                        after: after.row.size,
                        before_flags: before.map_or(0, |e| flags(&e.row)),
                        after_flags: flags(&after.row),
                        kind,
                    });
                }
                count += 1;
            }
            for before in &base.entries[..base.len] {
                if find(current, &before.row.name).is_none()
                    && crate::preview_tools::matches(&before.row, query)
                {
                    if count == n {
                        return Some(Delta {
                            place: Place {
                                root,
                                name: before.row.name,
                            },
                            before: before.row.size,
                            after: 0,
                            before_flags: flags(&before.row),
                            after_flags: 0,
                            kind: 2,
                        });
                    }
                    count += 1;
                }
            }
        }
        None
    }
    pub fn delta_count(&self, q: &[u8], filter: u8) -> usize {
        (0..64)
            .take_while(|n| self.delta(q, filter, *n).is_some())
            .count()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Totals {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
    pub executable: u64,
}
impl Totals {
    pub const EMPTY: Self = Self {
        files: 0,
        directories: 0,
        bytes: 0,
        executable: 0,
    };
}
pub fn category(row: &Row) -> usize {
    if row.directory {
        return 0;
    }
    if row.executable {
        return 1;
    }
    let ext = row.name().rsplit(|b| *b == b'.').next().unwrap_or(&[]);
    if row.name().contains(&b'.')
        && [b"txt".as_slice(), b"md"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    {
        2
    } else if row.name().contains(&b'.')
        && [b"csv".as_slice(), b"json"]
            .iter()
            .any(|e| ext.eq_ignore_ascii_case(e))
    {
        3
    } else {
        4
    }
}
pub const CATEGORIES: [&[u8]; 5] = [
    b"Diretorios",
    b"Executaveis",
    b".txt / .md",
    b".csv / .json",
    b"Outros",
];
pub fn totals(
    index: &Index,
    q: &[u8],
    filter: u8,
    bucket: Option<usize>,
) -> Result<Totals, &'static str> {
    query_valid(q, filter)?;
    let mut t = Totals::EMPTY;
    for n in 0..index.count(q, filter) {
        let (_, e) = index.at(q, filter, n).unwrap();
        if bucket.is_some_and(|b| category(&e.row) != b) {
            continue;
        }
        if e.row.directory {
            t.directories += 1;
        } else {
            t.files += 1;
            t.executable += u64::from(e.row.executable);
            t.bytes = t
                .bytes
                .checked_add(e.row.size)
                .ok_or("Soma dos tamanhos excede 64 bits.")?;
        }
    }
    Ok(t)
}
/// floor(value*256/total), without wide multiplication or overflow.
pub fn bar(value: u64, total: u64) -> usize {
    if total == 0 {
        return 0;
    }
    if value >= total {
        return 256;
    }
    let (mut remainder, mut width) = (value, 0);
    for _ in 0..8 {
        width *= 2;
        if remainder >= total - remainder {
            remainder -= total - remainder;
            width += 1;
        } else {
            remainder *= 2;
        }
    }
    width
}
