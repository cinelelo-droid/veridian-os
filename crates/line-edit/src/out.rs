/// Fixed terminal-output buffer. The worst case one input byte can
/// produce is ^U on a full line (redraw tail + 3 bytes per erased
/// cell), well under the capacity; overflow is dropped, never panics.
pub struct Out {
    buf: [u8; Out::CAP],
    n: usize,
}

impl Out {
    pub const CAP: usize = 768;

    pub const fn new() -> Self {
        Out { buf: [0; Out::CAP], n: 0 }
    }

    pub fn clear(&mut self) {
        self.n = 0;
    }

    pub fn push(&mut self, b: u8) {
        if self.n < Out::CAP {
            self.buf[self.n] = b;
            self.n += 1;
        }
    }

    pub fn extend(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.push(b);
        }
    }

    pub fn repeat(&mut self, b: u8, count: usize) {
        for _ in 0..count {
            self.push(b);
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[..self.n]
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

impl Default for Out {
    fn default() -> Self {
        Self::new()
    }
}
