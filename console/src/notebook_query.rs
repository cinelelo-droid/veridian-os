//! Zero-copy queries over stable logical notebook identities.
use crate::notes::Notes;
pub fn bytes(n: &Notes, tab: usize) -> &[u8] {
    if tab == n.notebook.active {
        n.document.text.value()
    } else {
        n.notebook.slots[tab].document.text.value()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub tab: usize,
    pub offset: usize,
    pub len: usize,
}
pub fn visit(n: &Notes, query: &[u8], mut sink: impl FnMut(Hit)) -> usize {
    if query.is_empty() {
        return 0;
    }
    let mut count = 0;
    for tab in 0..crate::notebook::CAPACITY {
        if !n.notebook.live[tab] {
            continue;
        }
        for (offset, s) in bytes(n, tab).windows(query.len()).enumerate() {
            if s.eq_ignore_ascii_case(query) {
                sink(Hit {
                    tab,
                    offset,
                    len: query.len(),
                });
                count += 1;
            }
        }
    }
    count
}
pub fn jump(n: &mut Notes, hit: Hit) -> Result<(), &'static str> {
    if !n.notebook.live.get(hit.tab).copied().unwrap_or(false) {
        return Err("Separador fechado.");
    }
    if hit
        .offset
        .checked_add(hit.len)
        .is_none_or(|end| end > bytes(n, hit.tab).len())
    {
        return Err("Resultado desatualizado.");
    }
    n.switch_tab(hit.tab).map_err(|e| e.message())?;
    n.anchor = Some(hit.offset);
    n.document.text.cursor = hit.offset + hit.len;
    n.document.sync_cursor();
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    pub line: usize,
    pub left: usize,
    pub right: usize,
}
/// Positional logical-line comparison, not a minimal edit script.
pub fn differences(left: &[u8], right: &[u8], mut sink: impl FnMut(Difference)) -> usize {
    let (mut a, mut b) = (left.split(|&x| x == b'\n'), right.split(|&x| x == b'\n'));
    let (mut x, mut y, mut line, mut count) = (0, 0, 0, 0);
    loop {
        let (l, r) = (a.next(), b.next());
        if l.is_none() && r.is_none() {
            break;
        }
        if l != r {
            sink(Difference {
                line,
                left: x,
                right: y,
            });
            count += 1;
        }
        x += l.map_or(0, |s| s.len() + 1);
        y += r.map_or(0, |s| s.len() + 1);
        line += 1;
    }
    count
}
