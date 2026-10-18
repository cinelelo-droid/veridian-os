# Lane-01: input history (Up/Down, single slot) + TAB completion patch.
# Applies the main.rs edits via exact-string replacement (CRLF-normalized).
import sys

P = 'init/src/main.rs'
s = open(P, 'r', encoding='utf-8', newline='').read()
assert '\r\n' in s, 'expected CRLF file'

def sub(old, new, n=1):
    global s
    old_c = old.replace('\n', '\r\n')
    new_c = new.replace('\n', '\r\n')
    c = s.count(old_c)
    assert c == n, f'anchor matched {c}x (want {n}): {old[:70]!r}'
    s = s.replace(old_c, new_c)

# ---------------------------------------------------------------- helpers --
# (1) line-replace + history up/down helpers after shell_erase_char
sub('''fn shell_erase_char(shell_shmem: *mut SharedBuffer) {
    let _ = shell_write_char(shell_shmem, 0x08);
    let _ = shell_write_char(shell_shmem, b' ');
    let _ = shell_write_char(shell_shmem, 0x08);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''',
'''fn shell_erase_char(shell_shmem: *mut SharedBuffer) {
    let _ = shell_write_char(shell_shmem, 0x08);
    let _ = shell_write_char(shell_shmem, b' ');
    let _ = shell_write_char(shell_shmem, 0x08);
}

/// Replace the whole edit buffer with `src[0..src_len]`: wire-erase the
/// current echo one glyph at a time (same BS SP BS as backspace), then
/// copy + echo the replacement. `src_len` must be <= the 128-byte edit
/// buffer. Used by the single-slot history (Up recall / Down clear).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_line_replace(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    src_ptr: *const u8,
    src_len: usize,
) {
    while *cmd_len > 0 {
        *cmd_len -= 1;
        shell_erase_char(shell_shmem);
    }
    let mut i = 0usize;
    while i < src_len {
        let c = unsafe { asm_read_u8((src_ptr as usize + i) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i) as *mut u8, c);
        }
        if !shell_write_char(shell_shmem, c) {
            break;
        }
        i += 1;
    }
    *cmd_len = i;
}

/// Up-arrow: recall the single history slot into the edit buffer. A
/// hand-typed partial line is overwritten — the slot holds the last
/// SUBMITTED line, which is the recall contract. No-op when the slot
/// is empty (nothing submitted yet).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_history_up(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    hist_ptr: *const u8,
    hist_len: usize,
    hist_active: &mut bool,
) {
    if hist_len == 0 {
        return;
    }
    shell_line_replace(shell_shmem, cmd_buf_ptr, cmd_len, hist_ptr, hist_len);
    *hist_active = true;
}

/// Down-arrow: leave the history slot — back to a fresh empty line.
/// Only acts when the buffer came from a recall (`hist_active`), so a
/// hand-typed line is never clobbered by a stray Down.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_history_down(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    hist_active: &mut bool,
) {
    if !*hist_active {
        return;
    }
    shell_line_replace(shell_shmem, cmd_buf_ptr, cmd_len, core::ptr::null(), 0);
    *hist_active = false;
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''')

