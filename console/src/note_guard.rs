//! Shared document identity and revision guards for staged native tools.
use crate::{buffer::Buffer, notes::Notes};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seal {
    pub tab: usize,
    pub label: u64,
    pub revision: u64,
}
impl Seal {
    pub const EMPTY: Self = Self {
        tab: 0,
        label: 0,
        revision: 0,
    };
    pub fn capture(n: &Notes, tab: usize) -> Result<Self, &'static str> {
        if tab >= 4 || !n.notebook.live[tab] {
            return Err("Separador indisponivel.");
        }
        Ok(Self {
            tab,
            label: n.notebook.labels[tab],
            revision: if tab == n.notebook.active {
                n.revision
            } else {
                n.notebook.slots[tab].revision
            },
        })
    }
    pub fn check(self, n: &Notes) -> Result<(), &'static str> {
        if Self::capture(n, self.tab)? != self {
            return Err("A origem mudou; volta a preparar o rascunho.");
        }
        Ok(())
    }
    pub fn writable(self, n: &Notes) -> Result<(), &'static str> {
        self.check(n)?;
        if n.locked & (1 << self.tab) != 0 {
            return Err("Documento protegido contra edicao.");
        }
        let pending = if self.tab == n.notebook.active {
            n.pending
        } else {
            n.notebook.slots[self.tab].pending
        };
        if pending.is_some() {
            return Err("Espera pela gravacao deste documento.");
        }
        Ok(())
    }
}
pub fn bytes(n: &Notes, tab: usize) -> &[u8] {
    if tab == n.notebook.active {
        n.document.text.value()
    } else {
        n.notebook.slots[tab].document.text.value()
    }
}
pub fn apply(seal: &mut Seal, n: &mut Notes, data: &[u8]) -> Result<(), &'static str> {
    seal.writable(n)?;
    if n.notebook.active != seal.tab {
        return Err("Abre o separador de origem antes de aplicar.");
    }
    n.apply_bytes(data, true)?;
    *seal = Seal::capture(n, seal.tab)?;
    Ok(())
}
pub fn replace<const N: usize>(
    b: &mut Buffer<N>,
    start: usize,
    end: usize,
    value: &[u8],
) -> Result<(), &'static str> {
    if start > end || end > b.len || value.len() > N - (b.len - (end - start)) {
        return Err("Capacidade excedida; rascunho mantido.");
    }
    b.bytes.copy_within(end..b.len, start + value.len());
    b.bytes[start..start + value.len()].copy_from_slice(value);
    let old = b.len;
    b.len = b.len - (end - start) + value.len();
    if b.len < old {
        b.bytes[b.len..old].fill(0);
    }
    b.cursor = start + value.len();
    Ok(())
}
