/// FIFO of bytes read from the console while a foreground command
/// waited (type-ahead that was not an interrupt). The line reader
/// drains it before asking the console again, so nothing the wait
/// poll read is lost or reordered.
pub struct Pushback<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Pushback<N> {
    pub const fn new() -> Self {
        Pushback { buf: [0; N], head: 0, len: 0 }
    }

    /// Queue a byte; a full queue refuses (returns false). The console
    /// ring remains the real buffer, this only bridges a wait.
    pub fn put(&mut self, b: u8) -> bool {
        if self.len == N {
            return false;
        }
        self.buf[(self.head + self.len) % N] = b;
        self.len += 1;
        true
    }

    pub fn take(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let b = self.buf[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(b)
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for Pushback<N> {
    fn default() -> Self {
        Self::new()
    }
}