# ------------------------------------------------------------ tab complete --
# (2) shell_tab_complete after shell_svc_dump, before shell_kill_command
sub('''        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn service: unexpected reply\\r\\n" as *const u8,
            33,
        );
    }
}

/// `kill <idx>`''',
'''        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"spawn service: unexpected reply\\r\\n" as *const u8,
            33,
        );
    }
}

/// Lane-01 TAB completion: completes the name argument of `run`,
/// `cat`, and `hexdump` against the initramfs listing the spawn
/// service already publishes — SPAWN_OP_LS stages the same
/// `  <size>  <name>` table in the svc page (SVC_PAGE_VADDR) that `ls`
/// streams out. Unique-prefix only: zero or multiple matches is a
/// silent no-op (no bell), as is a non-completable command line —
/// TAB never inserts a literal space anymore. On a unique match the
/// remaining suffix is appended to the buffer and echoed, plus a
/// trailing space when one fits.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_tab_complete(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
) {
    let buf_len = *cmd_len;
    // First space splits the verb from the argument tail.
    let mut sp = 0usize;
    while sp < buf_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + sp) as *const u8) };
        if c == b' ' {
            break;
        }
        sp += 1;
    }
    if sp == buf_len {
        return; // still typing the verb — nothing to complete against
    }
    let verb_ok = raw_eq(cmd_buf_ptr, sp, &raw const *b"run" as *const u8, 3)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"cat" as *const u8, 3)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"hexdump" as *const u8, 7);
    if !verb_ok {
        return;
    }
    // Skip the space run after the verb; the argument runs to end of
    // line and must be a single word — a space inside it means a second
    // argument already exists, which this completion does not handle.
    let mut arg = sp;
    while arg < buf_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + arg) as *const u8) };
        if c != b' ' {
            break;
        }
        arg += 1;
    }
    let mut w = arg;
    while w < buf_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + w) as *const u8) };
        if c == b' ' {
            return;
        }
        w += 1;
    }
    let arg_len = buf_len - arg;
    let arg_ptr = (cmd_buf_ptr as usize + arg) as *const u8;

    // Writable reply buffer in the shell VSpace (RecvOutput-sized) —
    // same call shape as shell_svc_dump, op = SPAWN_OP_LS.
    let mut out_raw = core::mem::MaybeUninit::<[u64; 16]>::uninit();
    let out_ptr = out_raw.as_mut_ptr() as *mut u64;
    let mut oi = 0usize;
    while oi < 16 {
        // Integer-address arithmetic only — see shell_run_command.
        unsafe { asm_write_u64((out_ptr as usize + oi * 8) as *mut u64, 0) };
        oi += 1;
    }
    let reply = shell_ipc_call(
        12,          // SHELL_CSPACE_SPAWN_SLOT
        2,           // SPAWN_OP_LS
        0x5255_4E00, // SPAWN_LABEL
        0,
        0,
        out_ptr as u64,
        10_000_000,
    );
    if reply == SYS_ERR_IPC_TIMEOUT || reply == u64::MAX || (reply >> 63) == 0 {
        return; // service dead or refused — completion silently no-ops
    }
    let mut list_len = (reply & !(1u64 << 63)) as usize;
    if list_len > 8192 {
        list_len = 8192; // mapped svc span cap — see shell_svc_stream
    }
    let page = 0x9400_0000usize; // SVC_PAGE_VADDR (read-only in this VSpace)

    // Skip the `initramfs contents (N entries):` header line.
    let mut ls = 0usize;
    while ls < list_len {
        let c = unsafe { asm_read_u8((page + ls) as *const u8) };
        ls += 1;
        if c == b'\\n' {
            break;
        }
    }
    // Scan entry rows: layout is '  ' + 8-col padded size + '  ' + name
    // (see spawn_op_ls). The column sanity check keeps the optional
    // '  ... (truncated)' trailer from being parsed as a name.
    let mut matches = 0usize;
    let mut m_off = 0usize;
    let mut m_len = 0usize;
    while ls < list_len {
        let mut eol = ls;
        while eol < list_len {
            let c = unsafe { asm_read_u8((page + eol) as *const u8) };
            if c == b'\\n' {
                break;
            }
            eol += 1;
        }
        let mut rend = eol;
        if rend > ls {
            let c = unsafe { asm_read_u8((page + rend - 1) as *const u8) };
            if c == b'\\r' {
                rend -= 1;
            }
        }
        let mut ok = rend >= ls + 12;
        if ok {
            let c0 = unsafe { asm_read_u8((page + ls) as *const u8) };
            let c1 = unsafe { asm_read_u8((page + ls + 1) as *const u8) };
            let c10 = unsafe { asm_read_u8((page + ls + 10) as *const u8) };
            let c11 = unsafe { asm_read_u8((page + ls + 11) as *const u8) };
            ok = c0 == b' ' && c1 == b' ' && c10 == b' ' && c11 == b' ';
        }
        let mut d = 2usize;
        while ok && d < 10 {
            let c = unsafe { asm_read_u8((page + ls + d) as *const u8) };
            if !(c == b' ' || (c >= b'0' && c <= b'9')) {
                ok = false;
            }
            d += 1;
        }
        if ok {
            let n_off = ls + 12;
            let n_len = rend - n_off;
            if raw_starts_with((page + n_off) as *const u8, n_len, arg_ptr, arg_len) {
                matches += 1;
                m_off = n_off;
                m_len = n_len;
            }
        }
        ls = if eol < list_len { eol + 1 } else { list_len };
    }
    if matches != 1 {
        return; // zero or ambiguous prefix — silent no-op
    }
    // Append the completion suffix (name tail past the typed prefix)
    // plus a trailing space when they fit the 128-byte edit buffer.
    let suffix = m_len - arg_len;
    if *cmd_len + suffix > 128 {
        return;
    }
    let mut j = 0usize;
    while j < suffix {
        let c = unsafe { asm_read_u8((page + m_off + arg_len + j) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + *cmd_len) as *mut u8, c);
        }
        *cmd_len += 1;
        let _ = shell_write_char(shell_shmem, c);
        j += 1;
    }
    if *cmd_len < 128 {
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + *cmd_len) as *mut u8, b' ');
        }
        *cmd_len += 1;
        let _ = shell_write_char(shell_shmem, b' ');
    }
}

/// `kill <idx>`''')

