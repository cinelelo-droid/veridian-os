import io, sys

P = 'init/src/main.rs'
data = open(P, 'rb').read().decode('utf-8')
data = data.replace('\r\n', '\n')
orig = data

def rep(old, new, count=1):
    global data
    n = data.count(old)
    assert n == count, f"expected {count}, found {n}: {old[:100]!r}"
    data = data.replace(old, new, count)

# ---------- 1. mod declaration ----------
rep("""mod registry_srv;
mod spawn_report;""",
    """mod registry_srv;
mod shellkeys;
mod spawn_report;""")

# ---------- 2. tail_redraw signature: blank_tail: bool -> blank_n: usize ----------
rep("""/// Re-echo the edit-buffer tail `buf[from..len]` so the on-screen text
/// matches the buffer after a mid-line mutation, then park the wire
/// cursor at cell `park` with BS bytes. `blank_tail` emits one ' ' at
/// cell `len` first — a shrink (mid-line BS/DEL) leaves the
/// former tail glyph visible one column past the new end otherwise.
/// A dumb serial line has no insert/delete-char mode: every mid-line
/// edit is spelled out as overwrite + reposition.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_tail_redraw(
    shell_shmem: *mut SharedBuffer,
    buf_ptr: *const u8,
    from: usize,
    len: usize,
    park: usize,
    blank_tail: bool,
) {
    let mut i = from;
    while i < len {
        let c = unsafe { asm_read_u8((buf_ptr as usize + i) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        i += 1;
    }
    // The cursor sits at cell `len` after the re-echo; a shrink's stale
    // glyph lives exactly there and the blanking ' ' covers it.
    let mut back = len;
    if blank_tail {
        if !shell_write_char(shell_shmem, b' ') {
            return;
        }
        back = len + 1;
    }
    while back > park {
        if !shell_write_char(shell_shmem, 0x08) {
            return;
        }
        back -= 1;
    }
}""",
    """/// Re-echo the edit-buffer tail `buf[from..len]` so the on-screen text
/// matches the buffer after a mid-line mutation, then park the wire
/// cursor at cell `park` with BS bytes. `blank_n` emits that many ' '
/// bytes starting at cell `len` — a shrink leaves former tail glyphs
/// visible past the new end otherwise (one cell for BS/DEL, the
/// killed-span length for ^W/^K).
/// A dumb serial line has no insert/delete-char mode: every mid-line
/// edit is spelled out as overwrite + reposition.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_tail_redraw(
    shell_shmem: *mut SharedBuffer,
    buf_ptr: *const u8,
    from: usize,
    len: usize,
    park: usize,
    blank_n: usize,
) {
    let mut i = from;
    while i < len {
        let c = unsafe { asm_read_u8((buf_ptr as usize + i) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        i += 1;
    }
    // The cursor sits at cell `len` after the re-echo; a shrink's stale
    // glyphs live in the `blank_n` cells from there, each covered by a
    // blanking ' '.
    let mut back = len;
    let mut b = 0usize;
    while b < blank_n {
        if !shell_write_char(shell_shmem, b' ') {
            return;
        }
        back += 1;
        b += 1;
    }
    while back > park {
        if !shell_write_char(shell_shmem, 0x08) {
            return;
        }
        back -= 1;
    }
}""")

rep("shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, false);",
    "shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, 0);")
rep("""    // BS lands the wire cursor on the removed cell; the redraw covers
    // it, blanks the stale end glyph, and re-parks at the insert point.
    if !shell_write_char(shell_shmem, 0x08) {
        return;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, true);""",
    """    // BS lands the wire cursor on the removed cell; the redraw covers
    // it, blanks the stale end glyph, and re-parks at the insert point.
    if !shell_write_char(shell_shmem, 0x08) {
        return;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, 1);""")
