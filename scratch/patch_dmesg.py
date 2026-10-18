import io, sys

P = r'init\src\main.rs'
src = io.open(P, encoding='utf-8', newline='').read()
orig = src

def rep(old, new, n=1):
    global src
    old = old.replace('\n', '\r\n')
    new = new.replace('\n', '\r\n')
    c = src.count(old)
    assert c == n, f'anchor count {c} != {n} for: {old[:70]!r}'
    src = src.replace(old, new, n)

# ── 1) shell_dmesg function after shell_svc_dump ────────────────────────
anchor1 = """        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn service: unexpected reply\\r\\n" as *const u8,
            33,
        );
    }
}

/// Lane-01 TAB completion:"""

fn1 = """        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn service: unexpected reply\\r\\n" as *const u8,
            33,
        );
    }
}

/// Lane-01 `dmesg` tail window: the verb drains the kernel's log ring
/// (SYS_KLOG_READ — a byte-exact mirror of the COM1 stream, including
/// everything this console mirrored through SYS_PRINT) but renders only
/// the last N bytes. The full pre-ring backlog can be tens of KiB, and
/// c2p carries one byte per queue slot: an unbounded dump would sit in
/// the drop path for minutes under the registry IPC flood. The stats
/// trailer still reports the total drained, so nothing is hidden — and
/// `dmesg -c` drains without printing when only a bookmark is wanted.
const SHELL_DMESG_TAIL: usize = 768;
const SHELL_DMESG_CHUNK: usize = 512;

/// `dmesg` / `dmesg -c`: kernel log ring reader. Drains the ring via
/// SYS_KLOG_READ (the kernel keeps the read cursor, so a second call
/// sees only new bytes), prints the last SHELL_DMESG_TAIL bytes of what
/// arrived plus a stats trailer. flags bit0 (KLOG_READ_F_CLEAR) drains
/// without rendering — the printed count is the discarded byte total.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_dmesg(shell_shmem: *mut SharedBuffer, flags: u64) {
    if flags & KLOG_READ_F_CLEAR != 0 {
        let ret = shell_syscall(SYS_KLOG_READ, 0, 0, KLOG_READ_F_CLEAR, 0, 0);
        if ret == u64::MAX {
            shell_write_str(
                shell_shmem,
                &raw const *b"dmesg: clear failed\\r\\n" as *const u8,
                20,
            );
            return;
        }
        shell_write_str(
            shell_shmem,
            &raw const *b"dmesg: cleared " as *const u8,
            15,
        );
        shell_print_u64(shell_shmem, ret & 0xFFFF_FFFF);
        shell_write_str(shell_shmem, &raw const *b" bytes\\r\\n" as *const u8, 8);
        return;
    }
    let mut chunk_raw = core::mem::MaybeUninit::<[u8; SHELL_DMESG_CHUNK]>::uninit();
    let chunk = chunk_raw.as_mut_ptr() as *mut u8;
    let mut tail_raw = core::mem::MaybeUninit::<[u8; SHELL_DMESG_TAIL]>::uninit();
    let tail = tail_raw.as_mut_ptr() as *mut u8;
    let mut tail_len = 0usize;
    let mut total: u64 = 0;
    let mut dropped: u64 = 0;
    loop {
        let ret = shell_syscall(
            SYS_KLOG_READ,
            chunk as u64,
            SHELL_DMESG_CHUNK as u64,
            0,
            0,
            0,
        );
        if ret == u64::MAX {
            shell_write_str(
                shell_shmem,
                &raw const *b"dmesg: read failed\\r\\n" as *const u8,
                19,
            );
            return;
        }
        let n = (ret & 0xFFFF_FFFF) as usize;
        dropped = ret >> 32;
        if n == 0 {
            break;
        }
        total += n as u64;
        if n >= SHELL_DMESG_TAIL {
            // Chunk alone covers the window — copy its last N bytes.
            let off = n - SHELL_DMESG_TAIL;
            let mut i = 0usize;
            while i < SHELL_DMESG_TAIL {
                let c = unsafe { asm_read_u8((chunk as usize + off + i) as *const u8) };
                unsafe { asm_write_u8((tail as usize + i) as *mut u8, c) };
                i += 1;
            }
            tail_len = SHELL_DMESG_TAIL;
        } else {
            // Shift the window left, dropping its oldest bytes, then
            // append the chunk.
            let keep = if tail_len + n > SHELL_DMESG_TAIL {
                SHELL_DMESG_TAIL - n
            } else {
                tail_len
            };
            let mut i = 0usize;
            while i < keep {
                let c = unsafe {
                    asm_read_u8((tail as usize + tail_len - keep + i) as *const u8)
                };
                unsafe { asm_write_u8((tail as usize + i) as *mut u8, c) };
                i += 1;
            }
            let mut i = 0usize;
            while i < n {
                let c = unsafe { asm_read_u8((chunk as usize + i) as *const u8) };
                unsafe { asm_write_u8((tail as usize + keep + i) as *mut u8, c) };
                i += 1;
            }
            tail_len = keep + n;
        }
    }
    if tail_len > 0 {
        shell_write_str(shell_shmem, tail, tail_len);
        // Land the stats trailer on its own line even if the ring cut
        // off mid-line.
        let last = unsafe { asm_read_u8((tail as usize + tail_len - 1) as *const u8) };
        if last != b'\\n' {
            shell_write_str(shell_shmem, &raw const *b"\\r\\n" as *const u8, 2);
        }
    }
    shell_write_str(
        shell_shmem,
        &raw const *b"dmesg: last " as *const u8,
        12,
    );
    shell_print_u64(shell_shmem, tail_len as u64);
    shell_write_str(shell_shmem, &raw const *b" of " as *const u8, 4);
    shell_print_u64(shell_shmem, total);
    shell_write_str(
        shell_shmem,
        &raw const *b" new bytes" as *const u8,
        10,
    );
    if dropped > 0 {
        shell_write_str(shell_shmem, &raw const *b", " as *const u8, 2);
        shell_print_u64(shell_shmem, dropped);
        shell_write_str(
            shell_shmem,
            &raw const *b" lost to ring overrun" as *const u8,
            21,
        );
    }
    shell_write_str(shell_shmem, &raw const *b"\\r\\n" as *const u8, 2);
}

/// Lane-01 TAB completion:"""
rep(anchor1, fn1)

