PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''    DYN_SPAWN_NEXT.store(row + 1, Ordering::Release);
    print("[spawn-srv] component spawned via `run`\\n");
    SPAWN_REPLY_OK
}

/// Spawn-service server loop: reply to the previous caller, then block''',
'''    DYN_SPAWN_NEXT.store(row + 1, Ordering::Release);
    print("[spawn-srv] component spawned via `run`\\n");
    SPAWN_REPLY_OK
}

/// `hexdump` server-side rendering: `data` is formatted as
/// offset/hex/ASCII lines into the svc span - `hexdump -C` style, 16
/// bytes per line. Input is capped at HEXDUMP_MAX_BYTES so a full dump
/// always fits the span; a larger member still yields a complete,
/// printable listing plus an explicit truncation trailer instead of a
/// hard reject - a hex viewer loses nothing by truncating.
/// Reply: SPAWN_REPLY_DATA|written_len.
fn spawn_fmt_hexdump(data: &[u8]) -> u64 {
    let shown = if data.len() > HEXDUMP_MAX_BYTES {
        HEXDUMP_MAX_BYTES
    } else {
        data.len()
    };
    let mut w = SvcWriter::new();
    let mut off = 0usize;
    // Worst-case line is 80 bytes: 8 offset digits + 2 + 16 cells of
    // 3 + group space + " |" + 16 ASCII + "|" + CRLF. The room check
    // keeps a truncated tail a clean trailer, never a half-row.
    while off < shown && w.room(80) {
        w.hex_val(off as u64, 8);
        w.bytes(b"  ");
        let mut i = 0usize;
        while i < 16 {
            if off + i < shown {
                w.hex_cell(data[off + i]);
            } else {
                w.bytes(b"   ");
            }
            if i == 7 {
                w.byte(b' ');
            }
            i += 1;
        }
        w.bytes(b" |");
        let mut i = 0usize;
        while i < 16 {
            if off + i < shown {
                let b = data[off + i];
                // Printable ASCII verbatim; the rest collapse to '.'.
                w.byte(if (0x20..0x7F).contains(&b) { b } else { b'.' });
            }
            i += 1;
        }
        w.bytes(b"|\\r\\n");
        off += 16;
    }
    if data.len() > shown {
        w.bytes(b"... (");
        w.u64_dec(shown as u64);
        w.bytes(b" of ");
        w.u64_dec(data.len() as u64);
        w.bytes(b" bytes shown)\\r\\n");
    } else if data.is_empty() {
        w.bytes(b"(empty file)\\r\\n");
    }
    print("[spawn-srv] hexdump served ");
    print_u64(shown as u64);
    print(" bytes\\n");
    SPAWN_REPLY_DATA | (w.pos as u64)
}

/// `cat <name>` / `hexdump <name>`: resolve the member in the
/// initramfs tar (exact name - unlike `run` there is no `.elf`
/// fallback) and stage the result in the svc span. `hex` selects the
/// server-side rendering: raw bytes (cat, SPAWN_REPLY_TOO_BIG past the
/// span cap) or a formatted hex+ASCII listing (hexdump, truncated with
/// a trailer past HEXDUMP_MAX_BYTES).
/// Reply: SPAWN_REPLY_DATA|len on success, status code otherwise.
fn spawn_op_read(out: &RecvOutput, hex: bool) -> u64 {
    if !SVC_PAGE_LIVE.load(Ordering::Acquire) {
        print("[spawn-srv] read refused: svc span not mapped\\n");
        return SPAWN_REPLY_SPAWN_FAILED;
    }
    let mut name = [0u8; 64];
    let name_len = spawn_unpack_name(out, &mut name);
    if name_len == 0 {
        return SPAWN_REPLY_BAD_NAME;
    }
    let base = INITRAMFS_BASE.load(Ordering::Acquire);
    let len = INITRAMFS_LEN.load(Ordering::Acquire);
    if base == 0 || len == 0 {
        print("[spawn-srv] read: no initramfs published\\n");
        return SPAWN_REPLY_SPAWN_FAILED;
    }
    let archive = tar::TarArchive::new(base as *const u8, len as usize);
    let Ok(name_str) = core::str::from_utf8(&name[..name_len]) else {
        print("[spawn-srv] read: name is not UTF-8\\n");
        return SPAWN_REPLY_BAD_NAME;
    };
    let Some(data) = archive.find_file(name_str) else {
        print("[spawn-srv] read: member not found\\n");
        return SPAWN_REPLY_NOT_FOUND;
    };
    if hex {
        return spawn_fmt_hexdump(data);
    }
    if data.len() > SVC_SPAN_SIZE {
        print("[spawn-srv] read: member exceeds span cap\\n");
        return SPAWN_REPLY_TOO_BIG;
    }
    if data.is_empty() {
        // Stage a note instead of a zero-length span so the user sees
        // the lookup succeeded rather than a silent no-op.
        let mut w = SvcWriter::new();
        w.bytes(b"(empty file)\\r\\n");
        return SPAWN_REPLY_DATA | (w.pos as u64);
    }
    // init-side mapping is RW - one bulk copy fills the span. The svc
    // span never aliases the initramfs window, so the copy cannot
    // overlap.
    unsafe {
        core::ptr::copy_nonoverlapping(data.as_ptr(), SVC_PAGE_VADDR as *mut u8, data.len());
    }
    print("[spawn-srv] read served ");
    print_u64(data.len() as u64);
    print(" bytes\\n");
    SPAWN_REPLY_DATA | (data.len() as u64)
}

/// Spawn-service server loop: reply to the previous caller, then block''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('E ok')
