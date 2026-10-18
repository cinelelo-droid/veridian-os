import sys

PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')

def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, f'expected {n} occurrence(s), found {c}: {old[:60]!r}'
    data = data.replace(old, new)

# 1. op constants
rep('''/// `kill <idx>`: SYS_TCB_DELETE the TCB of run-spawn row `out.words[1]`.
const SPAWN_OP_KILL: u64 = 4;''',
'''/// `kill <idx>`: SYS_TCB_DELETE the TCB of run-spawn row `out.words[1]`.
const SPAWN_OP_KILL: u64 = 4;
/// `cat <name>`: copy the named initramfs member's raw bytes into the
/// svc span (words[1..=7] carry the name, same wire format as `run`).
const SPAWN_OP_READ: u64 = 5;
/// `hexdump <name>`: same lookup, but the server formats a hex+ASCII
/// listing into the svc span — printable output even for binaries.
const SPAWN_OP_HEXDUMP: u64 = 6;''')

# 2. reply code
rep('''const SPAWN_REPLY_KILL_FAILED: u64 = 9;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''',
'''const SPAWN_REPLY_KILL_FAILED: u64 = 9;
/// `cat <name>`: the member exists but its size exceeds the svc span —
/// the file is rejected whole rather than silently truncated
/// mid-content, so the shell can print a precise "too large" message.
const SPAWN_REPLY_TOO_BIG: u64 = 10;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''')

# 3. svc channel constants -> two pages
rep('''/// Lane-01 bulk-output channel: one 4 KiB frame shared between init
/// (spawn-srv formats `ls`/`tasks` listings here, RW) and the shell
/// (read-only). Mapped at the same vaddr in both VSpaces. The IPC reply
/// carries the byte count (SPAWN_REPLY_DATA|len), so a full listing
/// costs exactly one SYS_CALL round-trip — the alternative (packing
/// output into reply words) is impossible: the reply direction carries
/// word0+label only, no extra words.
const CPTR_SHELL_SVC_FRAME: u64 = 2004;
const SVC_PAGE_VADDR: u64 = 0x9400_0000;
const SVC_PAGE_SIZE: usize = 4096;''',
'''/// Lane-01 bulk-output channel: two 4 KiB frames shared between init
/// (spawn-srv formats `ls`/`tasks` listings and `cat`/`hexdump` file
/// replies here, RW) and the shell (read-only). Mapped contiguously at
/// the same vaddr in both VSpaces, so each side treats the pair as one
/// flat 8 KiB span. The IPC reply carries the byte count
/// (SPAWN_REPLY_DATA|len), so a full listing costs exactly one SYS_CALL
/// round-trip — the alternative (packing output into reply words) is
/// impossible: the reply direction carries word0+label only, no extra
/// words.
const CPTR_SHELL_SVC_FRAME: u64 = 2004;
/// Second svc-page frame (the upper half of the span). Slot 2005 sits
/// in the free gap between the shell control caps (2000..2004) and the
/// shell code-frame window (2010+).
const CPTR_SHELL_SVC_FRAME_HI: u64 = 2005;
const SVC_PAGE_VADDR: u64 = 0x9400_0000;
const SVC_PAGE_SIZE: usize = 4096;
/// Total writable span behind SVC_PAGE_VADDR (both pages, contiguous).
/// `cat` accepts members up to this size; `ls`/`tasks` simply get more
/// listing headroom than the original single page.
const SVC_SPAN_SIZE: usize = SVC_PAGE_SIZE * 2;
/// `hexdump` input cap: at 80 bytes per 16-byte output line this keeps
/// a full dump inside the span (64 lines ≈ 5 KiB) with room for the
/// truncation trailer.
const HEXDUMP_MAX_BYTES: usize = 1024;''')

# 4. SvcWriter bound + hex helpers
rep('''/// Byte-wise writer over the shared svc page (init-side mapping at
/// SVC_PAGE_VADDR). Bounded: every write is checked against
/// SVC_PAGE_SIZE; `full` latches the truncation so callers can append''',
'''/// Byte-wise writer over the shared svc span (init-side mapping at
/// SVC_PAGE_VADDR). Bounded: every write is checked against
/// SVC_SPAN_SIZE; `full` latches the truncation so callers can append''')
rep('''        if self.pos >= SVC_PAGE_SIZE {''',
    '''        if self.pos >= SVC_SPAN_SIZE {''')
