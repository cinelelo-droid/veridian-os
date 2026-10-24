//! Bounded delimiter navigation, not a language parser or executor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub open: u16,
    pub close: u16,
    pub byte: u8,
}
const EMPTY: Pair = Pair {
    open: 0,
    close: 0,
    byte: 0,
};
pub struct Scan {
    pub pairs: [Pair; 64],
    pub len: usize,
    pub error: Option<(usize, &'static str)>,
}
impl Scan {
    pub const fn new() -> Self {
        Self {
            pairs: [EMPTY; 64],
            len: 0,
            error: None,
        }
    }
    pub fn count(&self) -> usize {
        if self.error.is_some() { 1 } else { self.len }
    }
    pub fn at(&self, i: usize, closing: bool) -> Option<usize> {
        if let Some((at, _)) = self.error {
            return (i == 0).then_some(at);
        }
        self.pairs
            .get(i)
            .filter(|_| i < self.len)
            .map(|p| usize::from(if closing { p.close } else { p.open }))
    }
}
#[inline(never)]
pub fn scan(b: &[u8], code: bool, out: &mut Scan) {
    out.len = 0;
    out.error = None;
    if b.len() > 1024 {
        out.error = Some((0, "Nota acima de 1024 bytes; analise recusada."));
        return;
    }
    let mut stack = [EMPTY; 32];
    let mut depth = 0;
    let mut at = 0;
    let mut quote = 0;
    let mut quote_at = 0;
    let mut escaped = false;
    let result = (|| {
        while at < b.len() {
            let c = b[at];
            if quote != 0 {
                if escaped {
                    escaped = false;
                } else if c == b'\\' {
                    escaped = true;
                } else if c == quote {
                    quote = 0;
                }
                at += 1;
                continue;
            }
            if c == b'"' || code && c == b'\'' {
                quote = c;
                quote_at = at;
                at += 1;
                continue;
            }
            if code && (c == b'#' || b[at..].starts_with(b"//") || b[at..].starts_with(b"--")) {
                while at < b.len() && b[at] != b'\n' {
                    at += 1;
                }
                continue;
            }
            if code && b[at..].starts_with(b"/*") {
                let start = at;
                at += 2;
                while at + 1 < b.len() && !b[at..].starts_with(b"*/") {
                    at += 1;
                }
                if at + 1 == b.len() || at == b.len() {
                    return Err((start, "Comentario de bloco por fechar."));
                }
                at += 2;
                continue;
            }
            if b"([{".contains(&c) {
                if depth == 32 {
                    return Err((at, "Limite de 32 niveis de delimitadores."));
                }
                stack[depth] = Pair {
                    open: at as u16,
                    close: 0,
                    byte: c,
                };
                depth += 1;
            } else if b")]}".contains(&c) {
                let expected = match c {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if depth == 0 || stack[depth - 1].byte != expected {
                    return Err((at, "Fecho sem abertura compativel."));
                }
                if out.len == 64 {
                    return Err((at, "Limite de 64 pares; analise recusada."));
                }
                depth -= 1;
                let pair = Pair {
                    close: at as u16,
                    ..stack[depth]
                };
                let mut pos = out.len;
                while pos > 0 && out.pairs[pos - 1].open > pair.open {
                    out.pairs[pos] = out.pairs[pos - 1];
                    pos -= 1;
                }
                out.pairs[pos] = pair;
                out.len += 1;
            }
            at += 1;
        }
        if quote != 0 {
            return Err((quote_at, "Texto entre aspas por fechar."));
        }
        if depth != 0 {
            return Err((
                usize::from(stack[depth - 1].open),
                "Delimitador por fechar.",
            ));
        }
        Ok(())
    })();
    if let Err(e) = result {
        out.len = 0;
        out.error = Some(e);
    }
}
