//! Atomic bounded document transformations. Output lives in caller-owned storage.
use crate::buffer::Buffer;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Clean,
    Sort,
    Unique,
}
pub const TEMPLATES: &[(&[u8], &[u8])] = &[
    (b"Reuniao", b"# Reuniao\n\n## Objetivo\n\n## Decisoes\n\n## Proximos passos\n- [ ] Responsavel: tarefa\n"),
    (b"Projeto", b"# Projeto\n\n## Objetivo\n\n## Requisitos\n- [ ] Requisito\n\n## Plano\n- [ ] Primeira etapa\n\n## Riscos\n"),
    (b"Lista de tarefas", b"# Tarefas\n\n## A fazer\n- [ ] Primeira tarefa\n- [ ] Segunda tarefa\n\n## Concluido\n"),
];
fn put(out: &mut Buffer<1024>, bytes: &[u8]) -> Result<(), &'static str> {
    if !out.insert(bytes) {
        return Err("Limite de 1024 bytes; documento mantido.");
    }
    Ok(())
}
pub fn apply(bytes: &[u8], op: Operation, out: &mut Buffer<1024>) -> Result<(), &'static str> {
    out.clear();
    if bytes.is_empty() {
        return Ok(());
    }
    if op == Operation::Clean {
        let mut blank = false;
        let mut written = 0;
        for line in bytes.split(|&b| b == b'\n') {
            let end = line.iter().rposition(|&b| b != b' ').map_or(0, |p| p + 1);
            if end == 0 && blank {
                continue;
            }
            if written != 0 {
                put(out, b"\n")?;
            }
            put(out, &line[..end])?;
            written += 1;
            blank = end == 0;
        }
        return Ok(());
    }
    // At most1024 nonempty or empty lines; rescan rather than allocate an index.
    // Stable lexicographic order; Unique keeps one copy of identical lines.
    let trailing = bytes.last() == Some(&b'\n');
    let body = if trailing {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    };
    let mut previous: Option<&[u8]> = None;
    let mut written = 0;
    loop {
        let next = body
            .split(|&b| b == b'\n')
            .filter(|line| previous.is_none_or(|p| *line > p))
            .min();
        let Some(line) = next else {
            break;
        };
        let copies = if op == Operation::Unique {
            1
        } else {
            body.split(|&b| b == b'\n').filter(|x| *x == line).count()
        };
        for _ in 0..copies {
            if written != 0 {
                put(out, b"\n")?;
            }
            put(out, line)?;
            written += 1;
        }
        previous = Some(line);
    }
    if trailing {
        put(out, b"\n")?;
    }
    Ok(())
}
