//! Immutable bounded file captures. Equal prefixes never imply equal full files.
use crate::{buffer::Buffer, file_preview::Data, files::Root};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub root: Root,
    pub name: [u8; 32],
}
pub struct Capture {
    pub identity: Identity,
    pub data: Data,
    pub present: bool,
}
impl Capture {
    const fn new() -> Self {
        Self {
            identity: Identity {
                root: Root::Disk,
                name: [0; 32],
            },
            data: Data::EMPTY,
            present: false,
        }
    }
    pub fn set(&mut self, identity: Identity, data: &Data) -> Result<(), &'static str> {
        if !data.valid() || data.error.is_some() {
            return Err("Espera por uma captura valida do ficheiro.");
        }
        self.identity = identity;
        self.data.bytes.fill(0);
        self.data.bytes[..data.len].copy_from_slice(&data.bytes[..data.len]);
        self.data.len = data.len;
        self.data.total = data.total;
        self.data.error = None;
        self.present = true;
        Ok(())
    }
    fn clear(&mut self) {
        self.data.bytes.fill(0);
        self.data.len = 0;
        self.data.total = 0;
        self.data.error = None;
        self.identity.name.fill(0);
        self.present = false;
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Empty,
    Equal,
    Different,
    PrefixEqual,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    pub offset: usize,
    pub left: Option<u8>,
    pub right: Option<u8>,
}
pub struct Comparison {
    pub left: Capture,
    pub right: Capture,
    pub selected: usize,
    pub report: Buffer<256>,
}
impl Comparison {
    pub const fn new() -> Self {
        Self {
            left: Capture::new(),
            right: Capture::new(),
            selected: 0,
            report: Buffer::new(),
        }
    }
    pub fn capture(&mut self, identity: Identity, data: &Data) -> Result<(), &'static str> {
        self.right.set(identity, data)?;
        if !self.left.present {
            self.left.set(identity, data)?;
        }
        self.selected = 0;
        Ok(())
    }
    pub fn pin(&mut self) -> Result<(), &'static str> {
        if !self.right.present {
            return Err("Abre primeiro um ficheiro.");
        }
        self.left.set(self.right.identity, &self.right.data)?;
        self.selected = 0;
        Ok(())
    }
    pub fn visit(&self, mut sink: impl FnMut(Difference)) -> usize {
        if !self.left.present || !self.right.present {
            return 0;
        }
        let (a, b) = (&self.left.data, &self.right.data);
        let mut n = 0;
        for offset in 0..a.len.max(b.len) {
            let left = if offset < a.len {
                Some(a.bytes[offset])
            } else {
                None
            };
            let right = if offset < b.len {
                Some(b.bytes[offset])
            } else {
                None
            };
            // A missing captured byte is unknown, unless that file is complete.
            if left.is_none() && a.total != a.len as u64
                || right.is_none() && b.total != b.len as u64
            {
                continue;
            }
            if left != right {
                sink(Difference {
                    offset,
                    left,
                    right,
                });
                n += 1;
            }
        }
        n
    }
    pub fn verdict(&self) -> Verdict {
        if !self.left.present || !self.right.present {
            return Verdict::Empty;
        }
        let (a, b) = (&self.left.data, &self.right.data);
        if a.total != b.total || self.visit(|_| {}) != 0 {
            Verdict::Different
        } else if a.total == a.len as u64 && b.total == b.len as u64 {
            Verdict::Equal
        } else {
            Verdict::PrefixEqual
        }
    }
    pub fn difference(&self, index: usize) -> Option<Difference> {
        let mut found = None;
        let mut n = 0;
        self.visit(|d| {
            if n == index {
                found = Some(d);
            }
            n += 1;
        });
        found
    }
    pub fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
        self.selected = 0;
        self.report.bytes.fill(0);
        self.report.clear();
    }
    pub fn make_report(&mut self) {
        self.report.clear();
        self.report.insert(b"Comparacao: ");
        self.report.insert(self.verdict_label());
        self.report.insert(b"\nA: ");
        self.report
            .insert(self.left.identity.root.path().as_bytes());
        self.report.insert(name(&self.left.identity.name));
        self.report.insert(b"\nB: ");
        self.report
            .insert(self.right.identity.root.path().as_bytes());
        self.report.insert(name(&self.right.identity.name));
        self.report.insert(b"\nDiferencas capturadas: ");
        let mut digits = [0; 20];
        self.report
            .insert(crate::files::number(self.visit(|_| {}) as u64, &mut digits));
        self.report
            .insert(b"\nA comparacao usa apenas as capturas indicadas.\n");
    }
    pub fn verdict_label(&self) -> &'static [u8] {
        match self.verdict() {
            Verdict::Empty => b"Abre dois ficheiros",
            Verdict::Equal => b"Conteudo completo igual",
            Verdict::Different => b"Ficheiros diferentes",
            Verdict::PrefixEqual => b"Prefixos iguais; resto desconhecido",
        }
    }
}
pub fn name(n: &[u8; 32]) -> &[u8] {
    &n[..n.iter().position(|&b| b == 0).unwrap_or(32)]
}