# ------------------------------------------------------------------ state --
# (3) history buffer + state after cmd_len, updated comment
sub('''    let mut cmd_len = 0usize;
    // Line-editing state (lane-01 hardening):
    // - last_eol remembers which terminator ended the previous line so the
    //   complementary half of a `\\r\\n` (or `\\n\\r`) pair is swallowed once —
    //   serial terminals and the polled-COM1 bridge can deliver both bytes,
    //   and without the dedup every Enter ran execute_command twice (the
    //   second on an empty buffer: a doubled blank prompt).
    // - esc_state swallows ESC-introduced sequences (arrow keys, Home/End,
    //   …) so their raw bytes never reach the command line: 1 = saw ESC,
    //   2 = inside a CSI sequence until its final byte (0x40..=0x7E).
    let mut last_eol: u8 = 0;
    let mut esc_state: u8 = 0;
''',
'''    let mut cmd_len = 0usize;
    // Single-slot input history: the last SUBMITTED line, copied out of
    // cmd_buf at dispatch so Up recall survives the buffer being reset.
    let mut hist_buf_raw = core::mem::MaybeUninit::<[u8; 128]>::uninit();
    let hist_buf_ptr = hist_buf_raw.as_mut_ptr() as *mut u8;
    let mut zi = 0usize;
    while zi < 128 {
        let p = (hist_buf_ptr as usize + zi) as *mut u8;
        unsafe {
            asm_write_u8(p, 0u8);
        }
        zi += 1;
    }
    let mut hist_len = 0usize;
    // True while the edit buffer holds a recalled history line — Down
    // only clears a recalled line, never a hand-typed one.
    let mut hist_active = false;
    // Line-editing state (lane-01 hardening):
    // - last_eol remembers which terminator ended the previous line so the
    //   complementary half of a `\\r\\n` (or `\\n\\r`) pair is swallowed once —
    //   serial terminals and the polled-COM1 bridge can deliver both bytes,
    //   and without the dedup every Enter ran execute_command twice (the
    //   second on an empty buffer: a doubled blank prompt).
    // - esc_state swallows ESC-introduced sequences so their raw bytes
    //   never reach the command line — except CSI/SS3 Up|Down, which
    //   drive the history slot: 1 = saw ESC, 2 = inside a CSI sequence
    //   until its final byte (0x40..=0x7E), 3 = SS3 (ESC O) awaiting its
    //   single final byte (application-mode arrows).
    let mut last_eol: u8 = 0;
    let mut esc_state: u8 = 0;
''')