rep('''    fn room(&self, need: usize) -> bool {
        self.pos + need <= SVC_PAGE_SIZE
    }
}''',
'''    fn room(&self, need: usize) -> bool {
        self.pos + need <= SVC_SPAN_SIZE
    }
    /// One lowercase hex digit — arithmetic instead of a table lookup
    /// so no bounds check can panic inside the service thread.
    fn nib(&mut self, n: u8) {
        let d = n & 0xF;
        self.byte(if d < 10 { b'0' + d } else { b'a' + (d - 10) });
    }
    /// `digits` lowercase hex nibbles of `val`, most significant first
    /// — the hexdump offset column.
    fn hex_val(&mut self, val: u64, digits: usize) {
        let mut i = digits;
        while i > 0 {
            i -= 1;
            self.nib(((val >> (i * 4)) & 0xF) as u8);
        }
    }
    /// Two lowercase hex digits + trailing space — the hexdump cell.
    fn hex_cell(&mut self, b: u8) {
        self.nib(b >> 4);
        self.nib(b);
        self.byte(b' ');
    }
}''')

# 5. dispatcher
rep('''        SPAWN_OP_KILL => spawn_op_kill(out.words[1]),
        _ => {''',
'''        SPAWN_OP_KILL => spawn_op_kill(out.words[1]),
        SPAWN_OP_READ => spawn_op_read(out, false),
        SPAWN_OP_HEXDUMP => spawn_op_read(out, true),
        _ => {''')

# 6. name unpack helper + spawn_op_run refactor
rep('''/// Resolve `<name>` or `<name>.elf` in the initramfs registry and spawn
/// it. Runs on the spawn-server thread (init VSpace/CSpace).
fn spawn_op_run(out: &RecvOutput) -> u64 {
    // Unpack the name: little-endian bytes across out.words[1..=7],
    // NUL- or boundary-terminated. out.words[0] duplicates word0.
    let mut name = [0u8; 64];
    let mut name_len = 0usize;
    'unpack: for w in 1..8usize {
        let word = out.words[w];
        for b in 0..8usize {
            let byte = ((word >> (b * 8)) & 0xFF) as u8;
            if byte == 0 {
                break 'unpack;
            }
            if name_len >= SPAWN_NAME_MAX {
                break 'unpack;
            }
            name[name_len] = byte;
            name_len += 1;
        }
    }

    // Sanitize: printable component names only — letters, digits, and
    // `_ . -`; no path separators, no leading dot, bounded length.
    if name_len == 0 || name_len > SPAWN_NAME_MAX || name[0] == b'.' {
        print("[spawn-srv] rejected empty/oversized/dot-leading name\n");
        return SPAWN_REPLY_BAD_NAME;
    }
    // Snapshot the requested name length NOW for the task table: the
    // `<name>.elf` fallback below mutates `name`, and the row should
    // record what the user typed, not the resolved filename.
    let typed_name_len = name_len;
    for i in 0..name_len {
        let c = name[i];
        let ok = c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-';
        if !ok {
            print("[spawn-srv] rejected name with illegal byte\n");
            return SPAWN_REPLY_BAD_NAME;
        }
    }

    let base = INITRAMFS_BASE.load(Ordering::Acquire);''',
'''/// Unpack and sanitize a `<name>` argument packed into request
/// words[1..=7] — little-endian bytes, NUL- or boundary-terminated;
/// out.words[0] duplicates word0. Shared by every name-bearing op
/// (`run`, `cat`, `hexdump`) so they all apply one rule set: printable
/// component names only — letters, digits, and `_ . -`; no path
/// separators, no leading dot, bounded length. Returns the name length;
/// 0 means the caller must answer SPAWN_REPLY_BAD_NAME.
fn spawn_unpack_name(out: &RecvOutput, name: &mut [u8; 64]) -> usize {
    let mut name_len = 0usize;
    'unpack: for w in 1..8usize {
        let word = out.words[w];
        for b in 0..8usize {
            let byte = ((word >> (b * 8)) & 0xFF) as u8;
            if byte == 0 {
                break 'unpack;
            }
            if name_len >= SPAWN_NAME_MAX {
                break 'unpack;
            }
            name[name_len] = byte;
            name_len += 1;
        }
    }

    // Sanitize: printable component names only — letters, digits, and
    // `_ . -`; no path separators, no leading dot, bounded length.
    if name_len == 0 || name_len > SPAWN_NAME_MAX || name[0] == b'.' {
        print("[spawn-srv] rejected empt
