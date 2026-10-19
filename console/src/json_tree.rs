//! Bounded RFC 8259 syntax inspection. Number spelling and string escapes are preserved.
use crate::{
    buffer::Buffer,
    note_guard::{self, Seal},
    notes::Notes,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    Array,
    String,
    Number,
    Bool,
    Null,
}
impl Kind {
    pub fn name(self) -> &'static [u8] {
        match self {
            Self::Object => b"objeto",
            Self::Array => b"lista",
            Self::String => b"texto",
            Self::Number => b"numero",
            Self::Bool => b"logico",
            Self::Null => b"null",
        }
    }
}
#[derive(Clone, Copy)]
pub struct Node {
    pub start: u16,
    pub end: u16,
    pub key: u16,
    pub key_end: u16,
    pub depth: u8,
    pub kind: Kind,
}
impl Node {
    const EMPTY: Self = Self {
        start: 0,
        end: 0,
        key: 0,
        key_end: 0,
        depth: 0,
        kind: Kind::Null,
    };
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    pub offset: usize,
    pub message: &'static str,
}
struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    nodes: &'a mut [Node; 96],
    len: usize,
}
impl Parser<'_> {
    fn err<T>(&self, message: &'static str) -> Result<T, Error> {
        Err(Error {
            offset: self.at,
            message,
        })
    }
    fn skip(&mut self) {
        while self
            .bytes
            .get(self.at)
            .is_some_and(|b| b" \t\r\n".contains(b))
        {
            self.at += 1;
        }
    }
    fn take(&mut self, b: u8) -> bool {
        if self.bytes.get(self.at) == Some(&b) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn hex4(&mut self) -> Result<u16, Error> {
        let mut v = 0;
        for _ in 0..4 {
            let Some(&b) = self.bytes.get(self.at) else {
                return self.err("Escape Unicode incompleto.");
            };
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return self.err("Escape Unicode invalido."),
            };
            v = v * 16 + u16::from(digit);
            self.at += 1;
        }
        Ok(v)
    }
    fn string(&mut self) -> Result<(), Error> {
        if !self.take(b'"') {
            return self.err("Esperava uma chave entre aspas.");
        }
        loop {
            let Some(&b) = self.bytes.get(self.at) else {
                return self.err("Texto sem aspas finais.");
            };
            self.at += 1;
            match b {
                b'"' => return Ok(()),
                b'\\' => {
                    let Some(&e) = self.bytes.get(self.at) else {
                        return self.err("Escape incompleto.");
                    };
                    self.at += 1;
                    match e {
                        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {}
                        b'u' => {
                            let h = self.hex4()?;
                            if (0xd800..=0xdbff).contains(&h) {
                                if !self.take(b'\\') || !self.take(b'u') {
                                    return self.err("Par Unicode incompleto.");
                                }
                                let l = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&l) {
                                    return self.err("Par Unicode invalido.");
                                }
                            } else if (0xdc00..=0xdfff).contains(&h) {
                                return self.err("Unicode baixo sem par.");
                            }
                        }
                        _ => return self.err("Escape JSON invalido."),
                    }
                }
                32..=126 => {}
                _ => return self.err("Usa ASCII ou escapes Unicode no texto JSON."),
            }
        }
    }
    fn number(&mut self) -> Result<(), Error> {
        self.take(b'-');
        if !self.take(b'0') {
            let Some(b'1'..=b'9') = self.bytes.get(self.at) else {
                return self.err("Numero JSON invalido.");
            };
            self.at += 1;
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
        }
        if self.take(b'.') {
            let start = self.at;
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
            if self.at == start {
                return self.err("Fracao incompleta.");
            }
        }
        if self.take(b'e') || self.take(b'E') {
            if !self.take(b'+') {
                self.take(b'-');
            }
            let start = self.at;
            while self.bytes.get(self.at).is_some_and(u8::is_ascii_digit) {
                self.at += 1;
            }
            if self.at == start {
                return self.err("Expoente incompleto.");
            }
        }
        Ok(())
    }
    fn atom(&mut self, depth: u8, key: (u16, u16)) -> Result<Option<usize>, Error> {
        self.skip();
        if depth > 16 {
            return self.err("Maximo de 16 niveis JSON.");
        }
        if self.len == 96 {
            return self.err("Maximo de 96 valores JSON.");
        }
        let start = self.at;
        let Some(&b) = self.bytes.get(self.at) else {
            return self.err("Esperava um valor JSON.");
        };
        let kind = match b {
            b'{' => Kind::Object,
            b'[' => Kind::Array,
            b'"' => Kind::String,
            b'-' | b'0'..=b'9' => Kind::Number,
            b't' | b'f' => Kind::Bool,
            b'n' => Kind::Null,
            _ => return self.err("Valor JSON invalido."),
        };
        let slot = self.len;
        self.len += 1;
        self.nodes[slot] = Node {
            start: start as u16,
            end: 0,
            key: key.0,
            key_end: key.1,
            depth,
            kind,
        };
        match kind {
            Kind::Object | Kind::Array => {
                self.at += 1;
                self.skip();
                let close = if kind == Kind::Object { b'}' } else { b']' };
                if !self.take(close) {
                    return Ok(Some(slot));
                }
            }
            Kind::String => self.string()?,
            Kind::Number => self.number()?,
            _ => {
                let literal = match b {
                    b't' => b"true" as &[u8],
                    b'f' => b"false",
                    _ => b"null",
                };
                if self.bytes.get(self.at..self.at + literal.len()) != Some(literal) {
                    return self.err("Literal JSON invalido.");
                }
                self.at += literal.len();
            }
        }
        self.nodes[slot].end = self.at as u16;
        Ok(None)
    }
    // Explicit bounded parent indices replace recursive parser calls on the
    // provider's one-page stack. The root has depth zero.
    #[inline(never)]
    fn value(&mut self) -> Result<(), Error> {
        let mut parents = [0usize; 17];
        let mut depth = 0usize;
        let mut key = (0, 0);
        loop {
            if let Some(slot) = self.atom(depth as u8, key)? {
                parents[depth] = slot;
                depth += 1;
                if depth > 16 {
                    return self.err("Maximo de 16 niveis JSON.");
                }
            } else {
                loop {
                    if depth == 0 {
                        return Ok(());
                    }
                    let slot = parents[depth - 1];
                    self.skip();
                    let close = if self.nodes[slot].kind == Kind::Object {
                        b'}'
                    } else {
                        b']'
                    };
                    if self.take(close) {
                        self.nodes[slot].end = self.at as u16;
                        depth -= 1;
                        continue;
                    }
                    if !self.take(b',') {
                        return self.err("Esperava virgula ou fecho.");
                    }
                    break;
                }
            }
            self.skip();
            key = (0, 0);
            if self.nodes[parents[depth - 1]].kind == Kind::Object {
                let start = self.at;
                self.string()?;
                key = (start as u16, self.at as u16);
                self.skip();
                if !self.take(b':') {
                    return self.err("Esperava dois pontos.");
                }
            }
        }
    }
}
pub fn parse(bytes: &[u8], nodes: &mut [Node; 96]) -> Result<usize, Error> {
    if bytes.len() > 1024 {
        return Err(Error {
            offset: 1024,
            message: "JSON: maximo de 1024 bytes.",
        });
    }
    let mut p = Parser {
        bytes,
        at: 0,
        nodes,
        len: 0,
    };
    p.value()?;
    p.skip();
    if p.at != bytes.len() {
        return p.err("Conteudo depois do valor JSON.");
    }
    Ok(p.len)
}
fn push(out: &mut Buffer<1024>, value: &[u8]) -> Result<(), &'static str> {
    if out.insert(value) {
        Ok(())
    } else {
        Err("Formatacao acima de 1024 bytes; nota mantida.")
    }
}
fn newline(out: &mut Buffer<1024>, depth: usize) -> Result<(), &'static str> {
    push(out, b"\n")?;
    for _ in 0..depth {
        push(out, b"  ")?;
    }
    Ok(())
}
pub struct Explorer {
    pub source: Buffer<1024>,
    pub output: Buffer<1024>,
    pub nodes: [Node; 96],
    pub len: usize,
    pub selected: usize,
    pub seal: Seal,
    pub error: Option<Error>,
    pub ready: bool,
    pub formatted: bool,
    pub preview: bool,
    pub top: usize,
}
impl Explorer {
    pub const fn new() -> Self {
        Self {
            source: Buffer::new(),
            output: Buffer::new(),
            nodes: [Node::EMPTY; 96],
            len: 0,
            selected: 0,
            seal: Seal::EMPTY,
            error: None,
            ready: false,
            formatted: false,
            preview: false,
            top: 0,
        }
    }
    pub fn load(&mut self, n: &Notes) -> Result<(), &'static str> {
        self.ready = false;
        self.formatted = false;
        self.preview = false;
        self.top = 0;
        self.error = None;
        self.output.clear();
        self.source = n.document.text;
        self.selected = 0;
        match parse(self.source.value(), &mut self.nodes) {
            Ok(len) => self.len = len,
            Err(e) => {
                self.len = 0;
                self.error = Some(e);
                return Err(e.message);
            }
        }
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.ready = true;
        Ok(())
    }
    pub fn value(&self, i: usize) -> &[u8] {
        let n = self.nodes[i];
        &self.source.bytes[n.start as usize..n.end as usize]
    }
    pub fn key(&self, i: usize) -> &[u8] {
        let n = self.nodes[i];
        &self.source.bytes[n.key as usize..n.key_end as usize]
    }
    pub fn format(&mut self, pretty: bool) -> Result<(), &'static str> {
        self.formatted = false;
        self.preview = false;
        self.output.clear();
        if !self.ready {
            return Err("Carrega primeiro JSON valido.");
        }
        let (mut at, mut depth, mut quoted, mut escaped) = (0, 0usize, false, false);
        let bytes = self.source.value();
        while at < bytes.len() {
            let b = bytes[at];
            at += 1;
            if quoted {
                push(&mut self.output, &[b])?;
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    quoted = false;
                }
                continue;
            }
            if b" \n\r\t".contains(&b) {
                continue;
            }
            if b == b'"' {
                quoted = true;
                push(&mut self.output, &[b])?;
                continue;
            }
            match b {
                b'{' | b'[' => {
                    push(&mut self.output, &[b])?;
                    depth += 1;
                    let next = bytes[at..].iter().find(|b| !b" \n\r\t".contains(b));
                    if pretty && next != Some(&if b == b'{' { b'}' } else { b']' }) {
                        newline(&mut self.output, depth)?;
                    }
                }
                b'}' | b']' => {
                    depth -= 1;
                    let prev = self.output.value().last();
                    if pretty && prev != Some(&if b == b'}' { b'{' } else { b'[' }) {
                        newline(&mut self.output, depth)?;
                    }
                    push(&mut self.output, &[b])?;
                }
                b',' => {
                    push(&mut self.output, b",")?;
                    if pretty {
                        newline(&mut self.output, depth)?;
                    }
                }
                b':' => push(&mut self.output, if pretty { b": " } else { b":" })?,
                _ => push(&mut self.output, &[b])?,
            }
        }
        self.formatted = true;
        self.preview = true;
        self.top = 0;
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        if !self.formatted {
            return Err("Prepara primeiro a formatacao.");
        }
        note_guard::apply(&mut self.seal, n, self.output.value())?;
        self.load(n)
    }
    pub fn reveal(&self, n: &mut Notes) -> Result<(), &'static str> {
        self.seal.check(n)?;
        if n.notebook.active != self.seal.tab || !self.ready {
            return Err("Abre a nota de origem.");
        }
        let node = self.nodes[self.selected];
        n.document.text.cursor = node.end as usize;
        n.anchor = Some(node.start as usize);
        n.document.reveal();
        Ok(())
    }
}