rep("""    *cmd_len -= 1;
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, true);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(""",
    """    *cmd_len -= 1;
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, 1);
}

/// Home-key family (CSI/SS3 H, CSI 1~/7~, Ctrl-A): park the insertion
/// cursor at column 0 — the wire move is one BS per covered cell, the
/// same retreat Left-arrow uses, run to the clamp.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_cursor_home(shell_shmem: *mut SharedBuffer, cmd_cur: &mut usize) {
    while *cmd_cur > 0 {
        if !shell_write_char(shell_shmem, 0x08) {
            return;
        }
        *cmd_cur -= 1;
    }
}

/// Single-slot kill buffer fill (^U/^K/^W kill, ^Y yanks): copy the
/// killed span out of the edit buffer before the mutation lands.
/// Saturates at the 128-byte slot; a newer kill replaces the older —
/// the readline kill-ring discipline at depth 1.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_kill_save(
    kill_ptr: *mut u8,
    kill_len: &mut usize,
    src_ptr: *const u8,
    src_len: usize,
) {
    let mut n = src_len;
    if n > 128 {
        n = 128;
    }
    let mut i = 0usize;
    while i < n {
        let c = unsafe { asm_read_u8((src_ptr as usize + i) as *const u8) };
        unsafe {
            asm_write_u8((kill_ptr as usize + i) as *mut u8, c);
        }
        i += 1;
    }
    *kill_len = n;
}

/// Ctrl-K (kill-line): kill `buf[cur..len]` into the kill buffer and
/// erase it on the wire — the tail cells get blanked and the cursor
/// re-parks where it sits (no-op at end of line). The redraw helper
/// spells it as zero tail bytes + the span's worth of blanks.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_kill_to_end(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    kill_ptr: *mut u8,
    kill_len: &mut usize,
) {
    if *cmd_cur >= *cmd_len {
        return;
    }
    let src = (cmd_buf_ptr as usize + *cmd_cur) as *const u8;
    let k = *cmd_len - *cmd_cur;
    shell_kill_save(kill_ptr, kill_len, src, k);
    *cmd_len = *cmd_cur;
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, k);
}

/// Ctrl-W (unix-word-rubout): kill the non-space run before the
/// insertion cursor plus the space run ahead of it — words here are
/// space-separated, matching every verb parser. The killed span goes
/// to the kill buffer; the tail slides left over the removed cells
/// (manual loop — same memmove-in-.text trap as insert/backspace),
/// the wire cursor retreats over the span, and the shifted tail
/// re-echoes with the stale cells blanked.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_kill_word_back(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    kill_ptr: *mut u8,
    kill_len: &mut usize,
) {
    let mut start = *cmd_cur;
    while start > 0 {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + start - 1) as *const u8) };
        if c != b' ' {
            break;
        }
        start -= 1;
    }
    while start > 0 {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + start - 1) as *const u8) };
        if c == b' ' {
            break;
        }
        start -= 1;
    }
    let k = *cmd_cur - start;
    if k == 0 {
        return;
    }
    let src = (cmd_buf_ptr as usize + start) as *const u8;
    shell_kill_save(kill_ptr, kill_len, src, k);
    let mut i = start;
    while i + k < *cmd_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i + k) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i) as *mut u8, c);
        }
        i += 1;
    }
    *cmd_len -= k;
    *cmd_cur = start;
    // Retreat the wire cursor over the killed cells, then redraw:
    // shifted tail + k blanks covering the stale cells, park at start.
    let mut back = k;
    while back > 0 {
        if !shell_write_char(shell_shmem, 0x08) {
            return;
        }
        back -= 1;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, start, *cmd_len, start, k);
}

/// Ctrl-L: clear the screen and re-render the prompt + edit buffer —
/// readline's clear-screen spelled inline (no dispatch runs on ^L, so
/// the ANSI pair and the prompt are emitted by hand). The insertion
/// cursor is re-parked mid-line if it sat there.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_line_redraw(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *const u8,
    cmd_len: usize,
    cmd_cur: &mut usize,
) {
    shell_write_str(shell_shmem, &raw const *b"\\x1b[2J\\x1b[H" as *const u8, 7);
    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);
    let mut i = 0usize;
    while i < cmd_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        i += 1;
    }
    let mut back = cmd_len;
    while back > *cmd_cur {
        if !shell_write_char(shell_shmem, 0x08) {
            return;
        }
        back -= 1;
    }
}

/// Ctrl-Y (yank): insert the kill buffer's span at the insertion
/// cursor. Mid-line the tail slides right by the span (manual loop —
/// same memmove trap), the yanked bytes echo over the stale cells,
/// then the shifted tail re-echoes and re-parks past the yank —
/// readline's point-after-yank convention. Refuses with BEL when the
/// span can't fit the 128-cell buffer, same contract as insert.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_yank(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    kill_ptr: *const u8,
    kill_len: usize,
) {
    if kill_len == 0 {
        return;
    }
    if *cmd_len + kill_len > 128 {
        let _ = shell_write_char(shell_shmem, 0x07);
        return;
    }
    let mut i = *cmd_len;
    while i > *cmd_cur {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i - 1) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i - 1 + kill_len) as *mut u8, c);
        }
        i -= 1;
    }
    let mut j = 0usize;
    while j < kill_len {
        let c = unsafe { asm_read_u8((kill_ptr as usize + j) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + *cmd_cur + j) as *mut u8, c);
        }
        j += 1;
    }
    *cmd_len += kill_len;
    *cmd_cur += kill_len;
    // Echo the yanked span (it overwrites stale tail cells), then the
    // shifted tail re-echoes + re-parks at the new cursor — the same
    // overwrite + redraw spelling a mid-line insert uses. Cursor-at-
    // end keeps the append fast path: the tail echo is empty.
    let mut e = *cmd_cur - kill_len;
    while e < *cmd_cur {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + e) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        e += 1;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, 0);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(""")

open(P, 'wb').write(data.replace('\n', '\r\n').encode('utf-8'))
print("steps 1-3 ok, changed:", data != orig)
