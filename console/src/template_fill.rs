//! Strict named fields in {{name}} templates; all output is prepared separately.
use crate::report_text::{self as text, Output};
fn pair(field: &[u8]) -> Result<(&[u8], &[u8]), &'static str> {
    let at = field
        .iter()
        .position(|&b| b == b'=')
        .ok_or("Campos: nome=valor;outro=valor.")?;
    let key = &field[..at];
    if key.is_empty()
        || key.len() > 24
        || !key.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        || key[0].is_ascii_digit()
    {
        return Err("Nome de campo: letra ou _, ate 24 caracteres ASCII.");
    }
    Ok((key, &field[at + 1..]))
}
pub fn build(source: &[u8], fields: &[u8], out: &mut Output) -> Result<(), &'static str> {
    if fields.len() > 128 || fields.iter().any(|b| !(32..=126).contains(b)) {
        return Err("Campos: maximo de 128 caracteres ASCII.");
    }
    if !fields.is_empty() {
        for (i, field) in fields.split(|&b| b == b';').enumerate() {
            if i == 8 {
                return Err("Maximo de oito campos.");
            }
            let (key, _) = pair(field)?;
            for old in fields.split(|&b| b == b';').take(i) {
                if pair(old)?.0 == key {
                    return Err("Nome de campo repetido.");
                }
            }
        }
    }
    let mut at = 0;
    while at < source.len() {
        if source[at..].starts_with(b"{{") {
            let end = source[at + 2..]
                .windows(2)
                .position(|b| b == b"}}")
                .map(|n| n + at + 2)
                .ok_or("Variavel sem fecho }}.")?;
            let key = &source[at + 2..end];
            let mut value = None;
            if !fields.is_empty() {
                for field in fields.split(|&b| b == b';') {
                    let (k, v) = pair(field)?;
                    if k == key {
                        value = Some(v);
                        break;
                    }
                }
            }
            text::push(
                out,
                value.ok_or("Variavel sem valor; define todos os campos.")?,
            )?;
            at = end + 2;
        } else {
            text::push(out, &source[at..at + 1])?;
            at += 1;
        }
    }
    Ok(())
}
