//! Two-pass block transforms. A refused plan never changes the preview buffer.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Indent(usize),
    Outdent(usize),
    Up,
    Down,
    Join,
    Split(usize),
    Comment(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}
pub fn line_end(b: &[u8], at: usize) -> usize {
    b[at..]
        .iter()
        .position(|c| *c == b'\n')
        .map_or(b.len(), |n| at + n + 1)
}
pub fn scope(b: &[u8], a: usize, z: usize) -> Result<Range, &'static str> {
    if a > z || z > b.len() {
        return Err("Selecao invalida.");
    }
    let s = b[..a]
        .iter()
        .rposition(|c| *c == b'\n')
        .map_or(0, |n| n + 1);
    let last = if z > a { z - 1 } else { a };
    Ok(Range {
        start: s,
        end: line_end(b, last),
    })
}
pub fn number(b: &[u8]) -> Option<usize> {
    if b.is_empty() {
        return None;
    }
    b.iter().try_fold(0usize, |n, c| {
        if c.is_ascii_digit() {
            n.checked_mul(10)?.checked_add((c - b'0') as usize)
        } else {
            None
        }
    })
}
pub fn fields(b: &[u8]) -> Result<(usize, usize), &'static str> {
    let mut it = b.split(u8::is_ascii_whitespace).filter(|s| !s.is_empty());
    let a = it
        .next()
        .and_then(number)
        .ok_or("Indica dois numeros positivos.")?;
    let z = it
        .next()
        .and_then(number)
        .ok_or("Indica dois numeros positivos.")?;
    if a == 0 || z == 0 || it.next().is_some() {
        Err("Indica dois numeros positivos.")
    } else {
        Ok((a, z))
    }
}
pub fn lines(b: &[u8], a: usize, z: usize) -> Result<Range, &'static str> {
    if a == 0 || a > z {
        return Err("Intervalo de linhas invalido.");
    }
    let mut at = 0;
    let mut row = 1;
    let mut start = None;
    loop {
        if row == a {
            start = Some(at);
        }
        let end = line_end(b, at);
        if row == z {
            return start
                .map(|start| Range { start, end })
                .ok_or("Linha indisponivel.");
        }
        if end == b.len() && (!b.ends_with(b"\n") || at == b.len()) {
            break;
        }
        at = end;
        row += 1;
    }
    Err("Linha indisponivel.")
}
pub fn position(b: &[u8], row: usize, col: usize) -> Result<usize, &'static str> {
    let r = lines(b, row, row)?;
    let end = r.end - usize::from(r.end > r.start && b[r.end - 1] == b'\n');
    if col == 0 || col - 1 > end - r.start {
        return Err("Coluna fora da linha.");
    }
    Ok(r.start + col - 1)
}
pub fn location(b: &[u8], at: usize) -> (usize, usize) {
    let at = at.min(b.len());
    (
        1 + b[..at].iter().filter(|c| **c == b'\n').count(),
        at - b[..at]
            .iter()
            .rposition(|c| *c == b'\n')
            .map_or(0, |n| n + 1)
            + 1,
    )
}
fn content(b: &[u8]) -> &[u8] {
    b.strip_suffix(b"\n").unwrap_or(b)
}
fn prefix(i: usize) -> Option<&'static [u8]> {
    [b"#" as &[u8], b"//", b"--"].get(i).copied()
}
fn render(
    b: &[u8],
    r: Range,
    op: Op,
    sink: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<Range, &'static str> {
    let (s, e) = (r.start, r.end);
    if s > e
        || e > b.len()
        || s != 0 && b[s - 1] != b'\n'
        || e < b.len() && e > 0 && b[e - 1] != b'\n'
    {
        return Err("O bloco deve abranger linhas completas.");
    }
    if matches!(op,Op::Indent(n)|Op::Outdent(n) if !matches!(n,2|4)) {
        return Err("Indentacao: dois ou quatro espacos.");
    }
    match op {
        Op::Up => {
            if s == 0 {
                return Err("O bloco ja esta no inicio.");
            }
            let p = b[..s - 1]
                .iter()
                .rposition(|c| *c == b'\n')
                .map_or(0, |n| n + 1);
            let block = content(&b[s..e]);
            sink(&b[..p])?;
            sink(block)?;
            sink(b"\n")?;
            sink(&b[p..s - 1])?;
            if e < b.len() || b[s..e].ends_with(b"\n") {
                sink(b"\n")?;
            }
            sink(&b[e..])?;
            return Ok(Range {
                start: p,
                end: p + block.len() + 1,
            });
        }
        Op::Down => {
            if e >= b.len() {
                return Err("O bloco ja esta no fim.");
            }
            let n = line_end(b, e);
            let next = content(&b[e..n]);
            let block = content(&b[s..e]);
            sink(&b[..s])?;
            sink(next)?;
            sink(b"\n")?;
            sink(block)?;
            let lf = usize::from(b[e..n].ends_with(b"\n"));
            if lf != 0 {
                sink(b"\n")?;
            }
            sink(&b[n..])?;
            let start = s + next.len() + 1;
            return Ok(Range {
                start,
                end: start + block.len() + lf,
            });
        }
        Op::Split(at) => {
            if at > b.len() {
                return Err("Posicao de corte invalida.");
            }
            sink(&b[..at])?;
            sink(b"\n")?;
            sink(&b[at..])?;
            return Ok(Range {
                start: at + 1,
                end: at + 1,
            });
        }
        _ => {}
    }
    sink(&b[..s])?;
    let mut at = s;
    let mut length = 0usize;
    let mut put = |v: &[u8]| {
        length += v.len();
        sink(v)
    };
    let tag = if let Op::Comment(i) = op {
        prefix(i).ok_or("Estilo de comentario indisponivel.")?
    } else {
        b""
    };
    let mut uncomment = true;
    let mut nonblank = false;
    if matches!(op, Op::Comment(_)) {
        for line in b[s..e].split_inclusive(|c| *c == b'\n') {
            let line = content(line);
            let trim = line.iter().position(|c| *c != b' ').unwrap_or(line.len());
            if trim < line.len() {
                nonblank = true;
                uncomment &= line[trim..].starts_with(tag);
            }
        }
        if !nonblank {
            return Err("O bloco so tem linhas vazias.");
        }
    }
    if op == Op::Join {
        let block = content(&b[s..e]);
        if !block.contains(&b'\n') {
            return Err("Seleciona pelo menos duas linhas para juntar.");
        }
        for (i, line) in block.split(|c| *c == b'\n').enumerate() {
            let end = line.iter().rposition(|c| *c != b' ').map_or(0, |n| n + 1);
            let start = if i == 0 {
                0
            } else {
                line[..end].iter().position(|c| *c != b' ').unwrap_or(end)
            };
            if i != 0 {
                put(b" ")?;
            }
            put(&line[start..end])?;
        }
        if b[s..e].ends_with(b"\n") {
            put(b"\n")?;
        }
    } else {
        while at < e {
            let end = line_end(b, at).min(e);
            let line = content(&b[at..end]);
            let spaces = line.iter().take_while(|c| **c == b' ').count();
            match op {
                Op::Indent(n) => {
                    if !matches!(n, 2 | 4) {
                        return Err("Indentacao: dois ou quatro espacos.");
                    }
                    put(&b"    "[..n])?;
                    put(line)?;
                }
                Op::Outdent(n) => {
                    if !matches!(n, 2 | 4) {
                        return Err("Indentacao: dois ou quatro espacos.");
                    }
                    put(&line[spaces.min(n)..])?;
                }
                Op::Comment(_) => {
                    put(&line[..spaces])?;
                    if spaces < line.len() {
                        if uncomment {
                            let mut cut = spaces + tag.len();
                            if line.get(cut) == Some(&b' ') {
                                cut += 1;
                            }
                            put(&line[cut..])?;
                        } else {
                            put(tag)?;
                            put(b" ")?;
                            put(&line[spaces..])?;
                        }
                    }
                }
                _ => return Err("Operacao invalida."),
            }
            if b[at..end].ends_with(b"\n") {
                put(b"\n")?;
            }
            at = end;
        }
    }
    let end = s + length;
    sink(&b[e..])?;
    Ok(Range { start: s, end })
}
#[inline(never)]
pub fn prepare(b: &[u8], r: Range, op: Op, out: &mut Buffer<1024>) -> Result<Range, &'static str> {
    let mut size = 0;
    let next = render(b, r, op, &mut |v| {
        size += v.len();
        if size > 1024 {
            Err("Resultado acima de 1024 bytes; previa mantida.")
        } else {
            Ok(())
        }
    })?;
    out.clear();
    render(b, r, op, &mut |v| {
        out.insert(v);
        Ok(())
    })?;
    Ok(next)
}
