//! Two-pass ASCII diagnostic reports, bounded by the existing Notes document limit.
use crate::{buffer::Buffer, process_compare as cmp, process_journal::Journal};
pub const SCOPES: [&[u8]; 4] = [
    b"Captura completa",
    b"Pagina de processos filtrada",
    b"Processos acompanhados",
    b"Pagina do historico",
];
pub fn number(
    n: u64,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let mut n = n;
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
fn state(
    word: u64,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    out(cmp::state(word))?;
    out(b" codigo=")?;
    number(word >> 32, out)
}
fn row(
    pid: u64,
    name: &[u8; 32],
    word: u64,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    out(b"pid=")?;
    number(pid, out)?;
    out(b" ")?;
    state(word, out)?;
    out(b" nome=")?;
    out(cmp::name(name))?;
    out(b"\n")
}
fn emit(
    j: &Journal,
    scope: usize,
    query: &[u8],
    page: usize,
    out: &mut dyn FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if !j.ready {
        return Err("Atualiza primeiro os processos.");
    }
    let label = SCOPES
        .get(scope)
        .ok_or("Ambito de relatorio indisponivel.")?;
    out(b"VERIDIAN PROCESSOS 1\n")?;
    out(label)?;
    out(b"\nCaptura PM (us): ")?;
    number(j.last.observed_us, out)?;
    out(b"\nTotal: ")?;
    number(j.last.len as u64, out)?;
    out(b" Ativos: ")?;
    number(
        j.last.rows[..j.last.len]
            .iter()
            .filter(|r| r.live())
            .count() as u64,
        out,
    )?;
    out(b"\n")?;
    match scope {
        0 => {
            for r in &j.last.rows[..j.last.len] {
                row(r.pid, &r.name, cmp::word(r), out)?;
            }
        }
        1 => {
            let count = j.last.rows[..j.last.len]
                .iter()
                .filter(|r| cmp::matches(r.pid, &r.name, query))
                .count();
            let pages = count.div_ceil(3).max(1);
            if page >= pages {
                return Err("Pagina fora da captura filtrada.");
            }
            out(b"Pagina ")?;
            number(page as u64 + 1, out)?;
            out(b" de ")?;
            number(pages as u64, out)?;
            out(b" Filtro: ")?;
            out(query)?;
            out(b"\n")?;
            for r in j.last.rows[..j.last.len]
                .iter()
                .filter(|r| cmp::matches(r.pid, &r.name, query))
                .skip(page * 3)
                .take(3)
            {
                row(r.pid, &r.name, cmp::word(r), out)?;
            }
        }
        2 => {
            for w in j.watches[..j.watch_len].iter().flatten() {
                row(w.pid, &w.name, if w.present { w.word } else { 0 }, out)?;
                out(if w.alert {
                    b"Alerta pendente\n"
                } else {
                    b"Sem alerta pendente\n"
                })?;
            }
        }
        3 => {
            let pages = j.events[..j.event_len]
                .iter()
                .flatten()
                .filter(|e| cmp::matches(e.delta.pid, &e.delta.name, query))
                .count()
                .div_ceil(3)
                .max(1);
            if page >= pages {
                return Err("Pagina fora do historico.");
            }
            out(b"Pagina ")?;
            number(page as u64 + 1, out)?;
            out(b" de ")?;
            number(pages as u64, out)?;
            out(b" Eventos expulsos: ")?;
            number(j.dropped, out)?;
            out(b"\n")?;
            for e in j.events[..j.event_len]
                .iter()
                .flatten()
                .filter(|e| cmp::matches(e.delta.pid, &e.delta.name, query))
                .skip(page * 3)
                .take(3)
            {
                out(b"Evento ")?;
                number(e.sequence, out)?;
                out(b" observado(us)=")?;
                number(e.at_us, out)?;
                out(b" ")?;
                row(e.delta.pid, &e.delta.name, e.delta.after, out)?;
                out(b"Antes: ")?;
                state(e.delta.before, out)?;
                out(b"\n")?;
            }
        }
        _ => unreachable!(),
    }
    out(b"Capturas manuais; nao mede CPU ou memoria. Dados na sessao/RAM.\n")
}
#[inline(never)]
pub fn prepare(
    j: &Journal,
    scope: usize,
    query: &[u8],
    page: usize,
    out: &mut Buffer<1024>,
) -> Result<u64, &'static str> {
    if query.len() > 64 || query.iter().any(|c| !(32..=126).contains(c)) {
        return Err("Filtro ASCII invalido.");
    }
    let mut len = 0;
    emit(j, scope, query, page, &mut |b| {
        len += b.len();
        if len > 1024 {
            Err("Relatorio acima de 1024 bytes; usa uma pagina.")
        } else {
            Ok(())
        }
    })?;
    out.clear();
    emit(j, scope, query, page, &mut |b| {
        out.insert(b);
        Ok(())
    })?;
    Ok(j.generation)
}
