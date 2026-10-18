# Lane-01 r2: mid-line cursor editing patch (insertion cursor + LEFT/RIGHT,
# mid-line insert/BS/DEL with tail redraw). Applies main.rs edits via
# exact-string replacement on the raw CRLF text. Em-dashes in anchors are
# spelled \u2014 so the script's own encoding can't break the match.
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

EMD = '\u2014'

# ------------------------------------------------------- line_replace --
# (1) cursor-aware whole-line replace: walk a mid-line cursor to end
# before the erase run; track cmd_cur alongside cmd_len.
sub('''/// Replace the whole edit buffer with `src[0..src_len]`: wire-erase the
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
}''',
'''/// Replace the whole edit buffer with `src[0..src_len]`: wire-erase the
/// current echo one glyph at a time (same BS SP BS as backspace), then
/// copy + echo the replacement. `src_len` must be <= the 128-byte edit
/// buffer. Used by the single-slot history (Up recall / Down clear).
/// The erase run assumes the wire cursor sits past the last glyph, so
/// a mid-line insertion cursor is walked to end first (covered-byte
/// re-echo); the cursor lands at end of the replacement — the recall
/// contract.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_line_replace(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    src_ptr: *const u8,
    src_len: usize,
) {
    shell_cursor_to_end(shell_shmem, cmd_buf_ptr, *cmd_len, cmd_cur);
    while *cmd_len > 0 {
        *cmd_len -= 1;
        shell_erase_char(shell_shmem);
    }
    *cmd_cur = 0;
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
    *cmd_cur = i;
}'''.replace('\u2014', EMD))

# ---------------------------------------------------------- history ----
# (2) history_up/down gain the cursor handle (pass-through to replace).
sub('''fn shell_history_up(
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
}''',
'''fn shell_history_up(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    hist_ptr: *const u8,
    hist_len: usize,
    hist_active: &mut bool,
) {
    if hist_len == 0 {
        return;
    }
    shell_line_replace(
        shell_shmem,
        cmd_buf_ptr,
        cmd_len,
        cmd_cur,
        hist_ptr,
        hist_len,
    );
    *hist_active = true;
}''')

sub('''fn shell_history_down(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    hist_active: &mut bool,
) {''',
'''fn shell_history_down(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    hist_active: &mut bool,
) {''')

sub('''    shell_line_replace(shell_shmem, cmd_buf_ptr, cmd_len, cmd_buf_ptr, 0);
    *hist_active = false;
}''',
'''    shell_line_replace(
        shell_shmem,
        cmd_buf_ptr,
        cmd_len,
        cmd_cur,
        cmd_buf_ptr,
        0,
    );
    *hist_active = false;
}''')

