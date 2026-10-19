//! Strict, bounded data conversion. Drafts never mutate the source document.
use crate::{buffer::Buffer, note_guard::Seal, notes::Notes};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Base64,
    Hex,
    Url,
}
impl Format {
    pub fn next(self) -> Self {
        match self {
            Self::Base64 => Self::Hex,
            Self::Hex => Self::Url,
            Self::Url => Self::Base64,
        }
    }
    pub fn name(self) -> &'static [u8] {
        match self {
            Self::Base64 => b"Base64",
            Self::Hex => b"Hexadecimal",
            Self::Url => b"URL percentual",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    pub offset: usize,
    pub message: &'static str,
}
pub struct Codec {
    pub source: Buffer<1024>,
    pub output: Buffer<1024>,
    pub seal: Seal,
    pub format: Format,
    pub decode: bool,
    pub ready: bool,
    pub error: Option<Error>,
    pub top: usize,
}
impl Codec {
    pub const fn new() -> Self {
        Self {
            source: Buffer::new(),
            output: Buffer::new(),
            seal: Seal::EMPTY,
            format: Format::Base64,
            decode: false,
            ready: false,
            error: None,
            top: 0,
        }
    }
    pub fn load(&mut self, n: &Notes) -> Result<(), &'static str> {
        self.ready = false;
        self.error = None;
        self.output.clear();
        self.top = 0;
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.source.clear();
        self.source.insert(n.document.text.value());
        Ok(())
    }
    pub fn invalidate(&mut self) {
        self.ready = false;
        self.error = None;
        self.output.clear();
        self.top = 0;
    }
    #[inline(never)]
    pub fn convert(&mut self) -> Result<(), &'static str> {
        self.invalidate();
        match convert(
            self.source.value(),
            self.format,
            self.decode,
            &mut self.output,
        ) {
            Ok(()) => {
                self.ready = true;
                Ok(())
            }
            Err(e) => {
                self.output.clear();
                self.error = Some(e);
                Err(e.message)
            }
        }
    }
    pub fn textual(&self) -> bool {
        self.output
            .value()
            .iter()
            .all(|&b| b == b'\n' || (32..=126).contains(&b))
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Converte primeiro a origem.");
        }
        if !self.textual() {
            return Err("Saida binaria: inspecao apenas; Notas aceita texto ASCII.");
        }
        crate::note_guard::apply(&mut self.seal, n, self.output.value())
    }
}
const HEX: &[u8; 16] = b"0123456789ABCDEF";
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn fail(offset: usize, message: &'static str) -> Error {
    Error { offset, message }
}
fn emit(out: &mut Buffer<1024>, bytes: &[u8], at: usize) -> Result<(), Error> {
    if out.insert(bytes) {
        Ok(())
    } else {
        Err(fail(
            at,
            "Saida excede 1024 bytes; nenhum resultado aplicavel.",
        ))
    }
}
fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'A'..=b'F' => Some(b - b'A' + 10),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    }
}
fn sextet(b: u8) -> Option<u8> {
    B64.iter().position(|&x| x == b).map(|i| i as u8)
}
pub fn convert(
    src: &[u8],
    format: Format,
    decode: bool,
    out: &mut Buffer<1024>,
) -> Result<(), Error> {
    out.clear();
    let result = convert_inner(src, format, decode, out);
    if result.is_err() {
        out.clear();
    }
    result
}
#[inline(never)]
fn convert_inner(
    src: &[u8],
    format: Format,
    decode: bool,
    out: &mut Buffer<1024>,
) -> Result<(), Error> {
    match (format, decode) {
        (Format::Hex, false) => {
            for (i, &b) in src.iter().enumerate() {
                emit(out, &[HEX[(b >> 4) as usize], HEX[(b & 15) as usize]], i)?;
            }
        }
        (Format::Hex, true) => {
            let mut high = None;
            for (i, &b) in src.iter().enumerate() {
                if b.is_ascii_whitespace() {
                    continue;
                }
                let n = hex(b).ok_or(fail(i, "Digito hexadecimal invalido."))?;
                if let Some((h, _)) = high.take() {
                    emit(out, &[(h << 4) | n], i)?;
                } else {
                    high = Some((n, i));
                }
            }
            if let Some((_, i)) = high {
                return Err(fail(i, "Falta o segundo digito hexadecimal."));
            }
        }
        (Format::Url, false) => {
            for (i, &b) in src.iter().enumerate() {
                if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                    emit(out, &[b], i)?;
                } else {
                    emit(
                        out,
                        &[b'%', HEX[(b >> 4) as usize], HEX[(b & 15) as usize]],
                        i,
                    )?;
                }
            }
        }
        (Format::Url, true) => {
            let mut i = 0;
            while i < src.len() {
                if src[i] == b'%' {
                    let h = src
                        .get(i + 1)
                        .copied()
                        .and_then(hex)
                        .ok_or(fail(i, "Escape percentual incompleto ou invalido."))?;
                    let l = src
                        .get(i + 2)
                        .copied()
                        .and_then(hex)
                        .ok_or(fail(i, "Escape percentual incompleto ou invalido."))?;
                    emit(out, &[(h << 4) | l], i)?;
                    i += 3;
                } else {
                    emit(out, &src[i..i + 1], i)?;
                    i += 1;
                }
            }
        }
        (Format::Base64, false) => {
            for (i, chunk) in src.chunks(3).enumerate() {
                let a = chunk[0];
                let b = *chunk.get(1).unwrap_or(&0);
                let c = *chunk.get(2).unwrap_or(&0);
                emit(
                    out,
                    &[
                        B64[(a >> 2) as usize],
                        B64[(((a & 3) << 4) | (b >> 4)) as usize],
                        if chunk.len() > 1 {
                            B64[(((b & 15) << 2) | (c >> 6)) as usize]
                        } else {
                            b'='
                        },
                        if chunk.len() > 2 {
                            B64[(c & 63) as usize]
                        } else {
                            b'='
                        },
                    ],
                    i * 3,
                )?;
            }
        }
        (Format::Base64, true) => {
            if src.len() % 4 != 0 {
                return Err(fail(
                    src.len(),
                    "Base64 exige grupos de quatro e padding explicito.",
                ));
            }
            for (i, chunk) in src.chunks(4).enumerate() {
                let at = i * 4;
                let a = sextet(chunk[0]).ok_or(fail(at, "Simbolo Base64 invalido."))?;
                let b = sextet(chunk[1]).ok_or(fail(at + 1, "Simbolo Base64 invalido."))?;
                let pad = if chunk[2] == b'=' {
                    2
                } else if chunk[3] == b'=' {
                    1
                } else {
                    0
                };
                if pad != 0 && (at + 4 != src.len() || chunk[3] != b'=') {
                    return Err(fail(at + 2, "Padding Base64 fora do ultimo grupo."));
                }
                let c = if pad == 2 {
                    0
                } else {
                    sextet(chunk[2]).ok_or(fail(at + 2, "Simbolo Base64 invalido."))?
                };
                let d = if pad != 0 {
                    0
                } else {
                    sextet(chunk[3]).ok_or(fail(at + 3, "Simbolo Base64 invalido."))?
                };
                if (pad == 2 && b & 15 != 0) || (pad == 1 && c & 3 != 0) {
                    return Err(fail(at + 1, "Bits de padding Base64 nao canonicos."));
                }
                emit(out, &[(a << 2) | (b >> 4)], at)?;
                if pad < 2 {
                    emit(out, &[(b << 4) | (c >> 2)], at)?;
                }
                if pad == 0 {
                    emit(out, &[(c << 6) | d], at)?;
                }
            }
        }
    }
    Ok(())
}
