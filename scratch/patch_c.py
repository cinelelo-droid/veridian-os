PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''/// Byte-wise writer over the shared svc page (init-side mapping at
/// SVC_PAGE_VADDR). Bounded: every write is checked against
/// SVC_PAGE_SIZE; `full` latches the truncation so callers can append''',
'''/// Byte-wise writer over the shared svc span (init-side mapping at
/// SVC_PAGE_VADDR). Bounded: every write is checked against
/// SVC_SPAN_SIZE; `full` latches the truncation so callers can append''')

rep('''    fn byte(&mut self, b: u8) {
        if self.pos >= SVC_PAGE_SIZE {''',
'''    fn byte(&mut self, b: u8) {
        if self.pos >= SVC_SPAN_SIZE {''')

rep('''    fn room(&self, need: usize) -> bool {
        self.pos + need <= SVC_PAGE_SIZE
    }
}''',
'''    fn room(&self, need: usize) -> bool {
        self.pos + need <= SVC_SPAN_SIZE
    }
    /// One lowercase hex digit - arithmetic instead of a table lookup
    /// so no bounds check can panic inside the service thread.
    fn nib(&mut self, n: u8) {
        let d = n & 0xF;
        self.byte(if d < 10 { b'0' + d } else { b'a' + (d - 10) });
    }
    /// `digits` lowercase hex nibbles of `val`, most significant first
    /// - the hexdump offset column.
    fn hex_val(&mut self, val: u64, digits: usize) {
        let mut i = digits;
        while i > 0 {
            i -= 1;
            self.nib(((val >> (i * 4)) & 0xF) as u8);
        }
    }
    /// Two lowercase hex digits + trailing space - the hexdump cell.
    fn hex_cell(&mut self, b: u8) {
        self.nib(b >> 4);
        self.nib(b);
        self.byte(b' ');
    }
}''')

rep('''        SPAWN_OP_KILL => spawn_op_kill(out.words[1]),
        _ => {''',
'''        SPAWN_OP_KILL => spawn_op_kill(out.words[1]),
        SPAWN_OP_READ => spawn_op_read(out, false),
        SPAWN_OP_HEXDUMP => spawn_op_read(out, true),
        _ => {''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('C ok')
