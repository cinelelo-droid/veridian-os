//! Two-pass, generation-bound ASCII inventories. No observation or filesystem access.
use crate::{
    buffer::Buffer,
    file_index::{self as model, Index},
};
pub const SCOPES: [&[u8]; 4] = [
    b"Pagina de ficheiros",
    b"Pagina de diferencas",
    b"Resumo observado",
    b"Inventario observado",
];
pub fn number(
    mut n: u64,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut b = [0; 20];
    let mut at = 20;
    loop {
        at -= 1;
        b[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out(&b[at..])
}
pub fn pages(index: &Index, scope: usize, q: &[u8], roots: u8) -> usize {
    match scope {
        0 => index.count(q, roots).div_ceil(3).max(1),
        1 => index.delta_count(q, roots).div_ceil(3).max(1),
        _ => 1,
    }
}
fn metric(
    label: &[u8],
    n: u64,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    out(label)?;
    number(n, out)?;
    out(b"\n")
}
fn emit(
    index: &Index,
    scope: usize,
    q: &[u8],
    roots: u8,
    page: usize,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    model::query_valid(q, roots)?;
    if index.ready() == 0 {
        return Err("Atualiza primeiro uma localizacao.");
    }
    let label = SCOPES
        .get(scope)
        .ok_or("Tipo de inventario indisponivel.")?;
    if scope == 1 && !index.base_ready {
        return Err("Fixa primeiro uma base de Disco e RAM.");
    }
    let pages = pages(index, scope, q, roots);
    if page >= pages {
        return Err("Pagina fora do inventario filtrado.");
    }
    out(b"VERIDIAN FICHEIROS 1\n")?;
    out(label)?;
    out(b"\nDisco leitura=")?;
    number(index.current[0].sequence, out)?;
    out(b" RAM leitura=")?;
    number(index.current[1].sequence, out)?;
    out(b"\nAmbito: ")?;
    out([b"Todos".as_slice(), b"Disco", b"RAM"][roots as usize])?;
    out(b" Filtro: ")?;
    out(q)?;
    out(b"\nPagina ")?;
    number(page as u64 + 1, out)?;
    out(b" de ")?;
    number(pages as u64, out)?;
    out(b"\n")?;
    if scope == 2 {
        let t = model::totals(index, q, roots, None)?;
        metric(b"Ficheiros: ", t.files, out)?;
        metric(b"Diretorios: ", t.directories, out)?;
        metric(b"Bytes dos ficheiros: ", t.bytes, out)?;
        for bucket in 0..5 {
            let t = model::totals(index, q, roots, Some(bucket))?;
            out(model::CATEGORIES[bucket])?;
            out(b": ")?;
            number(t.files + t.directories, out)?;
            out(b" entradas, ")?;
            number(t.bytes, out)?;
            out(b" bytes\n")?;
        }
    } else if scope == 1 {
        out(b"Base Disco=")?;
        number(index.base[0].sequence, out)?;
        out(b" RAM=")?;
        number(index.base[1].sequence, out)?;
        out(b"\n")?;
        for n in page * 3..(page * 3 + 3).min(index.delta_count(q, roots)) {
            let d = index.delta(q, roots, n).unwrap();
            out(model::delta_name(d.kind))?;
            out(b" ")?;
            out(d.place.root.path().as_bytes())?;
            out(crate::recent_documents::name(&d.place.name))?;
            out(b" bytes ")?;
            if d.before_flags == 0 {
                out(b"-")?;
            } else {
                number(d.before, out)?;
            }
            out(b" > ")?;
            if d.after_flags == 0 {
                out(b"-")?;
            } else {
                number(d.after, out)?;
            }
            out(b" flags ")?;
            number(u64::from(d.before_flags), out)?;
            out(b" > ")?;
            number(u64::from(d.after_flags), out)?;
            out(b"\n")?;
        }
    } else {
        let count = index.count(q, roots);
        let (start, end) = if scope == 3 {
            (0, count)
        } else {
            (page * 3, (page * 3 + 3).min(count))
        };
        for n in start..end {
            let (root, e) = index.at(q, roots, n).unwrap();
            out(root.path().as_bytes())?;
            out(e.row.name())?;
            out(b" bytes=")?;
            number(e.row.size, out)?;
            out(if e.row.directory {
                b" dir"
            } else if e.row.executable {
                b" exec"
            } else {
                b" file"
            })?;
            out(b"\n")?;
        }
    }
    out(b"Leitura 0: por consultar. Metadados de leituras separadas; nao verifica conteudo nem espaco livre. RAM/sessao.\n")
}
#[inline(never)]
pub fn prepare(
    index: &Index,
    scope: usize,
    q: &[u8],
    roots: u8,
    page: usize,
    out: &mut Buffer<1024>,
) -> Result<u64, &'static str> {
    let mut len = 0;
    emit(index, scope, q, roots, page, &mut |b| {
        len += b.len();
        if len > 1024 {
            Err("Inventario acima de 1024 bytes; usa uma pagina.")
        } else {
            Ok(())
        }
    })?;
    out.clear();
    emit(index, scope, q, roots, page, &mut |b| {
        out.insert(b);
        Ok(())
    })?;
    Ok(index.epoch)
}
