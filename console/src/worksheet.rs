//! Sixteen checked integer cells; bounded dependency passes avoid recursive graphs.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Pending,
    Syntax,
    Overflow,
    Zero,
    Cycle,
}
impl Error {
    pub fn text(self) -> &'static [u8] {
        match self {
            Self::Pending => b"...",
            Self::Syntax => b"#SINTAXE",
            Self::Overflow => b"#LIMITE",
            Self::Zero => b"#DIV/0",
            Self::Cycle => b"#CICLO",
        }
    }
}
type Value = Result<i64, Error>;
struct Parser<'a> {
    b: &'a [u8],
    at: usize,
    values: &'a [Value; 16],
}
fn index(b: &[u8]) -> Option<usize> {
    if b.len() == 2
        && (b'A'..=b'D').contains(&b[0].to_ascii_uppercase())
        && (b'1'..=b'4').contains(&b[1])
    {
        Some(usize::from(b[1] - b'1') * 4 + usize::from(b[0].to_ascii_uppercase() - b'A'))
    } else {
        None
    }
}
impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.b.get(self.at) == Some(&b' ') {
            self.at += 1;
        }
        self.b.get(self.at).copied()
    }
    fn expr(&mut self, depth: u8) -> Value {
        let mut v = self.product(depth)?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.at += 1;
            let r = self.product(depth)?;
            v = if op == b'+' {
                v.checked_add(r)
            } else {
                v.checked_sub(r)
            }
            .ok_or(Error::Overflow)?;
        }
        Ok(v)
    }
    fn product(&mut self, depth: u8) -> Value {
        let mut v = self.atom(depth)?;
        while let Some(op @ (b'*' | b'/')) = self.peek() {
            self.at += 1;
            let r = self.atom(depth)?;
            if op == b'/' && r == 0 {
                return Err(Error::Zero);
            }
            v = if op == b'*' {
                v.checked_mul(r)
            } else {
                v.checked_div(r)
            }
            .ok_or(Error::Overflow)?;
        }
        Ok(v)
    }
    #[inline(never)]
    fn atom(&mut self, depth: u8) -> Value {
        let mut negative = false;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            negative ^= op == b'-';
            self.at += 1;
        }
        let value = if self.peek() == Some(b'(') {
            if depth >= 4 {
                return Err(Error::Syntax);
            }
            self.at += 1;
            let v = self.expr(depth + 1)?;
            if self.peek() != Some(b')') {
                return Err(Error::Syntax);
            }
            self.at += 1;
            v
        } else if self.peek().is_some_and(|v| v.is_ascii_alphabetic()) {
            let start = self.at;
            while self.b.get(self.at).is_some_and(u8::is_ascii_alphabetic) {
                self.at += 1;
            }
            let name = &self.b[start..self.at];
            if name.len() == 1 {
                self.at += 1;
                let cell = self
                    .b
                    .get(start..self.at)
                    .and_then(index)
                    .ok_or(Error::Syntax)?;
                self.values[cell]?
            } else {
                if ![b"SUM" as &[u8], b"MIN", b"MAX"]
                    .iter()
                    .any(|v| name.eq_ignore_ascii_case(v))
                    || self.peek() != Some(b'(')
                {
                    return Err(Error::Syntax);
                }
                self.at += 1;
                self.peek();
                let a = self
                    .b
                    .get(self.at..self.at + 2)
                    .and_then(index)
                    .ok_or(Error::Syntax)?;
                self.at += 2;
                if self.peek() != Some(b':') {
                    return Err(Error::Syntax);
                }
                self.at += 1;
                self.peek();
                let b = self
                    .b
                    .get(self.at..self.at + 2)
                    .and_then(index)
                    .ok_or(Error::Syntax)?;
                self.at += 2;
                if self.peek() != Some(b')') || a / 4 > b / 4 || a % 4 > b % 4 {
                    return Err(Error::Syntax);
                }
                self.at += 1;
                let mut v = None;
                for y in a / 4..=b / 4 {
                    for x in a % 4..=b % 4 {
                        let n = self.values[y * 4 + x]?;
                        v = Some(match v {
                            None => n,
                            Some(old) => {
                                if name.eq_ignore_ascii_case(b"SUM") {
                                    i64::checked_add(old, n).ok_or(Error::Overflow)?
                                } else if name.eq_ignore_ascii_case(b"MIN") {
                                    old.min(n)
                                } else {
                                    old.max(n)
                                }
                            }
                        });
                    }
                }
                v.ok_or(Error::Syntax)?
            }
        } else {
            let start = self.at;
            let mut v = 0u64;
            while let Some(d @ b'0'..=b'9') = self.b.get(self.at).copied() {
                v = v
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(u64::from(d - b'0')))
                    .ok_or(Error::Overflow)?;
                self.at += 1;
            }
            if start == self.at {
                return Err(Error::Syntax);
            }
            if negative && v == 1u64 << 63 {
                return Ok(i64::MIN);
            }
            i64::try_from(v).map_err(|_| Error::Overflow)?
        };
        if negative {
            value.checked_neg().ok_or(Error::Overflow)
        } else {
            Ok(value)
        }
    }
}
fn evaluate(b: &[u8], values: &[Value; 16]) -> Value {
    let b = b.strip_prefix(b"=").unwrap_or(b);
    if b.iter().all(|&v| v == b' ') {
        return Ok(0);
    }
    let mut p = Parser { b, at: 0, values };
    let v = p.expr(0)?;
    if p.peek().is_some() {
        Err(Error::Syntax)
    } else {
        Ok(v)
    }
}
pub struct Sheet {
    pub cells: [Buffer<32>; 16],
    pub values: [Value; 16],
    pub selected: usize,
    pub input: Buffer<32>,
    pub output: Buffer<1024>,
    pub formulas: bool,
    pub armed: u8,
}
impl Sheet {
    pub const fn new() -> Self {
        Self {
            cells: [Buffer::new(); 16],
            values: [Ok(0); 16],
            selected: 0,
            input: Buffer::new(),
            output: Buffer::new(),
            formulas: false,
            armed: 0,
        }
    }
    pub fn recalculate(&mut self) {
        self.values.fill(Err(Error::Pending));
        for _ in 0..16 {
            let mut changed = false;
            for i in 0..16 {
                if self.values[i] == Err(Error::Pending) {
                    let v = evaluate(self.cells[i].value(), &self.values);
                    if v != Err(Error::Pending) {
                        self.values[i] = v;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        for v in &mut self.values {
            if *v == Err(Error::Pending) {
                *v = Err(Error::Cycle);
            }
        }
    }
    pub fn select(&mut self, i: usize) {
        if i < 16 {
            self.selected = i;
            self.input = self.cells[i];
            self.armed = 0;
        }
    }
    pub fn commit(&mut self) -> Result<(), &'static str> {
        if self
            .input
            .value()
            .iter()
            .any(|b| !(32..=126).contains(b) || *b == b'|')
        {
            return Err("A celula admite ASCII; o separador | esta reservado.");
        }
        self.cells[self.selected] = self.input;
        self.armed = 0;
        self.recalculate();
        Ok(())
    }
    pub fn clear(&mut self) -> Result<(), &'static str> {
        if self.armed != 1 {
            self.armed = 1;
            return Err("Volta a carregar em Limpar para confirmar.");
        }
        self.cells.fill(Buffer::new());
        self.input.clear();
        self.armed = 0;
        self.recalculate();
        Ok(())
    }
    pub fn export(&mut self, formulas: bool) {
        self.output.clear();
        for i in 0..16 {
            if formulas {
                self.output.insert(self.cells[i].value());
            } else {
                match self.values[i] {
                    Ok(v) => {
                        let mut digits = [0; 21];
                        self.output
                            .insert(crate::calculator::number(v, &mut digits));
                    }
                    Err(e) => {
                        self.output.insert(e.text());
                    }
                }
            }
            self.output.insert(if i % 4 == 3 { b"\n" } else { b"|" });
        }
    }
    pub fn import(&mut self, b: &[u8]) -> Result<(), &'static str> {
        let body = b.strip_suffix(b"\n").unwrap_or(b);
        if body.split(|&v| v == b'\n').count() != 4 {
            return Err("Importa quatro linhas de quatro celulas separadas por |.");
        }
        for line in body.split(|&v| v == b'\n') {
            if line.split(|&v| v == b'|').count() != 4 {
                return Err("Cada linha precisa de quatro celulas.");
            }
            for c in line.split(|&v| v == b'|') {
                if c.len() > 32 || c.iter().any(|v| !(32..=126).contains(v)) {
                    return Err("Cada celula admite 32 caracteres ASCII.");
                }
            }
        }
        if self.cells.iter().any(|b| b.len > 0) && (self.armed != 2 || self.output.value() != b) {
            self.output.clear();
            self.output.insert(b);
            self.armed = 2;
            return Err("Importa de novo os mesmos dados para substituir a folha.");
        }
        for (i, c) in body.split(|&v| v == b'\n' || v == b'|').enumerate() {
            self.cells[i].clear();
            self.cells[i].insert(c);
        }
        self.select(0);
        self.recalculate();
        Ok(())
    }
}