# ── 2) dispatch arms in execute_command ────────────────────────────────
anchor2 = """        shell_write_str(
            shell_shmem,
            &raw const *b"\\x1b[2J\\x1b[H" as *const u8,
            7,
        );
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,"""
new2 = """        shell_write_str(
            shell_shmem,
            &raw const *b"\\x1b[2J\\x1b[H" as *const u8,
            7,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"dmesg" as *const u8, 5) {
        shell_dmesg(shell_shmem, 0);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"dmesg -c" as *const u8, 8) {
        shell_dmesg(shell_shmem, KLOG_READ_F_CLEAR);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"dmesg " as *const u8, 6) {
        shell_write_str(
            shell_shmem,
            &raw const *b"usage: dmesg [-c]\\r\\n" as *const u8,
            19,
        );
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,"""
rep(anchor2, new2)

# ── 3) help listing line ───────────────────────────────────────────────
anchor3 = """        shell_write_str(
            shell_shmem,
            &raw const *b"  clear         Clear the screen (ANSI erase + home)\\r\\n" as *const u8,
            55,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  keys: ^C/^U kill, BS/DEL erase, arrows move, up/down hist, TAB\\r\\n" as *const u8,
            66,
        );"""
new3 = """        shell_write_str(
            shell_shmem,
            &raw const *b"  clear         Clear the screen (ANSI erase + home)\\r\\n" as *const u8,
            55,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  dmesg [-c]    Kernel log ring (last 768B; -c clears)\\r\\n" as *const u8,
            59,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  keys: ^C/^U kill, BS/DEL erase, arrows move, up/down hist, TAB\\r\\n" as *const u8,
            66,
        );"""
rep(anchor3, new3)

# ── 4) help dmesg topic ────────────────────────────────────────────────
anchor4 = """        shell_write_str(
            shell_shmem,
            &raw const *b"  clear - clear the screen, ANSI erase + cursor home (alias: cls)\\r\\n  usage: clear\\r\\n" as *const u8,
            83,
        );
    } else {"""
new4 = """        shell_write_str(
            shell_shmem,
            &raw const *b"  clear - clear the screen, ANSI erase + cursor home (alias: cls)\\r\\n  usage: clear\\r\\n" as *const u8,
            83,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"dmesg" as *const u8, 5) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  dmesg - kernel log ring tail (768B); '-c' drains without printing\\r\\n  usage: dmesg [-c]\\r\\n" as *const u8,
            91,
        );
    } else {"""
rep(anchor4, new4)

io.open(P, 'w', encoding='utf-8', newline='').write(src)
print('OK delta_bytes=', len(src.encode('utf-8')) - len(orig.encode('utf-8')))
