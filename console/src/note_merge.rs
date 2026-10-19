//! Line-aligned LCS hunks. A reference is immutable; accepted hunks edit only a draft.
use crate::{
    buffer::Buffer,
    note_guard::{self, Seal},
    notes::Notes,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub a: usize,
    pub end_a: usize,
    pub b: usize,
    pub end_b: usize,
}
impl Hunk {
    const EMPTY: Self = Self {
        a: 0,
        end_a: 0,
        b: 0,
        end_b: 0,
    };
}
#[derive(Clone, Copy)]
struct Lines {
    offsets: [u16; 65],
    len: usize,
}
impl Lines {
    fn new(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut s = Self {
            offsets: [0; 65],
            len: 0,
        };
        let mut at = 0;
        while at < bytes.len() {
            if s.len == 64 {
                return Err("Comparacao: maximo de 64 linhas por nota.");
            }
            s.offsets[s.len] = at as u16;
            s.len += 1;
            at += bytes[at..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len() - at, |i| i + 1);
        }
        s.offsets[s.len] = bytes.len() as u16;
        Ok(s)
    }
    fn line<'a>(&self, bytes: &'a [u8], i: usize) -> &'a [u8] {
        &bytes[self.offsets[i] as usize..self.offsets[i + 1] as usize]
    }
}
pub struct Merge {
    pub target: Buffer<1024>,
    pub reference: Buffer<1024>,
    scratch: Buffer<1024>,
    pub hunks: [Hunk; 65],
    pub len: usize,
    pub selected: usize,
    pub seal: Seal,
    pub other: usize,
    pub ready: bool,
    pub accepted: usize,
    pub detail: bool,
    pub top: usize,
    dp: [u8; 65 * 65],
}
impl Merge {
    pub const fn new() -> Self {
        Self {
            target: Buffer::new(),
            reference: Buffer::new(),
            scratch: Buffer::new(),
            hunks: [Hunk::EMPTY; 65],
            len: 0,
            selected: 0,
            seal: Seal::EMPTY,
            other: 0,
            ready: false,
            accepted: 0,
            detail: false,
            top: 0,
            dp: [0; 65 * 65],
        }
    }
    pub fn load(&mut self, n: &Notes, other: usize) -> Result<(), &'static str> {
        self.ready = false;
        if other == n.notebook.active || other >= 4 || !n.notebook.live[other] {
            return Err("Abre outra nota para usar como referencia.");
        }
        let a = Lines::new(n.document.text.value())?;
        let b = Lines::new(note_guard::bytes(n, other))?;
        self.target = n.document.text;
        self.reference.clear();
        self.reference.insert(note_guard::bytes(n, other));
        self.seal = Seal::capture(n, n.notebook.active)?;
        self.other = other;
        self.selected = 0;
        self.accepted = 0;
        self.detail = false;
        self.top = 0;
        self.compare(a, b);
        self.ready = true;
        Ok(())
    }
    fn compare(&mut self, a: Lines, b: Lines) {
        self.dp.fill(0);
        self.hunks.fill(Hunk::EMPTY);
        self.len = 0;
        for i in (0..a.len).rev() {
            for j in (0..b.len).rev() {
                self.dp[i * 65 + j] =
                    if a.line(self.target.value(), i) == b.line(self.reference.value(), j) {
                        1 + self.dp[(i + 1) * 65 + j + 1]
                    } else {
                        self.dp[(i + 1) * 65 + j].max(self.dp[i * 65 + j + 1])
                    };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < a.len || j < b.len {
            if i < a.len
                && j < b.len
                && a.line(self.target.value(), i) == b.line(self.reference.value(), j)
            {
                i += 1;
                j += 1;
                continue;
            }
            let (start_i, start_j) = (i, j);
            while i < a.len || j < b.len {
                if i < a.len
                    && j < b.len
                    && a.line(self.target.value(), i) == b.line(self.reference.value(), j)
                {
                    break;
                }
                if i < a.len && (j == b.len || self.dp[(i + 1) * 65 + j] >= self.dp[i * 65 + j + 1])
                {
                    i += 1;
                } else {
                    j += 1;
                }
            }
            self.hunks[self.len] = Hunk {
                a: a.offsets[start_i] as usize,
                end_a: a.offsets[i] as usize,
                b: b.offsets[start_j] as usize,
                end_b: b.offsets[j] as usize,
            };
            self.len += 1;
        }
        self.selected = self.selected.min(self.len.saturating_sub(1));
    }
    #[inline(never)]
    pub fn accept(&mut self) -> Result<(), &'static str> {
        if !self.ready || self.selected >= self.len {
            return Err("Nao existe diferenca selecionada.");
        }
        let h = self.hunks[self.selected];
        if self.target.len - (h.end_a - h.a) + (h.end_b - h.b) > 1024 {
            return Err("Integracao acima de 1024 bytes; rascunho mantido.");
        }
        // Replacing a hunk cannot create more lines than the sum of both inputs.
        // Preflight that sum's actual result, using one bounded scratch buffer.
        self.scratch = self.target;
        note_guard::replace(
            &mut self.scratch,
            h.a,
            h.end_a,
            &self.reference.bytes[h.b..h.end_b],
        )?;
        let a = Lines::new(self.scratch.value())?;
        let b = Lines::new(self.reference.value())?;
        self.target = self.scratch;
        self.accepted += 1;
        self.detail = false;
        self.top = 0;
        self.compare(a, b);
        Ok(())
    }
    pub fn apply(&mut self, n: &mut Notes) -> Result<(), &'static str> {
        if !self.ready {
            return Err("Prepara primeiro a comparacao.");
        }
        note_guard::apply(&mut self.seal, n, self.target.value())
    }
}