# ---------------------------------------------------------- helpers ----
# (3) new cursor/editing helpers between shell_history_down and raw_eq.
HELPERS = '''
/// Re-echo the edit-buffer tail `buf[from..len]` so the on-screen text
/// matches the buffer after a mid-line mutation, then park the wire
/// cursor at cell `park` with BS bytes. `blank_tail` emits one ' ' at
/// cell `len` first ''' + EMD + ''' a shrink (mid-line BS/DEL) leaves the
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
}

/// Walk the insertion cursor to end of line by re-echoing the covered
/// tail ''' + EMD + ''' the same wire trick Right-arrow uses (a dumb
/// terminal has no cursor-right byte). Whole-line erases (Ctrl-U kill,
/// history replace) assume the wire cursor sits past the last glyph;
/// run this first whenever the cursor could be mid-line.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_cursor_to_end(
    shell_shmem: *mut SharedBuffer,
    buf_ptr: *const u8,
    len: usize,
    cur: &mut usize,
) {
    while *cur < len {
        let c = unsafe { asm_read_u8((buf_ptr as usize + *cur) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        *cur += 1;
    }
}

/// Left-arrow (CSI D / SS3 D): retreat the insertion cursor one cell.
/// The wire move is a bare BS ''' + EMD + ''' the cursor retreats over the
/// glyph, which stays on screen (unlike erase's BS SP BS). Clamped at
/// column 0.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_cursor_left(shell_shmem: *mut SharedBuffer, cmd_cur: &mut usize) {
    if *cmd_cur == 0 {
        return;
    }
    if shell_write_char(shell_shmem, 0x08) {
        *cmd_cur -= 1;
    }
}

/// Right-arrow (CSI C / SS3 C): advance the insertion cursor one cell
/// by re-echoing the covered byte ''' + EMD + ''' it rewrites the glyph
/// already on that cell and walks the wire cursor one right. Clamped
/// at end of line.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_cursor_right(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *const u8,
    cmd_len: usize,
    cmd_cur: &mut usize,
) {
    if *cmd_cur >= cmd_len {
        return;
    }
    let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + *cmd_cur) as *const u8) };
    if shell_write_char(shell_shmem, c) {
        *cmd_cur += 1;
    }
}

/// Insert printable `key` at the insertion cursor. Cursor-at-end keeps
/// the original append+echo fast path. Mid-line the tail
/// `buf[cur..len]` slides one byte right by hand ''' + EMD + '''
/// core::ptr::copy would lower to a memmove CALL into .text, unmapped
/// in this VSpace (the same trap the history null() hit) ''' + EMD + ''' then
/// the new glyph echoes, the shifted tail re-echoes, and BS bytes park
/// the cursor on the cell after the inserted one.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_insert_byte(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
    key: u8,
) {
    if *cmd_len >= 128 {
        // Line buffer full: BEL hints the truncation; the byte is
        // dropped (tty-style) rather than wrapped.
        let _ = shell_write_char(shell_shmem, 0x07);
        return;
    }
    if *cmd_cur >= *cmd_len {
        // Append fast path ''' + EMD + ''' cursor parked at end of line.
        let p = (cmd_buf_ptr as usize + *cmd_len) as *mut u8;
        unsafe {
            asm_write_u8(p, key);
        }
        *cmd_len += 1;
        *cmd_cur += 1;
        let _ = shell_write_char(shell_shmem, key);
        return;
    }
    let mut i = *cmd_len;
    while i > *cmd_cur {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i - 1) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i) as *mut u8, c);
        }
        i -= 1;
    }
    unsafe {
        asm_write_u8((cmd_buf_ptr as usize + *cmd_cur) as *mut u8, key);
    }
    *cmd_len += 1;
    *cmd_cur += 1;
    if !shell_write_char(shell_shmem, key) {
        return;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, false);
}

/// Backspace (0x08): erase the byte BEFORE the insertion cursor. The
/// end-of-line fast path keeps the plain BS SP BS wire erase; mid-line
/// the tail slides left over the removed cell (manual loop ''' + EMD + '''
/// same memmove-in-.text trap as insert) and redraws, with one
/// blanking space covering the stale glyph the shrink leaves at the
/// old end.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_backspace(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
) {
    if *cmd_cur == 0 {
        return; // column-0 clamp ''' + EMD + ''' nothing before the cursor
    }
    if *cmd_cur == *cmd_len {
        *cmd_len -= 1;
        *cmd_cur -= 1;
        shell_erase_char(shell_shmem);
        return;
    }
    let mut i = *cmd_cur - 1;
    while i + 1 < *cmd_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i + 1) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i) as *mut u8, c);
        }
        i += 1;
    }
    *cmd_len -= 1;
    *cmd_cur -= 1;
    // BS lands the wire cursor on the removed cell; the redraw covers
    // it, blanks the stale end glyph, and re-parks at the insert point.
    if !shell_write_char(shell_shmem, 0x08) {
        return;
    }
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, true);
}

/// Delete (0x7F byte, and CSI 3 ~ from a real Delete key): erase the
/// byte AT the insertion cursor ''' + EMD + ''' forward erase. No-op at end
/// of line where nothing is covered; mid-line the tail slides left
/// over the cell and redraws in place ''' + EMD + ''' the wire cursor already
/// sits on it, so no leading BS. New split semantics: 0x7F used to
/// alias backspace; it is now forward-delete and 0x08 alone is BS.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_delete_at(
    shell_shmem: *mut SharedBuffer,
    cmd_buf_ptr: *mut u8,
    cmd_len: &mut usize,
    cmd_cur: &mut usize,
) {
    if *cmd_cur >= *cmd_len {
        return;
    }
    let mut i = *cmd_cur;
    while i + 1 < *cmd_len {
        let c = unsafe { asm_read_u8((cmd_buf_ptr as usize + i + 1) as *const u8) };
        unsafe {
            asm_write_u8((cmd_buf_ptr as usize + i) as *mut u8, c);
        }
        i += 1;
    }
    *cmd_len -= 1;
    shell_tail_redraw(shell_shmem, cmd_buf_ptr, *cmd_cur, *cmd_len, *cmd_cur, true);
}
'''

sub('''    *hist_active = false;
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''',
'''    *hist_active = false;
}
''' + HELPERS + '''
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''')

# ------------------------------------------------------------ state ----
# (4) cmd_cur state + updated esc_state legend.
sub('''    let mut cmd_len = 0usize;
    // Single-slot input history:''',
'''    let mut cmd_len = 0usize;
    // Insertion cursor: index in cmd_buf where the next printable byte
    // lands (0..=cmd_len); the wire cursor is always parked at this
    // cell. Left/Right move it (bare BS / covered-byte re-echo) and
    // mid-line insert/delete shift the tail + redraw; append, recall,
    // kill, and dispatch paths all re-park it at end of line.
    let mut cmd_cur = 0usize;
    // Single-slot input history:''')

