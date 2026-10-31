//! Lane-01 shell key classification — the line editor's key parsing as
//! pure tables, shared two ways:
//!
//!  - `init/src/main.rs` runs it inside the ring-3 shell payload, where
//!    every reachable byte must live in `.shell.text` (the payload
//!    section mapped into the shell VSpace — a call into `.text`
//!    faults, the same trap that bit `ptr::copy`/`ptr.add`).
//!  - `init/tests/exec-loader-host` includes it by `#[path]` and runs
//!    the real state machine byte-for-byte under `cargo test`.
//!
//! Everything here is no_std, allocation-free, and lowers to integer
//! compares — no library calls at all.

/// Editing action a resolved key drives. The shell dispatches on this
/// instead of raw bytes so the *parse* (which bytes map to which
/// action) is a pure table the host tests pin exhaustively.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellEdit {
    /// Unmapped control byte / unknown escape sequence — swallow.
    None,
    /// Line feed or carriage return — submit. The \r\n complementary
    /// pair dedup lives at the dispatch site, not in this table.
    Submit,
    /// Ctrl-C line abort. The shell preempts 0x03 ahead of the escape
    /// machine (an abort arriving mid-sequence must still fire — it
    /// would be eaten as a param byte otherwise), so this variant is a
    /// table-level marker plus defense in depth at the dispatch site.
    Cancel,
    /// Printable byte — insert at the insertion cursor.
    Insert,
    /// Backspace (0x08): erase the byte before the cursor.
    DeleteBack,
    /// Forward-delete: the 0x7F DEL byte, Ctrl-D (readline
    /// delete-char; the empty-line EOF half has no meaning here), or a
    /// real Delete key (CSI 3 ~).
    DeleteAt,
    /// TAB completion (0x09).
    TabComplete,
    /// Ctrl-U: kill the whole line in place.
    KillLine,
    /// Ctrl-K: kill from the insertion cursor to end of line.
    KillToEnd,
    /// Ctrl-W: kill the word run before the cursor plus the whitespace
    /// run ahead of it (readline unix-word-rubout; words here are
    /// space-separated, matching every verb parser).
    KillWordBack,
    /// Ctrl-Y: yank the last killed span at the cursor (the shell's
    /// 1-deep kill ring, filled by ^U/^K/^W).
    Yank,
    /// Ctrl-L: clear the screen and re-render prompt + buffer.
    Redraw,
    /// Left arrow (CSI/SS3 D) or Ctrl-B — backward-char.
    CursorLeft,
    /// Right arrow (CSI/SS3 C) or Ctrl-F — forward-char.
    CursorRight,
    /// Home: CSI/SS3 H, CSI 1~/7~, or Ctrl-A — beginning-of-line.
    CursorHome,
    /// End: CSI/SS3 F, CSI 4~/8~, or Ctrl-E — end-of-line.
    CursorEnd,
    /// Up arrow (CSI/SS3 A) or Ctrl-P — history recall.
    HistoryUp,
    /// Down arrow (CSI/SS3 B) or Ctrl-N — leave history.
    HistoryDown,
}

/// Classify a byte that arrives OUTSIDE any escape sequence (the
/// bare-key table). Escape-introduced bytes never reach this — the
/// state machine owns them (see `esc_feed`).
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub fn bare_key(key: u8) -> ShellEdit {
    match key {
        b'\n' | b'\r' => ShellEdit::Submit,
        0x03 => ShellEdit::Cancel,
        0x08 => ShellEdit::DeleteBack,
        0x09 => ShellEdit::TabComplete,
        0x15 => ShellEdit::KillLine,
        0x7F => ShellEdit::DeleteAt,
        0x01 => ShellEdit::CursorHome, // ^A — beginning-of-line
        0x02 => ShellEdit::CursorLeft, // ^B — backward-char
        0x04 => ShellEdit::DeleteAt,   // ^D — delete-char
        0x05 => ShellEdit::CursorEnd,  // ^E — end-of-line
        0x06 => ShellEdit::CursorRight, // ^F — forward-char
        0x0B => ShellEdit::KillToEnd,  // ^K — kill-line
        0x0C => ShellEdit::Redraw,     // ^L — clear-screen + redraw
        0x0E => ShellEdit::HistoryDown, // ^N — next-history
        0x10 => ShellEdit::HistoryUp,  // ^P — previous-history
        0x17 => ShellEdit::KillWordBack, // ^W — unix-word-rubout
        0x19 => ShellEdit::Yank,       // ^Y — yank last kill
        0x20..=0x7E => ShellEdit::Insert,
        // Everything left: NUL, BEL, ^G-^J minus TAB, ^O, ^Q/^S flow
        // control, ^R, ^T, ^V, ^X, ^Z, ^\-^_ and 0x80+ — dropped. Of
        // the readline remainder, ^T (transpose) and ^R (reverse
        // search) are deliberately out of scope for a 128-cell editor.
        _ => ShellEdit::None,
    }
}

/// Classify a completed CSI/SS3 sequence by its final byte and the
/// first param digit `esc_feed` captured (0 = no param, 0xFF = a
/// multi-digit/parametrized sequence we deliberately do not decode —
/// `ESC[13~`/`ESC[3;5~` swallow instead of misfiring the single-digit
/// action). Modifier-parametrized letter finals (`ESC[1;5H` etc.)
/// still resolve to their base action: a modified Home is Home here.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub fn csi_final(final_byte: u8, param: u8) -> ShellEdit {
    match final_byte {
        b'A' => ShellEdit::HistoryUp,
        b'B' => ShellEdit::HistoryDown,
        b'C' => ShellEdit::CursorRight,
        b'D' => ShellEdit::CursorLeft,
        b'H' => ShellEdit::CursorHome,
        b'F' => ShellEdit::CursorEnd,
        b'~' => match param {
            b'1' | b'7' => ShellEdit::CursorHome,
            b'4' | b'8' => ShellEdit::CursorEnd,
            b'3' => ShellEdit::DeleteAt,
            _ => ShellEdit::None,
        },
        _ => ShellEdit::None,
    }
}

