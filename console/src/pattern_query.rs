//! Bounded line glob matcher: ? is one byte, * is zero or more, backslash quotes.
//! Dynamic programming visits at most 129 states per source byte. No recursion.
use crate::report_text::{self as text, Output};
#[derive(Clone, Copy)]
enum Token {
    Byte(u8),
    One,
    Many,
}
pub struct Hits {
    pub starts: [u16; 32],
    pub len: usize,
}
impl Hits {
    pub const fn new() -> Self {
        Self {
            starts: [0; 32],
            len: 0,
        }
    }
    pub fn build(
        &mut self,
        source: &[u8],
        pattern: &[u8],
        contains: bool,
        fold: bool,
        out: &mut Output,
    ) -> Result<(), &'static str> {
        self.len = 0;
        if pattern.is_empty() || pattern.len() > 128 {
            return Err("Escreve um padrao de 1 a 128 bytes.");
        }
        let mut tokens = [Token::One; 128];
        let (mut n, mut at) = (0, 0);
        while at < pattern.len() {
            let b = pattern[at];
            at += 1;
            tokens[n] = match b {
                b'?' => Token::One,
                b'*' => Token::Many,
                b'\\' => {
                    let b = *pattern.get(at).ok_or("Escape final incompleto.")?;
                    at += 1;
                    Token::Byte(b)
                }
                b => Token::Byte(b),
            };
            n += 1;
        }
        let mut offset = 0;
        for (line_no, line) in source.split(|&b| b == b'\n').enumerate() {
            let mut states = [false; 129];
            states[0] = true;
            closure(&mut states, &tokens[..n]);
            let mut found = contains && states[n];
            for &b in line {
                let mut next = [false; 129];
                next[0] = contains;
                for i in 0..n {
                    if states[i] {
                        match tokens[i] {
                            Token::Many => next[i] = true,
                            Token::One => next[i + 1] = true,
                            Token::Byte(v)
                                if if fold {
                                    v.eq_ignore_ascii_case(&b)
                                } else {
                                    v == b
                                } =>
                            {
                                next[i + 1] = true
                            }
                            _ => {}
                        }
                    }
                }
                closure(&mut next, &tokens[..n]);
                states = next;
                found |= contains && states[n];
            }
            if found || states[n] {
                if self.len == 32 {
                    return Err("Mais de 32 linhas encontradas; restringe o padrao.");
                }
                self.starts[self.len] = offset as u16;
                self.len += 1;
                text::number(out, (line_no + 1) as i64)?;
                text::push(out, b": ")?;
                text::push(out, line)?;
                text::push(out, b"\n")?;
            }
            offset += line.len() + 1;
        }
        if self.len == 0 {
            text::push(out, b"Sem linhas correspondentes.\n")?;
        }
        Ok(())
    }
}
fn closure(states: &mut [bool; 129], tokens: &[Token]) {
    for (i, t) in tokens.iter().enumerate() {
        if states[i] && matches!(t, Token::Many) {
            states[i + 1] = true;
        }
    }
}
