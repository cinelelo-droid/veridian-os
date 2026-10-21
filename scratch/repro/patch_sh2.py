import io

p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8', newline='').read()

anchor = '''/// Shell-side VFS name scan shared by `touch`/`rm`/`write`: printable
/// charset + 32-byte wire bound. Returns the validated name length, or
/// 0 when the name is unusable (the caller already printed why via the
/// verb-specific message — this helper only answers true/false).
/// NOTE: `name_ptr` is advanced past leading spaces by the caller.'''
anchor = anchor.replace(chr(10), chr(13)+chr(10))
assert s.count(anchor) == 1, 'anchor'

body = '''/// `sh <name>` — run a script file's lines as shell commands.
///
/// Lookup is `cat`'s own path verbatim: the name is validated/packed
/// exactly like `shell_read_command` and SPAWN_OP_VFS_READ (op 8)
/// does the resolution — mounted volume when the vfs leg answers,
/// initramfs fallback when it does not (a clean name-miss on a mounted
/// volume is NOT_FOUND, not an initramfs retry — `cat` semantics).
/// The op's own bounds apply: the printable-byte scan refuses binaries
/// (SPAWN_REPLY_BINARY) and the svc span stages at most 8192 bytes
/// (VRD1FS files are bounded tighter at D3_VFS_STAGE_BYTES=2048).
///
/// Semantics (parse pinned in shellscript.rs, host-tested):
///   - the staged bytes are copied OUT of the svc span into an 8 KiB
///     stack buffer before the first line runs: every data op reply
///     (`cat`, `ls`, `stat`, `run` arg-staging...) reuses the same
///     span, so parsing in place would let a scripted verb corrupt
///     the un-run tail of the script;
///   - lines split on `\\n`; `line_clean` trims leading/trailing
///     ' '/'\\t' plus a trailing '\\r' — the same effective line the
///     interactive prompt's pre-dispatch trim feeds execute_command;
///   - empty lines and `#` comments (first byte after the trim) are
///     skipped; everything else dispatches through the SAME
///     execute_command interactive input uses — no special-casing, so
///     `run` spawns and `wait` joins exactly as typed;
///   - a line past SH_LINE_MAX (128, the interactive bound) is SKIPPED
///     fail-closed — a truncated `rm`/`write`/`kill` run is worse than
///     no run;
///   - a line's failure does NOT abort the script — execute_command
///     reports each verb's own error and returns; there is no status
///     channel for `sh -e` semantics to key on, so the honest contract
///     is continue-on-error;
///   - `sh` inside a script is refused by the depth guard above
///     (SH_MAX_DEPTH=1): the single-stack shell keeps one staging
///     frame per script and this frame is already it.
///
/// Output: `sh: running '<name>' (N bytes)` header, one `sh[i]> <line>`
/// marker per dispatched line (xtrace-style — interleaved with each
/// command's own output), a `sh: R ran, S skipped` trailer.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_sh_command(
    shell_shmem: *mut SharedBuffer,
    mut name_ptr: *const u8,
    mut name_len: usize,
    sh_depth: u64,
) {
    // Depth guard FIRST — a script-dispatched `sh` is refused here
    // before any work happens. Worst case is two live staging frames
    // (this refusal allocates the 8 KiB frame then returns unused);
    // the refusal itself can never re-enter.
    if !shellscript::sh_allowed(sh_depth) {
        shell_write_str(
            shell_shmem,
            &raw const *b"sh: nested script refused (depth cap is 1)\\r\\n" as *const u8,
            44,
        );
        return;
    }
    // Trim the argument — same leading/trailing rule as `run`.
    while name_len > 0 && unsafe { asm_read_u8(name_ptr) } == b' ' {
        name_ptr = (name_ptr as usize + 1) as *const u8;
        name_len -= 1;
    }
    while name_len > 0 {
        let c = unsafe { asm_read_u8((name_ptr as usize + name_len - 1) as *const u8) };
        if c == b' ' || c == b'\\t' {
            name_len -= 1;
        } else {
            break;
        }
    }
    if name_len == 0 {
        shell_write_str(
            shell_shmem,
            &raw const *b"usage: sh <name>\\r\\n" as *const u8,
            18,
        );
        return;
    }
    // The shared 32-byte wire-name scan (touch/rm/write use it too).
    if shell_vfs_name_scan(name_ptr, name_len) == 0 {
        shell_write_str(
            shell_shmem,
            &raw const *b"sh: invalid name (A-Z a-z 0-9 _ . -, max 32)\\r\\n" as *const u8,
            46,
        );
        return;
    }

    // Name packed little-endian into message words — identical to
    // shell_read_command's wire shape (integer math only, .text calls
    // are unmapped here).
    let mut words_raw = core::mem::MaybeUninit::<[u64; 7]>::uninit();
    let words_ptr = words_raw.as_mut_ptr() as *mut u64;
    let mut wi = 0usize;
    while wi < 7 {
        unsafe { asm_write_u64((words_ptr as usize + wi * 8) as *mut u64, 0) };
        wi += 1;
    }
    let mut i = 0usize;
    while i < name_len {
        let c = unsafe { asm_read_u8((name_ptr as usize + i) as *const u8) };
        let w = i / 8;
        let shift = (i % 8) * 8;
        let wptr = (words_ptr as usize + w * 8) as *mut u64;
        let cur = unsafe { asm_read_u64(wptr) };
        unsafe { asm_write_u64(wptr, cur | ((c as u64) << shift)) };
        i += 1;
    }
    let mut out_raw = core::mem::MaybeUninit::<[u64; 16]>::uninit();
    let out_ptr = out_raw.as_mut_ptr() as *mut u64;
    let mut oi = 0usize;
    while oi < 16 {
        unsafe { asm_write_u64((out_ptr as usize + oi * 8) as *mut u64, 0) };
        oi += 1;
    }
    let reply = shell_ipc_call(
        12,          // SHELL_CSPACE_SPAWN_SLOT
        8,           // SPAWN_OP_VFS_READ — the op `cat` uses
        0x5255_4E00, // SPAWN_LABEL
        ((name_len + 7) / 8) as u64,
        words_ptr as u64,
        out_ptr as u64,
        SHELL_SPAWN_CALL_US,
    );

    if reply == SYS_ERR_IPC_TIMEOUT || reply == u64::MAX {
        shell_write_str(
            shell_shmem,
            &raw const *b"sh: spawn service unavailable\\r\\n" as *const u8,
            31,
        );
        return;
    }
    if (reply >> 63) == 0 {
        // Typed refusal — same classes as `cat` reports.
        if reply == 1 {
            // SPAWN_REPLY_NOT_FOUND
            shell_write_str(shell_shmem, &raw const *b"sh: '" as *const u8, 5);
            shell_echo_span(shell_shmem, name_ptr, name_len);
            shell_write_str(
                shell_shmem,
                &raw const *b"' not found\\r\\n" as *const u8,
                11,
            );
        } else if reply == 4 {
            // SPAWN_REPLY_BAD_NAME
            shell_write_str(
                shell_shmem,
                &raw const *b"sh: invalid file name\\r\\n" as *const u8,
                23,
            );
        } else if reply == 10 {
            // SPAWN_REPLY_TOO_BIG — past the svc-span stage bound.
            shell_write_str(shell_shmem, &raw const *b"sh: '" as *const u8, 5);
            shell_echo_span(shell_shmem, name_ptr, name_len);
            shell_write_str(
                shell_shmem,
                &raw const *b"' exceeds the read staging bound\\r\\n" as *const u8,
                34,
            );
        } else if reply == 11 {
            // SPAWN_REPLY_BINARY — the cat-path printable scan.
            shell_write_str(shell_shmem, &raw const *b"sh: '" as *const u8, 5);
            shell_echo_span(shell_shmem, name_ptr, name_len);
            shell_write_str(
                shell_shmem,
                &raw const *b"' is binary (not a text script)\\r\\n" as *const u8,
                33,
            );
        } else if reply == 2 {
            // SPAWN_REPLY_SPAWN_FAILED — svc span absent.
            shell_write_str(
                shell_shmem,
                &raw const *b"sh: read unavailable (svc span absent)\\r\\n" as *const u8,
                40,
            );
        } else if reply == 13 {
            // SPAWN_REPLY_VFS_UNAVAILABLE — defensive; read verbs fall
            // back server-side rather than surfacing this today.
            shell_write_str(
                shell_shmem,
                &raw const *b"sh: vfs service unavailable\\r\\n" as *const u8,
                29,
            );
        } else {
            shell_write_str(
                shell_shmem,
                &raw const *b"sh: unexpected reply\\r\\n" as *const u8,
                22,
            );
        }
        return;
    }

    // SPAWN_REPLY_DATA|len — `len` bytes of script sit in the svc span.
    // Copy them to this frame's staging buffer FIRST: any data op the
    // dispatched lines perform rewrites the span.
    let mut staged = (reply & !(1u64 << 63)) as usize;
    if staged > shellscript::SH_SCRIPT_MAX {
        staged = shellscript::SH_SCRIPT_MAX;
    }
    let mut script_raw = core::mem::MaybeUninit::<[u8; 8192]>::uninit();
    let script_ptr = script_raw.as_mut_ptr() as *mut u8;
    let svc_page = 0x9400_0000usize; // SVC_PAGE_VADDR
    let mut ci = 0usize;
    while ci < staged {
        let c = unsafe { asm_read_u8((svc_page + ci) as *const u8) };
        unsafe { asm_write_u8((script_ptr as usize + ci) as *mut u8, c) };
        ci += 1;
    }

    // A zero-length read stages the server's human-readable
    // "(empty file)\\r\\n" note instead of a zero-length span (the cat
    // nicety — both read paths do it). For `sh` that is "0 lines":
    // report it rather than dispatch the note text as a command. The
    // wire cannot distinguish the note from a real 14-byte file with
    // that exact content — documented corner, same bytes either way.
    let note_ptr = &raw const *b"(empty file)\\r\\n" as *const u8;
    if staged == 14 {
        let mut same = true;
        let mut k = 0usize;
        while k < 14 {
            let a = unsafe { asm_read_u8((script_ptr as usize + k) as *const u8) };
            let b = unsafe { asm_read_u8((note_ptr as usize + k) as *const u8) };
            if a != b {
                same = false;
                break;
            }
            k += 1;
        }
        if same {
            shell_write_str(shell_shmem, &raw const *b"sh: '" as *const u8, 5);
            shell_echo_span(shell_shmem, name_ptr, name_len);
            shell_write_str(
                shell_shmem,
                &raw const *b"' is empty (0 lines)\\r\\n" as *const u8,
                22,
            );
            return;
        }
    }

    shell_write_str(
        shell_shmem,
        &raw const *b"sh: running '" as *const u8,
        13,
    );
    shell_echo_span(shell_shmem, name_ptr, name_len);
    shell_write_str(shell_shmem, &raw const *b"' (" as *const u8, 3);
    shell_print_u64(shell_shmem, staged as u64);
    shell_write_str(
        shell_shmem,
        &raw const *b" bytes)\\r\\n" as *const u8,
        9,
    );

    let mut off = 0usize;
    let mut lineno = 0u64;
    let mut ran = 0u64;
    let mut skipped = 0u64;
    while let Some((start, llen, kind, resume)) = unsafe {
        shellscript::next_line(script_ptr as *const u8, staged, off)
    } {
        lineno += 1; // physical file line — `sh[i]` matches the file
        off = resume;
        match kind {
            shellscript::LineKind::Command => {}
            _ => {
                skipped += 1; // Empty + Comment
                continue;
            }
        }
        if llen > shellscript::SH_LINE_MAX {
            skipped += 1;
            shell_write_str(
                shell_shmem,
                &raw const *b"sh: line " as *const u8,
                9,
            );
            shell_print_u64(shell_shmem, lineno);
            shell_write_str(
                shell_shmem,
                &raw const *b" over 128 bytes - skipped\\r\\n" as *const u8,
                27,
            );
            continue;
        }
        // xtrace-style marker: the physical line number plus the exact
        // bytes about to run — the serial log pairs each marker with
        // the command's own interleaved output.
        shell_write_str(shell_shmem, &raw const *b"sh[" as *const u8, 3);
        shell_print_u64(shell_shmem, lineno);
        shell_write_str(shell_shmem, &raw const *b"]> " as *const u8, 3);
        shell_echo_span(
            shell_shmem,
            (script_ptr as usize + start) as *const u8,
            llen,
        );
        shell_write_str(shell_shmem, &raw const *b"\\r\\n" as *const u8, 2);
        // The SAME dispatch the interactive Submit arm uses.
        execute_command(
            shell_shmem,
            (script_ptr as usize + start) as *const u8,
            llen,
            sh_depth + 1,
        );
        ran += 1;
    }

    shell_write_str(shell_shmem, &raw const *b"sh: " as *const u8, 4);
    shell_print_u64(shell_shmem, ran);
    shell_write_str(shell_shmem, &raw const *b" ran, " as *const u8, 6);
    shell_print_u64(shell_shmem, skipped);
    shell_write_str(
        shell_shmem,
        &raw const *b" skipped\\r\\n" as *const u8,
        10,
    );
}

'''

body = body.replace(chr(10), chr(13)+chr(10))
# Insert before the shell_vfs_name_scan doc comment.
new = body + anchor
s = s.replace(anchor, new, 1)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('ok, new size', len(s))