# --------------------------------------------------------------- dispatch --
# (4) escape-state machine: CSI/SS3 A/B -> history
sub('''            // Escape-sequence swallow runs ahead of everything else.
            if esc_state == 2 {
                if key >= 0x40 && key <= 0x7E {
                    esc_state = 0;
                }
                continue;
            }
            if esc_state == 1 {
                esc_state = if key == b'[' { 2 } else { 0 };
                continue;
            }
            if key == 0x1B {
                esc_state = 1;
                continue;
            }
''',
'''            // Escape-sequence handling runs ahead of everything else.
            // CSI/SS3 final 'A' (Up) recalls the history slot into the
            // edit buffer; final 'B' (Down) leaves it back to an empty
            // line. Every other sequence is still swallowed whole so a
            // pasted escape can't garbage the line. last_eol is NOT
            // reset here: an arrow between '\\r' and '\\n' must not break
            // the complementary-pair swallow or the '\\n' would submit
            // the just-recalled line immediately.
            if esc_state == 3 {
                // SS3: ESC O <final> — application-mode arrows.
                esc_state = 0;
                if key == b'A' {
                    shell_history_up(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        hist_buf_ptr,
                        hist_len,
                        &mut hist_active,
                    );
                } else if key == b'B' {
                    shell_history_down(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut hist_active,
                    );
                }
                continue;
            }
            if esc_state == 2 {
                if key >= 0x40 && key <= 0x7E {
                    esc_state = 0;
                    if key == b'A' {
                        shell_history_up(
                            shell_shmem,
                            cmd_buf_ptr,
                            &mut cmd_len,
                            hist_buf_ptr,
                            hist_len,
                            &mut hist_active,
                        );
                    } else if key == b'B' {
                        shell_history_down(
                            shell_shmem,
                            cmd_buf_ptr,
                            &mut cmd_len,
                            &mut hist_active,
                        );
                    }
                }
                continue;
            }
            if esc_state == 1 {
                if key == b'[' {
                    esc_state = 2;
                } else if key == b'O' {
                    esc_state = 3;
                } else {
                    esc_state = 0;
                }
                continue;
            }
            if key == 0x1B {
                esc_state = 1;
                continue;
            }
''')

# -------------------------------------------------------------- key arms --
# (5) Enter: store submitted line into the history slot; ^C/^U drop hist_active
sub('''                    if eff_len > 0 {
                        execute_command(shell_shmem, eff_ptr, eff_len);
                    }
                    cmd_len = 0;
                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);
                }
                0x03 => {
                    // Ctrl-C: cancel the line — standard shell affordance,
                    // also the escape hatch when a half-typed command is
                    // no longer wanted (e.g. mistyped `run` mid-init).
                    cmd_len = 0;
                    last_eol = 0;
''',
'''                    if eff_len > 0 {
                        // Record the trimmed line into the single history
                        // slot before dispatch — Up recalls exactly what
                        // ran (the effective line, not the raw buffer).
                        let mut hi = 0usize;
                        while hi < eff_len {
                            let c = unsafe {
                                asm_read_u8((eff_ptr as usize + hi) as *const u8)
                            };
                            unsafe {
                                asm_write_u8(
                                    (hist_buf_ptr as usize + hi) as *mut u8,
                                    c,
                                );
                            }
                            hi += 1;
                        }
                        hist_len = eff_len;
                        execute_command(shell_shmem, eff_ptr, eff_len);
                    }
                    cmd_len = 0;
                    hist_active = false;
                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);
                }
                0x03 => {
                    // Ctrl-C: cancel the line — standard shell affordance,
                    // also the escape hatch when a half-typed command is
                    // no longer wanted (e.g. mistyped `run` mid-init).
                    cmd_len = 0;
                    hist_active = false;
                    last_eol = 0;
''')

sub('''                    while cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    last_eol = 0;
                }
                0x08 | 0x7F => {''',
'''                    while cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    hist_active = false;
                    last_eol = 0;
                }
                0x08 | 0x7F => {''')

# (6) TAB arm -> completion
sub('''                0x09 => {
                    // Tab has no completion to expand to — a literal
                    // space keeps `run<TAB>x` parsing like `run x`.
                    last_eol = 0;
                    if cmd_len < 128 {
                        let p = (cmd_buf_ptr as usize + cmd_len) as *mut u8;
                        unsafe {
                            asm_write_u8(p, b' ');
                        }
                        cmd_len += 1;
                        let _ = shell_write_char(shell_shmem, b' ');
                    } else {
                        let _ = shell_write_char(shell_shmem, 0x07);
                    }
                }''',
'''                0x09 => {
                    // TAB: complete the name argument of run/cat/hexdump
                    // against the spawn service's initramfs listing
                    // (SPAWN_OP_LS staged in the svc page). Unique
                    // prefix only; everything else is a silent no-op.
                    last_eol = 0;
                    shell_tab_complete(shell_shmem, cmd_buf_ptr, &mut cmd_len);
                }''')

# (7) help keys line — document history + completion
sub('''&raw const *b"  keys: ^C cancel line, ^U erase line, ^?/BS backspace\\r\\n" as *const u8,
            56,''',
'''&raw const *b"  keys: ^C/^U kill line, BS erase, up/down history, TAB complete\\r\\n" as *const u8,
            66,''')

open(P, 'w', encoding='utf-8', newline='').write(s)
print('patched OK')