/// What `esc_feed` did with the byte it consumed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EscEvent {
    /// Byte eaten by the sequence machine (ESC introducer, param run,
    /// or an unknown sequence's swallow). No editor action.
    Consume,
    /// state-0 only: the byte is not ESC — the caller feeds it to the
    /// bare-key table. Never returned mid-sequence.
    NotEscape,
    /// The sequence completed and resolved to an editor action
    /// (`ShellEdit::None` = a swallowed unknown sequence — no action,
    /// and the \r\n pair dedup must not be disturbed, same as arrows).
    Action(ShellEdit),
    /// ECMA-48 C0 passthrough: a control byte arriving mid-sequence
    /// executes immediately WITHOUT disturbing the pending sequence
    /// (xterm semantics — previously such bytes were silently eaten as
    /// param bytes, the same class of bug the Ctrl-C preempt fixed).
    /// The sequence state is left untouched.
    BareCtl(ShellEdit),
}

/// Escape-sequence state machine — one byte in, one event out. States:
///   0 = ground (no sequence pending)
///   1 = ESC seen, awaiting `[` / `O` / another ESC
///   2 = CSI param/intermediate run, no param digit captured yet
///   3 = SS3 (ESC O), awaiting its single final byte
///   4 = CSI with a param digit captured (`param` = first digit byte,
///       0xFF once a second digit invalidates it)
///
/// Round-2 fixes vs. the previous hand-rolled machine:
///  - a second ESC inside a sequence RESTARTS it (state -> 1) instead
///    of being eaten as a param byte — `ESC ESC [ A` used to drop the
///    second ESC *and* the `[`, leaking `A` into the line as text.
///  - C0 control bytes mid-sequence pass through as `BareCtl` instead
///    of being eaten (see `EscEvent::BareCtl`).
///  - CSI param bytes are generalized from '3'-only to any digit, so
///    `ESC[1~`/`ESC[4~`/`ESC[7~`/`ESC[8~` (xterm/vt Home/End) resolve;
///    a second digit invalidates the param (0xFF) — `ESC[31~` swallows
///    rather than forward-deleting under a stale '3'.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub fn esc_feed(state: &mut u8, param: &mut u8, key: u8) -> EscEvent {
    match *state {
        0 => {
            if key == 0x1B {
                *state = 1;
                *param = 0;
                EscEvent::Consume
            } else {
                EscEvent::NotEscape
            }
        }
        1 => {
            if key == 0x1B {
                // ESC ESC — a fresh sequence restarts at state 1
                // (double-tapped ESC or a paste seam).
                EscEvent::Consume
            } else if key == b'[' {
                *state = 2;
                *param = 0;
                EscEvent::Consume
            } else if key == b'O' {
                *state = 3;
                EscEvent::Consume
            } else if key < 0x20 {
                // A C0 byte where a sequence introducer was expected:
                // the pending ESC dies and the control executes as its
                // bare self (ECMA-48) — otherwise 'ESC ^L' would eat
                // the ^L AND the following '[' would leak as text.
                *state = 0;
                EscEvent::BareCtl(bare_key(key))
            } else {
                // ESC x (Meta-style) — swallow the pair.
                *state = 0;
                EscEvent::Consume
            }
        }
        2 => {
            if key == 0x1B {
                // A new ESC aborts the pending CSI and restarts.
                *state = 1;
                EscEvent::Consume
            } else if key < 0x20 {
                EscEvent::BareCtl(bare_key(key))
            } else if key >= b'0' && key <= b'9' {
                *param = key;
                *state = 4;
                EscEvent::Consume
            } else if key < 0x40 {
                // Remaining param/intermediate bytes (':' ';' '<' '='
                // '>' '?', spaces, '!'..'/') — swallowed inside the run.
                EscEvent::Consume
            } else {
                *state = 0;
                EscEvent::Action(csi_final(key, 0))
            }
        }
        3 => {
            if key == 0x1B {
                *state = 1;
                EscEvent::Consume
            } else if key < 0x20 {
                EscEvent::BareCtl(bare_key(key))
            } else {
                *state = 0;
                EscEvent::Action(csi_final(key, 0))
            }
        }
        4 => {
            if key == 0x1B {
                *state = 1;
                EscEvent::Consume
            } else if key < 0x20 {
                EscEvent::BareCtl(bare_key(key))
            } else if key >= b'0' && key <= b'9' {
                // A second digit makes the param un-decodable for the
                // single-digit table — invalidate rather than keep the
                // stale first digit alive.
                *param = 0xFF;
                EscEvent::Consume
            } else if key < 0x40 {
                // Intermediate/param separator bytes (';' etc.) — the
                // first digit stays the effective param.
                EscEvent::Consume
            } else {
                let p = *param;
                *param = 0;
                *state = 0;
                EscEvent::Action(csi_final(key, p))
            }
        }
        _ => {
            // Corrupt state — reset to ground rather than wedge.
            *state = 0;
            *param = 0;
            EscEvent::Consume
        }
    }
}
