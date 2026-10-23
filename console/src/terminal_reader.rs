//! Read-only terminal capture and a small literal command composer.
use crate::{buffer::Buffer, desktop::Desktop, terminal_memory::Row};
pub const PROGRAMS: [&[u8]; 6] = [b"echo", b"cat", b"stat", b"ls", b"wc", b"help"];
pub fn compose(program: usize, arg: &[u8], out: &mut Buffer<64>) -> Result<(), &'static str> {
    let p = *PROGRAMS.get(program).ok_or("Comando indisponivel.")?;
    if arg.len() > 40
        || arg
            .iter()
            .any(|b| !(32..=126).contains(b) || matches!(b, b'$' | b'\'' | b'"' | b'\\'))
    {
        return Err("Argumento: ate 40 caracteres; sem $, aspas ou contrabarra.");
    }
    if program != 0
        && arg
            .iter()
            .any(|b| b.is_ascii_whitespace() || b";|&()<>*?[]".contains(b))
    {
        return Err("Este comando admite um nome simples, sem espacos ou operadores.");
    }
    let need = p.len() + if arg.is_empty() { 0 } else { arg.len() + 3 };
    if need > 64 {
        return Err("Comando demasiado longo.");
    }
    out.clear();
    out.insert(p);
    if !arg.is_empty() {
        out.insert(b" '");
        out.insert(arg);
        out.insert(b"'");
    }
    Ok(())
}
pub fn range(b: &[u8], total: usize) -> Result<(usize, usize), &'static str> {
    let mut parts = b.split(u8::is_ascii_whitespace).filter(|p| !p.is_empty());
    fn number(b: &[u8]) -> Option<usize> {
        let mut n = 0usize;
        for c in b {
            if !c.is_ascii_digit() {
                return None;
            }
            n = n.checked_mul(10)?.checked_add((c - b'0') as usize)?;
        }
        Some(n)
    }
    let a = parts
        .next()
        .and_then(number)
        .ok_or("Linhas: inicio fim, a partir de 1.")?;
    let z = parts
        .next()
        .and_then(number)
        .ok_or("Linhas: indica inicio e fim.")?;
    if parts.next().is_some() || a == 0 || a > z || z > total {
        return Err("Intervalo fora do historico retido.");
    }
    Ok((a - 1, z))
}
#[derive(Clone, Copy)]
pub struct Capture {
    pub generation: u64,
    pub first: Row,
    pub start: usize,
    pub end: usize,
}
#[inline(never)]
pub fn capture(
    d: &Desktop,
    start: usize,
    end: usize,
    out: &mut Buffer<1024>,
) -> Result<Capture, &'static str> {
    if start >= end || end > d.terminal_rows() {
        return Err("Intervalo fora do historico retido.");
    }
    let generation = d
        .terminal_generation
        .ok_or("Identidades de saida esgotadas.")?;
    let first = d.terminal_token(start).ok_or("Linha indisponivel.")?;
    let mut size = 0usize;
    for i in start..end {
        let line = d.terminal_line(i).ok_or("Linha indisponivel.")?;
        size += line.iter().rposition(|b| *b != b' ').map_or(0, |p| p + 1) + 1;
    }
    if size > 1024 {
        return Err("Captura acima de 1024 bytes; reduz o intervalo.");
    }
    out.clear();
    for i in start..end {
        let line = d.terminal_line(i).unwrap();
        let len = line.iter().rposition(|b| *b != b' ').map_or(0, |p| p + 1);
        out.insert(&line[..len]);
        out.insert(b"\n");
    }
    Ok(Capture {
        generation,
        first,
        start,
        end,
    })
}
pub fn fresh(c: Capture, d: &Desktop) -> bool {
    d.terminal_generation == Some(c.generation) && d.terminal_token(c.start) == Some(c.first)
}
