//! Complete bounded PM snapshot validation and pure PID-based differences.
use userland_rt::process_snapshot::{MAX, Row, Snapshot};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delta {
    pub pid: u64,
    pub name: [u8; 32],
    pub before: u64,
    pub after: u64,
}
pub fn word(r: &Row) -> u64 {
    u64::from(r.state) | (u64::from(r.code) << 32)
}
pub fn state(word: u64) -> &'static [u8] {
    match word as u32 {
        0 => b"Ausente",
        1 => b"Ativo",
        2 => b"Terminado",
        3 => b"Interrompido",
        4 => b"Falha",
        _ => b"Desconhecido",
    }
}
pub fn name(b: &[u8; 32]) -> &[u8] {
    &b[..b.iter().position(|c| *c == 0).unwrap_or(32)]
}
pub fn valid(s: &Snapshot) -> Result<(), &'static str> {
    if s.observed_us == 0 || s.len > MAX {
        return Err("Captura PM ausente ou fora do limite.");
    }
    for (i, r) in s.rows[..s.len].iter().enumerate() {
        let n = name(&r.name);
        if r.pid == 0
            || r.pid > u64::from(u32::MAX)
            || !(1..=4).contains(&r.state)
            || r.live() && r.code != 0
            || n.is_empty()
            || n.iter().any(|c| !(32..=126).contains(c))
            || r.name[n.len()..].iter().any(|c| *c != 0)
            || s.rows[..i].iter().any(|a| a.pid == r.pid)
        {
            return Err("Captura PM inconsistente; dados anteriores conservados.");
        }
    }
    Ok(())
}
pub fn by_pid(s: &Snapshot, pid: u64) -> Option<&Row> {
    s.rows.get(..s.len)?.iter().find(|r| r.pid == pid)
}
pub fn nth(a: &Snapshot, b: &Snapshot, at: usize) -> Option<Delta> {
    if a.len > MAX || b.len > MAX {
        return None;
    }
    let mut n = 0;
    for r in &b.rows[..b.len] {
        let old = by_pid(a, r.pid);
        if old.is_none_or(|v| word(v) != word(r)) {
            if n == at {
                return Some(Delta {
                    pid: r.pid,
                    name: r.name,
                    before: old.map_or(0, word),
                    after: word(r),
                });
            }
            n += 1;
        }
    }
    for r in &a.rows[..a.len] {
        if by_pid(b, r.pid).is_none() {
            if n == at {
                return Some(Delta {
                    pid: r.pid,
                    name: r.name,
                    before: word(r),
                    after: 0,
                });
            }
            n += 1;
        }
    }
    None
}
pub fn count(a: &Snapshot, b: &Snapshot) -> usize {
    (0..40).take_while(|i| nth(a, b, *i).is_some()).count()
}
pub fn matches(pid: u64, name: &[u8; 32], query: &[u8]) -> bool {
    query
        .split(u8::is_ascii_whitespace)
        .filter(|q| !q.is_empty())
        .all(|q| {
            if let Some(n) = q.strip_prefix(b"pid:") {
                return crate::block_edit::number(n).is_some_and(|n| n as u64 == pid);
            }
            name.windows(q.len()).any(|b| b.eq_ignore_ascii_case(q))
        })
}
