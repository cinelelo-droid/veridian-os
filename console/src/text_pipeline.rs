//! Resident, staged text composition. Source identity is checked at commit time.
use crate::{buffer::Buffer, note_guard::Seal, notes::Notes};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Keep,
    Upper,
    Lower,
    Title,
}
impl Case {
    pub fn next(self) -> Self {
        match self {
            Self::Keep => Self::Upper,
            Self::Upper => Self::Lower,
            Self::Lower => Self::Title,
            Self::Title => Self::Keep,
        }
    }
    pub fn name(self) -> &'static [u8] {
        match self {
            Self::Keep => b"Manter caixa",
            Self::Upper => b"MAIUSCULAS",
            Self::Lower => b"minusculas",
            Self::Title => b"Iniciais de Palavras",
        }
    }
}
pub struct Pipeline {
    pub source: Buffer<1024>,
    pub output: Buffer<1024>,
    scratch: Buffer<1024>,
    seal: Seal,
    pub range: (usize, usize),
    pub case: Case,
    pub prefix: Buffer<24>,
    pub width: Buffer<3>,
    pub numbered: bool,
    pub focus: bool,
    pub ready: bool,
    pub top: usize,
}
fn put(out: &mut Buffer<1024>, b: &[u8]) -> Result<(), &'static str> {
    if out.insert(b) {
        Ok(())
    } else {
        Err("Resultado excede 1024 bytes; nota mantida.")
    }
}
impl Pipeline {
    pub const fn new() -> Self {
        Self {
            source: Buffer::new(),
            output: Buffer::new(),
            scratch: Buffer::new(),
            seal: Seal::EMPTY,
            range: (0, 0),
            case: Case::Keep,
            prefix: Buffer::new(),
            width: Buffer::new(),
            numbered: false,
            focus: false,
            ready: false,
            top: 0,
        }
    }
    pub fn load(&mut self, n: &Notes) -> Result<(), &'static str> {
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.source = n.document.text;
        self.range = n.selection().unwrap_or((0, self.source.len));
        self.invalidate();
        Ok(())
    }
    pub fn invalidate(&mut self) {
        self.ready = false;
        self.output.clear();
        self.top = 0;
    }
    pub fn prepare(&mut self) -> Result<(), &'static str> {
        self.invalidate();
        let result = self.build();
        if result.is_err() {
            self.output.clear();
            self.scratch.clear();
        } else {
            self.ready = true;
        }
        result
    }
    fn header(&mut self, line: usize) -> Result<usize, &'static str> {
        let start = self.scratch.len;
        put(&mut self.scratch, self.prefix.value())?;
        if self.numbered {
            crate::finance::number(&mut self.scratch, (line + 1) as u64);
            put(&mut self.scratch, b". ")?;
        }
        Ok(self.scratch.len - start)
    }
    #[inline(never)]
    fn build(&mut self) -> Result<(), &'static str> {
        let mut width = 0usize;
        for &b in self.width.value() {
            if !b.is_ascii_digit() {
                return Err("Largura: 0 ou 20 a 100 colunas.");
            }
            width = width * 10 + usize::from(b - b'0');
        }
        if width != 0 && !(20..=100).contains(&width) {
            return Err("Largura: 0 ou 20 a 100 colunas.");
        }
        if self.prefix.value().iter().any(|b| !(32..=126).contains(b)) {
            return Err("Prefixo ASCII imprimivel.");
        }
        self.scratch.clear();
        let (a, b) = self.range;
        if a > b || b > self.source.len {
            return Err("Selecao invalida.");
        }
        let end = if b > a && self.source.bytes[b - 1] == b'\n' {
            b - 1
        } else {
            b
        };
        let trailing = end < b;
        let mut start = a;
        let mut line = 0;
        while start <= end && a != b {
            let stop = (start..end)
                .find(|&i| self.source.bytes[i] == b'\n')
                .unwrap_or(end);
            let mut col = self.header(line)?;
            let mut word = true;
            if width > 0 && col >= width {
                return Err("Prefixo e numeracao nao cabem na largura.");
            }
            let mut i = start;
            while i < stop {
                if width > 0 && self.source.bytes[i] == b' ' {
                    let next = (i + 1..stop)
                        .find(|&j| self.source.bytes[j] != b' ')
                        .unwrap_or(stop);
                    let word_end = (next..stop)
                        .find(|&j| self.source.bytes[j] == b' ')
                        .unwrap_or(stop);
                    if col + (next - i) + (word_end - next) > width && next < stop {
                        put(&mut self.scratch, b"\n")?;
                        col = self.header(line)?;
                        i = next;
                        word = true;
                        continue;
                    }
                }
                if width > 0 && col >= width {
                    put(&mut self.scratch, b"\n")?;
                    col = self.header(line)?;
                }
                let v = self.source.bytes[i];
                let v = match self.case {
                    Case::Keep => v,
                    Case::Upper => v.to_ascii_uppercase(),
                    Case::Lower => v.to_ascii_lowercase(),
                    Case::Title => {
                        if word {
                            v.to_ascii_uppercase()
                        } else {
                            v.to_ascii_lowercase()
                        }
                    }
                };
                put(&mut self.scratch, &[v])?;
                col += 1;
                word = !v.is_ascii_alphanumeric();
                i += 1;
            }
            if stop < end || trailing {
                put(&mut self.scratch, b"\n")?;
            }
            line += 1;
            if stop == end {
                break;
            }
            start = stop + 1;
        }
        self.output = self.source;
        crate::note_guard::replace(&mut self.output, a, b, self.scratch.value())?;
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Prepara a pre-visualizacao antes de aplicar.");
        }
        crate::note_guard::apply(&mut self.seal, n, self.output.value())?;
        self.source = self.output;
        self.range = (0, self.source.len);
        self.invalidate();
        Ok(())
    }
}
