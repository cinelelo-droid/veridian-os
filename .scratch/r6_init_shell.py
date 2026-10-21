import io

p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()

# ── 1. shell_cp_mv_command: -f flag + bit63 packing + usage ─────────
old = """/// `cp SRC DST` / `mv SRC DST` — the two-name file verbs, one shared
/// front-end (`op` picks SPAWN_OP_VFS_COPY=16 or SPAWN_OP_VFS_RENAME=17).
/// Request wire shape is the write path's flat region verbatim:
/// words[0] = src_len | dst_len<<32, words[1..7) = src bytes ++ dst
/// bytes, bounded 48 total. `cp` copies bytes through the svc staging
/// (READ the source end-to-end, CREATE+WRITE the destination — a real
/// tail extent); `mv` is the format-level rename — one superblock
/// sector, no extent moves. Both refuse a same-name pair and an
/// existing destination (the flat layout has no replace/truncate)."""
assert s.count(old) == 1, s.count(old)
new = """/// `cp [-f] SRC DST` / `mv SRC DST` — the two-name file verbs, one
/// shared front-end (`op` picks SPAWN_OP_VFS_COPY=16 or
/// SPAWN_OP_VFS_RENAME=17). Request wire shape is the write path's
/// flat region verbatim: words[0] = src_len | dst_len<<32 with the
/// FORCE bit at bit63 (`cp -f` only — `mv` is rename-over by
/// definition, the svc always sets the RENAME REPLACE flag),
/// words[1..7) = src bytes ++ dst bytes, bounded 48 total. `cp`
/// copies bytes through the svc staging (READ the source end-to-end,
/// CREATE+WRITE a missing destination, D3_VFS_TRUNCATE an existing
/// one under -f); `mv` is the format-level rename — one superblock
/// sector, no extent moves."""
assert s.count(new) == 0
s = s.replace(old, new)

old = """    let arg_ptr = (cmd_ptr as usize + verb_len) as *const u8;
    let arg_len = if cmd_len > verb_len { cmd_len - verb_len } else { 0 };
    let (src_ptr, src_len, dst_ptr, dst_len) = shell_file_data_args(arg_ptr, arg_len);
    if src_len == 0 || dst_len == 0 {
        shell_write_str(shell_shmem, &raw const *b"usage: " as *const u8, 7);
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b" <src> <dst>\\r\\n" as *const u8,
            14,
        );
        return;
    }"""
assert s.count(old) == 1, s.count(old)
new = """    let mut arg_ptr = (cmd_ptr as usize + verb_len) as *const u8;
    let mut arg_len = if cmd_len > verb_len { cmd_len - verb_len } else { 0 };
    // `cp -f`: the force-overwrite flag — a leading "-f" token before
    // the name pair, only on the copy verb. `mv` needs no flag: its
    // rename-over semantics are unconditional (the svc sets REPLACE).
    let mut force = false;
    while arg_len > 0 && unsafe { asm_read_u8(arg_ptr) } == b' ' {
        arg_ptr = (arg_ptr as usize + 1) as *const u8;
        arg_len -= 1;
    }
    if op == 16
        && arg_len >= 3
        && unsafe { asm_read_u8(arg_ptr) } == b'-'
        && unsafe { asm_read_u8((arg_ptr as usize + 1) as *const u8) } == b'f'
        && unsafe { asm_read_u8((arg_ptr as usize + 2) as *const u8) } == b' '
    {
        force = true;
        arg_ptr = (arg_ptr as usize + 3) as *const u8;
        arg_len -= 3;
    }
    let (src_ptr, src_len, dst_ptr, dst_len) = shell_file_data_args(arg_ptr, arg_len);
    if src_len == 0 || dst_len == 0 {
        shell_write_str(shell_shmem, &raw const *b"usage: " as *const u8, 7);
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        if op == 16 {
            shell_write_str(
                shell_shmem,
                &raw const *b" [-f] <src> <dst>\\r\\n" as *const u8,
                19,
            );
        } else {
            shell_write_str(
                shell_shmem,
                &raw const *b" <src> <dst>\\r\\n" as *const u8,
                14,
            );
        }
        return;
    }"""
s = s.replace(old, new)

