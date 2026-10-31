P = 'init/src/main.rs'
data = open(P, 'rb').read().decode('utf-8')
data = data.replace('\r\n', '\n')
orig = data

def rep(old, new, count=1):
    global data
    n = data.count(old)
    assert n == count, f"expected {count}, found {n}: {old[:100]!r}"
    data = data.replace(old, new, count)

# ---------- 4. kill buffer + esc_param vars + updated comment ----------
rep("""    let mut hist_len = 0usize;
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
    //   drive the history slot, and CSI/SS3 Left|Right, which move the
    //   insertion cursor: 1 = saw ESC, 2 = inside a CSI sequence
    //   until its final byte (0x40..=0x7E), 3 = SS3 (ESC O) awaiting its
    //   single final byte (application-mode arrows), 4 = CSI opened by
    //   a '3' param byte — a possible Delete key (ESC [ 3 ~),
    //   resolved on the final byte.
    let mut last_eol: u8 = 0;
    let mut esc_state: u8 = 0;""",
    """    let mut hist_len = 0usize;
    // True while the edit buffer holds a recalled history line — Down
    // only clears a recalled line, never a hand-typed one.
    let mut hist_active = false;
    // Single-slot kill buffer (lane-01 round-2): ^U/^K/^W copy their
    // killed span here and ^Y yanks it back — readline's kill ring at
    // depth 1. History/Ctrl-C never touch it.
    let mut kill_buf_raw = core::mem::MaybeUninit::<[u8; 128]>::uninit();
    let kill_buf_ptr = kill_buf_raw.as_mut_ptr() as *mut u8;
    let mut zi = 0usize;
    while zi < 128 {
        let p = (kill_buf_ptr as usize + zi) as *mut u8;
        unsafe {
            asm_write_u8(p, 0u8);
        }
        zi += 1;
    }
    let mut kill_len = 0usize;
    // Line-editing state (lane-01 hardening):
    // - last_eol remembers which terminator ended the previous line so the
    //   complementary half of a `\\r\\n` (or `\\n\\r`) pair is swallowed once —
    //   serial terminals and the polled-COM1 bridge can deliver both bytes,
    //   and without the dedup every Enter ran execute_command twice (the
    //   second on an empty buffer: a doubled blank prompt).
    // - esc_state/esc_param are the shared escape-sequence machine in
    //   shellkeys.rs (esc_feed): CSI/SS3 sequences resolve to editor
    //   actions (arrows, Home/End, Delete) while their raw bytes never
    //   reach the command line, C0 bytes mid-sequence pass through as
    //   bare controls, and a stray ESC restarts instead of leaking
    //   sequence bytes into the buffer.
    let mut last_eol: u8 = 0;
    let mut esc_state: u8 = 0;
    let mut esc_param: u8 = 0;""")

open(P, 'wb').write(data.replace('\n', '\r\n').encode('utf-8'))
print("step 4 ok, changed:", data != orig)