sub('''Up|Down, which
    //   drive the history slot: 1 = saw ESC''',
'''Up|Down, which
    //   drive the history slot, and CSI/SS3 Left|Right, which move the
    //   insertion cursor: 1 = saw ESC''')

sub('''    //   until its final byte (0x40..=0x7E), 3 = SS3 (ESC O) awaiting its
    //   single final byte (application-mode arrows).
    let mut last_eol: u8 = 0;''',
'''    //   until its final byte (0x40..=0x7E), 3 = SS3 (ESC O) awaiting its
    //   single final byte (application-mode arrows), 4 = CSI opened by
    //   a '3' param byte ''' + EMD + ''' a possible Delete key (ESC [ 3 ~),
    //   resolved on the final byte.
    let mut last_eol: u8 = 0;''')

# --------------------------------------------------------- dispatch ----
# (5) escape-dispatch comment.
sub('''            // Escape-sequence handling runs ahead of everything else.
            // CSI/SS3 final 'A' (Up) recalls the history slot into the
            // edit buffer; final 'B' (Down) leaves it back to an empty
            // line. Every other sequence is still swallowed whole so a
            // pasted escape can't garbage the line. last_eol is NOT
            // reset here: an arrow between '\\r' and '\\n' must not break
            // the complementary-pair swallow or the '\\n' would submit
            // the just-recalled line immediately.''',
'''            // Escape-sequence handling runs ahead of everything else.
            // CSI/SS3 'A'/'B' (Up/Down) drive the history slot; 'C'/'D'
            // (Right/Left) move the insertion cursor; CSI '3' '~' is
            // the Delete key. Every other sequence is still swallowed
            // whole so a pasted escape can't garbage the line.
            // last_eol is NOT reset here: an arrow between '\\r' and
            // '\\n' must not break the complementary-pair swallow or
            // the '\\n' would submit the just-recalled line
            // immediately.''')

# (6) SS3 arm gains C/D; state-4 arm added ahead of the CSI arm.
sub('''                esc_state = 0;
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
            if esc_state == 2 {''',
'''                esc_state = 0;
                if key == b'A' {
                    shell_history_up(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                        hist_buf_ptr,
                        hist_len,
                        &mut hist_active,
                    );
                } else if key == b'B' {
                    shell_history_down(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                        &mut hist_active,
                    );
                } else if key == b'C' {
                    shell_cursor_right(
                        shell_shmem,
                        cmd_buf_ptr,
                        cmd_len,
                        &mut cmd_cur,
                    );
                } else if key == b'D' {
                    shell_cursor_left(shell_shmem, &mut cmd_cur);
                }
                continue;
            }
            if esc_state == 4 {
                // CSI opened by a '3' param byte: only the '~' final is
                // a real Delete key ''' + EMD + ''' a longer param list was
                // never "3~", so fall back to the generic CSI swallow.
                if key < 0x40 {
                    esc_state = 2;
                } else {
                    esc_state = 0;
                    if key == b'~' {
                        shell_delete_at(
                            shell_shmem,
                            cmd_buf_ptr,
                            &mut cmd_len,
                            &mut cmd_cur,
                        );
                    }
                }
                continue;
            }
            if esc_state == 2 {''')

# (7) CSI arm: '3' param -> state 4; finals gain C/D; calls gain cmd_cur.
sub('''            if esc_state == 2 {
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
            }''',
'''            if esc_state == 2 {
                if key == b'3' {
                    // Possible Delete key ''' + EMD + ''' ESC [ 3 ~. State 4
                    // owns the rest of the sequence.
                    esc_state = 4;
                } else if key >= 0x40 && key <= 0x7E {
                    esc_state = 0;
                    if key == b'A' {
                        shell_history_up(
                            shell_shmem,
                            cmd_buf_ptr,
                            &mut cmd_len,
                            &mut cmd_cur,
                            hist_buf_ptr,
                            hist_len,
                            &mut hist_active,
                        );
                    } else if key == b'B' {
                        shell_history_down(
                            shell_shmem,
                            cmd_buf_ptr,
                            &mut cmd_len,
                            &mut cmd_cur,
                            &mut hist_active,
                        );
                    } else if key == b'C' {
                        shell_cursor_right(
                            shell_shmem,
                            cmd_buf_ptr,
                            cmd_len,
                            &mut cmd_cur,
                        );
                    } else if key == b'D' {
                        shell_cursor_left(shell_shmem, &mut cmd_cur);
                    }
                }
                continue;
            }''')

