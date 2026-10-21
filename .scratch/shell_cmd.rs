/// `cp SRC DST` / `mv SRC DST` — the two-name file verbs, one shared
/// front-end (`op` picks SPAWN_OP_VFS_COPY=16 or SPAWN_OP_VFS_RENAME=17).
/// Request wire shape is the write path's flat region verbatim:
/// words[0] = src_len | dst_len<<32, words[1..7) = src bytes ++ dst
/// bytes, bounded 48 total. `cp` copies bytes through the svc staging
/// (READ the source end-to-end, CREATE+WRITE the destination — a real
/// tail extent); `mv` is the format-level rename — one superblock
/// sector, no extent moves. Both refuse a same-name pair and an
/// existing destination (the flat layout has no replace/truncate).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_cp_mv_command(
    shell_shmem: *mut SharedBuffer,
    verb_ptr: *const u8,
    verb_len: usize,
    op: u64,
    arg_ptr: *const u8,
    arg_len: usize,
) {
    let (src_ptr, src_len, dst_ptr, dst_len) = shell_file_data_args(arg_ptr, arg_len);
    if src_len == 0 || dst_len == 0 {
        shell_write_str(shell_shmem, &raw const *b"usage: " as *const u8, 7);
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b" <src> <dst>\r\n" as *const u8,
            14,
        );
        return;
    }
    if shell_vfs_name_scan(src_ptr, src_len) == 0
        || shell_vfs_name_scan(dst_ptr, dst_len) == 0
    {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": invalid name (A-Z a-z 0-9 _ . -, max 32)\r\n" as *const u8,
            46,
        );
        return;
    }
    if raw_eq(src_ptr, src_len, dst_ptr, dst_len) {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": source and destination are the same\r\n" as *const u8,
            40,
        );
        return;
    }
    if src_len + dst_len > 48 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": src+dst exceeds the 48-byte wire limit\r\n" as *const u8,
            43,
        );
        return;
    }
    // words[0] = src_len|dst_len<<32; words[1..7] = flat src ++ dst —
    // the 48-byte region spawn_unpack_vfs_pair reads back.
    let mut words_raw = core::mem::MaybeUninit::<[u64; 7]>::uninit();
    let words_ptr = words_raw.as_mut_ptr() as *mut u64;
    let mut wi = 0usize;
    while wi < 7 {
        unsafe { asm_write_u64((words_ptr as usize + wi * 8) as *mut u64, 0) };
        wi += 1;
    }
    unsafe {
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
    }
    let mut j = 0usize;
    while j < dst_len {
        let c = unsafe { asm_read_u8((dst_ptr as usize + j) as *const u8) };
        let bi = src_len + j;
        let wptr = (words_ptr as usize + 8 + (bi / 8) * 8) as *mut u64;
        let cur = unsafe { asm_read_u64(wptr) };
        unsafe { asm_write_u64(wptr, cur | ((c as u64) << ((bi % 8) * 8))) };
        j += 1;
    }
    let mut out_raw = core::mem::MaybeUninit::<[u64; 16]>::uninit();
    let out_ptr = out_raw.as_mut_ptr() as *mut u64;
    let mut oi = 0usize;
    while oi < 16 {
        unsafe { asm_write_u64((out_ptr as usize + oi * 8) as *mut u64, 0) };
        oi += 1;
    }
    let reply = shell_ipc_call(
        12,
        op,
        0x5255_4E00,
        7,
        words_ptr as u64,
        out_ptr as u64,
        SHELL_SPAWN_CALL_US,
    );
    if reply == SYS_ERR_IPC_TIMEOUT {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn call timed out\r\n" as *const u8,
            22,
        );
    } else if reply == u64::MAX {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn call transport error\r\n" as *const u8,
            28,
        );
    } else if reply == 0 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, src_ptr, src_len);
        shell_write_str(shell_shmem, &raw const *b"' -> '" as *const u8, 6);
        shell_echo_span(shell_shmem, dst_ptr, dst_len);
        shell_write_str(shell_shmem, &raw const *b"'\r\n" as *const u8, 3);
    } else if reply == 1 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, src_ptr, src_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' not found\r\n" as *const u8,
            13,
        );
    } else if reply == 14 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, dst_ptr, dst_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' already exists\r\n" as *const u8,
            17,
        );
    } else if reply == 10 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": source exceeds the 2048-byte stage bound\r\n" as *const u8,
            45,
        );
    } else if reply == 4 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": invalid file name\r\n" as *const u8,
            21,
        );
    } else if reply == 13 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": vfs service unavailable\r\n" as *const u8,
            27,
        );
    } else if reply == 16 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": vfs refused (see serial log)\r\n" as *const u8,
            31,
        );
    } else {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": spawn service unavailable\r\n" as *const u8,
            29,
        );
    }
}

/// `mkdir`/`rmdir` — a documented REFUSAL, not an op. The audit is the
/// honest answer: VRD1FS is a flat, fixed six-entry layout — the
/// superblock entry carries {name, lba_start, byte_len, writable} and
/// nothing else, there is no directory node type, and the mount probe
/// rejects '/' inside a name outright. Nothing to mint, so the verb
/// refuses at the shell with the reason printed rather than emulating
/// a directory as a file (which would poison `ls`'s honest listing).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_mkdir_command(
    shell_shmem: *mut SharedBuffer,
    verb_ptr: *const u8,
    verb_len: usize,
) {
    shell_echo_span(shell_shmem, verb_ptr, verb_len);
    shell_write_str(
        shell_shmem,
        &raw const *b": VRD1FS is a flat layout - no directories\r\n" as *const u8,
        43,
    );
}

/// `help <topic>`: per-command detail. Aliases fold into their primary