# The "src+dst exceeds the 48-byte wire limit" block is shared —
# nothing to change there; the word0 pack gains the force bit.
old = """    unsafe {
        asm_write_u64(
            words_ptr,
            (src_len as u64) | ((dst_len as u64) << 32),
        )
    };
    let mut i = 0usize;
    while i < src_len {
        let c = unsafe { asm_read_u8((src_ptr as usize + i) as *const u8) };
        let wptr = (words_ptr as usize + 8 + (i / 8) * 8) as *mut u64;
        let cur = unsafe { asm_read_u64(wptr) };
        unsafe { asm_write_u64(wptr, cur | ((c as u64) << ((i % 8) * 8))) };
        i += 1;
    }"""
assert s.count(old) == 1, s.count(old)
new = """    unsafe {
        asm_write_u64(
            words_ptr,
            (src_len as u64) | ((dst_len as u64) << 32) | ((force as u64) << 63),
        )
    };
    let mut i = 0usize;
    while i < src_len {
        let c = unsafe { asm_read_u8((src_ptr as usize + i) as *const u8) };
        let wptr = (words_ptr as usize + 8 + (i / 8) * 8) as *mut u64;
        let cur = unsafe { asm_read_u64(wptr) };
        unsafe { asm_write_u64(wptr, cur | ((c as u64) << ((i % 8) * 8))) };
        i += 1;
    }"""
s = s.replace(old, new)

# ── 2. help topics: cp / mv / write ──────────────────────────────────
old = """    } else if raw_eq(topic_ptr, topic_len, &raw const *b"cp" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  cp - copy a file on the mounted volume\\r\\n  usage: cp <src> <dst>  (read+write via the vfs service; dst must not exist)\\r\\n"
                as *const u8,
            121,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"mv" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv - rename a file on the mounted volume\\r\\n  usage: mv <src> <dst>  (metadata only; dst must not exist)\\r\\n"
                as *const u8,
            106,
        );"""
assert s.count(old) == 1, s.count(old)
new = """    } else if raw_eq(topic_ptr, topic_len, &raw const *b"cp" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  cp - copy a file on the mounted volume\\r\\n  usage: cp [-f] <src> <dst>  (-f overwrites an existing dst;\\r\\n  plain cp refuses it)\\r\\n"
                as *const u8,
            119,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"mv" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv - rename a file on the mounted volume\\r\\n  usage: mv <src> <dst>  (metadata rename; overwrites an existing dst)\\r\\n"
                as *const u8,
            113,
        );"""
s = s.replace(old, new)

old = """            &raw const *b"  write - rewrite a file at offset 0\\r\\n  usage: write <name> <data>  (no truncate; creates a missing file\\r\\n  sized to the data; name+data <= 48 bytes)\\r\\n"
                as *const u8,
            147,"""
assert s.count(old) == 1, s.count(old)
new = """            &raw const *b"  write - rewrite a file (truncate+write)\\r\\n  usage: write <name> <data>  (existing file resizes to the data;\\r\\n  creates a missing file; name+data <= 48 bytes)\\r\\n"
                as *const u8,
            151,"""
s = s.replace(old, new)

# ── 3. top-level help list lines: write / cp / mv ────────────────────
old = """        shell_write_str(
            shell_shmem,
            &raw const *b"  write <name> <data>   Rewrite at offset 0\\r\\n"
                as *const u8,
            45,
        );"""
assert s.count(old) == 1, s.count(old)
new = """        shell_write_str(
            shell_shmem,
            &raw const *b"  write <name> <data>   Rewrite file (truncate+write)\\r\\n"
                as *const u8,
            55,
        );"""
s = s.replace(old, new)

old = """        shell_write_str(
            shell_shmem,
            &raw const *b"  cp <src> <dst>  Copy a file on the mounted volume\\r\\n"
                as *const u8,
            53,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv <src> <dst>  Rename a file (metadata only, no copy)\\r\\n"
                as *const u8,
            58,
        );"""
assert s.count(old) == 1, s.count(old)
new = """        shell_write_str(
            shell_shmem,
            &raw const *b"  cp [-f] <src> <dst>  Copy (-f overwrites an existing dst)\\r\\n"
                as *const u8,
            60,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv <src> <dst>  Rename a file (rename-over, no copy)\\r\\n"
                as *const u8,
            56,
        );"""
s = s.replace(old, new)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('init shell ok')