# ------------------------------------------------------------ arms -----
# (8) Enter: reset cursor with the buffer.
sub('''                    cmd_len = 0;
                    hist_active = false;
                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);''',
'''                    cmd_len = 0;
                    cmd_cur = 0;
                    hist_active = false;
                    shell_write_str(shell_shmem, &raw const *b"veridian> " as *const u8, 10);''')

# (9) Ctrl-C: reset cursor with the buffer.
sub('''                    cmd_len = 0;
                    hist_active = false;
                    last_eol = 0;
                    shell_write_str(shell_shmem, &raw const *b"^C\\r\\n" as *const u8, 4);''',
'''                    cmd_len = 0;
                    cmd_cur = 0;
                    hist_active = false;
                    last_eol = 0;
                    shell_write_str(shell_shmem, &raw const *b"^C\\r\\n" as *const u8, 4);''')

# (10) Ctrl-U: walk to end, erase, reset cursor.
sub('''                    // the screen, not just the buffer.
                    while cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    hist_active = false;
                    last_eol = 0;
                }''',
'''                    // the screen, not just the buffer. A mid-line
                    // cursor walks to end first or the head glyphs
                    // would survive the erase.
                    shell_cursor_to_end(
                        shell_shmem,
                        cmd_buf_ptr,
                        cmd_len,
                        &mut cmd_cur,
                    );
                    while cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    cmd_cur = 0;
                    hist_active = false;
                    last_eol = 0;
                }''')

# (11) split the BS|DEL arm: 0x08 erases before, 0x7F erases at cursor.
BS_ARM = '''                0x08 | 0x7F => {
                    // Backspace (BS or DEL byte): drop from the buffer and
                    // erase on the wire ''' + EMD + ''' BS SP BS, not bare BS, or the
                    // glyph stays visible over the retreated cursor.
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    last_eol = 0;
                }'''
sub(BS_ARM,
'''                0x08 => {
                    // Backspace (0x08): erase the byte BEFORE the
                    // cursor ''' + EMD + ''' end of line keeps the BS SP BS
                    // wire erase; mid-line redraws the shifted tail.
                    shell_backspace(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                    );
                    last_eol = 0;
                }
                0x7F => {
                    // DEL byte: erase the byte AT the cursor ''' + EMD + '''
                    // the forward-delete half of the pair, the same
                    // action a real Delete key sends as CSI [ 3 ~.
                    // No-op at end of line (no covered cell). Split
                    // semantics: 0x7F no longer backspaces ''' + EMD + ''' 0x08
                    // is the BS byte.
                    shell_delete_at(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                    );
                    last_eol = 0;
                }''')

# (12) TAB: park cursor at end before completing (completion appends).
sub('''                    last_eol = 0;
                    shell_tab_complete(shell_shmem, cmd_buf_ptr, &mut cmd_len);
                }''',
'''                    last_eol = 0;
                    // Completion only appends at end of line ''' + EMD + '''
                    // walk a mid-line cursor there first so the echoed
                    // suffix lands after the tail, not over it.
                    shell_cursor_to_end(
                        shell_shmem,
                        cmd_buf_ptr,
                        cmd_len,
                        &mut cmd_cur,
                    );
                    shell_tab_complete(shell_shmem, cmd_buf_ptr, &mut cmd_len);
                    cmd_cur = cmd_len;
                }''')

# (13) printable arm -> insert-at-cursor.
sub('''                    if cmd_len < 128 {
                        let p = (cmd_buf_ptr as usize + cmd_len) as *mut u8;
                        unsafe {
                            asm_write_u8(p, key);
                        }
                        cmd_len += 1;
                        let _ = shell_write_char(shell_shmem, key);
                    } else {
                        // Line buffer full: BEL hints the truncation; the
                        // byte is dropped (tty-style) rather than wrapped.
                        let _ = shell_write_char(shell_shmem, 0x07);
                    }''',
'''                    shell_insert_byte(
                        shell_shmem,
                        cmd_buf_ptr,
                        &mut cmd_len,
                        &mut cmd_cur,
                        key,
                    );''')

# ------------------------------------------------------------ help -----
# (14) help keys line documents cursor editing.
NEW_KEYS = '  keys: ^C/^U kill, BS/DEL erase, arrows move, up/down hist, TAB'
sub('''            &raw const *b"  keys: ^C/^U kill line, BS erase, up/down history, TAB complete\\r\\n" as *const u8,
            66,''',
'''            &raw const *b"''' + NEW_KEYS.replace('\\', '\\\\') + '''\\r\\n" as *const u8,
            ''' + str(len(NEW_KEYS) + 2) + ''',''')

open(P, 'w', encoding='utf-8', newline='').write(s)
print('patch applied OK; new size', len(s.encode('utf-8')))
