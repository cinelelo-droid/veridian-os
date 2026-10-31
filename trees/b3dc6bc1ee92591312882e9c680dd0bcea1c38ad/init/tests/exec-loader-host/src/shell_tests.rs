//! Lane-01 round-2 host tests for the interactive shell:
//!
//!  1. **Key-parse pins** — the real `shellkeys` tables (`bare_key`,
//!     `csi_final`, `esc_feed`) driven byte-for-byte the way
//!     `shell_main` drives them, so every readline-norm keybinding and
//!     every escape-machine edge (ESC restart, C0 passthrough,
//!     multi-digit param invalidation) is verified on the host.
//!
//!  2. **Help-coverage contract** — a source scan of `init/src/main.rs`
//!     that FAILS if any `execute_command` dispatch arm lacks both a
//!     `shell_help_topic` arm (`help <verb>`) and a bare-`help` listing
//!     mention, or if a help topic / listing entry has no dispatch
//!     arm. Self-auditing help: a new verb cannot ship undiscoverable.

use crate::shellkeys::{bare_key, csi_final, esc_feed, EscEvent, ShellEdit};

/// Caller-loop simulation: feeds `bytes` through the escape machine
/// and the bare-key table exactly the way `shell_main`'s byte loop
/// does (0x03 preempt included), returning the resolved action stream.
fn drive(bytes: &[u8]) -> Vec<ShellEdit> {
    let mut state = 0u8;
    let mut param = 0u8;
    let mut out = Vec::new();
    for &b in bytes {
        // Production preempts Ctrl-C ahead of the machine.
        if b == 0x03 {
            out.push(ShellEdit::Cancel);
            state = 0;
            param = 0;
            continue;
        }
        let mut act = bare_key(b);
        if state != 0 || b == 0x1B {
            match esc_feed(&mut state, &mut param, b) {
                EscEvent::Consume => continue,
                EscEvent::NotEscape => {}
                EscEvent::Action(a) | EscEvent::BareCtl(a) => act = a,
            }
        }
        out.push(act);
    }
    out
}

#[test]
fn bare_key_table_maps_readline_controls() {
    let cases: &[(u8, ShellEdit)] = &[
        (b'\n', ShellEdit::Submit),
        (b'\r', ShellEdit::Submit),
        (0x03, ShellEdit::Cancel),
        (0x08, ShellEdit::DeleteBack),
        (0x09, ShellEdit::TabComplete),
        (0x15, ShellEdit::KillLine),
        (0x7F, ShellEdit::DeleteAt),
        (0x01, ShellEdit::CursorHome),   // ^A
        (0x02, ShellEdit::CursorLeft),   // ^B
        (0x04, ShellEdit::DeleteAt),     // ^D
        (0x05, ShellEdit::CursorEnd),    // ^E
        (0x06, ShellEdit::CursorRight),  // ^F
        (0x0B, ShellEdit::KillToEnd),    // ^K
        (0x0C, ShellEdit::Redraw),       // ^L
        (0x0E, ShellEdit::HistoryDown),  // ^N
        (0x10, ShellEdit::HistoryUp),    // ^P
        (0x17, ShellEdit::KillWordBack), // ^W
        (0x19, ShellEdit::Yank),         // ^Y
    ];
    for &(k, want) in cases {
        assert_eq!(bare_key(k), want, "bare_key(0x{k:02X})");
    }
}

#[test]
fn bare_key_printables_insert_and_unmapped_swallow() {
    for k in 0x20u8..=0x7E {
        assert_eq!(bare_key(k), ShellEdit::Insert, "printable 0x{k:02X}");
    }
    // Unmapped C0 bytes (NUL, BEL, ^G, ^O, ^Q, ^R, ^S, ^T, ^V, ^X, ^Z,
    // ^\..^_) and all high bytes drop.
    for k in [0x00, 0x07, 0x0F, 0x11, 0x12, 0x13, 0x14, 0x16, 0x18, 0x1A,
              0x1B, 0x1C, 0x1D, 0x1E, 0x1F] {
        assert_eq!(bare_key(k), ShellEdit::None, "unmapped C0 0x{k:02X}");
    }
    for k in 0x80u8..=0xFF {
        assert_eq!(bare_key(k), ShellEdit::None, "high byte 0x{k:02X}");
    }
}

#[test]
fn csi_final_letters_and_tilde_params() {
    assert_eq!(csi_final(b'A', 0), ShellEdit::HistoryUp);
    assert_eq!(csi_final(b'B', 0), ShellEdit::HistoryDown);
    assert_eq!(csi_final(b'C', 0), ShellEdit::CursorRight);
    assert_eq!(csi_final(b'D', 0), ShellEdit::CursorLeft);
    assert_eq!(csi_final(b'H', 0), ShellEdit::CursorHome);
    assert_eq!(csi_final(b'F', 0), ShellEdit::CursorEnd);
    // Letter finals ignore the param (modified Home is still Home).
    assert_eq!(csi_final(b'H', 0xFF), ShellEdit::CursorHome);
    assert_eq!(csi_final(b'A', b'1'), ShellEdit::HistoryUp);
    // '~' finals dispatch on the first param digit.
    assert_eq!(csi_final(b'~', b'1'), ShellEdit::CursorHome);
    assert_eq!(csi_final(b'~', b'7'), ShellEdit::CursorHome);
    assert_eq!(csi_final(b'~', b'4'), ShellEdit::CursorEnd);
    assert_eq!(csi_final(b'~', b'8'), ShellEdit::CursorEnd);
    assert_eq!(csi_final(b'~', b'3'), ShellEdit::DeleteAt);
    // Insert/PgUp/PgDn and invalidated/absent params swallow.
    for p in [0, b'2', b'5', b'6', b'9', 0xFF] {
        assert_eq!(csi_final(b'~', p), ShellEdit::None, "tilde param {p:#04X}");
    }
    // Unknown finals swallow.
    for f in [b'Z', b'P', b'h', b'~' as u8 ^ 0x55] {
        assert_eq!(csi_final(f, 0), ShellEdit::None, "final {f:#04X}");
    }
}

#[test]
fn esc_csi_arrows() {
    for (seq, want) in [
        (b"\x1b[A" as &[u8], ShellEdit::HistoryUp),
        (b"\x1b[B", ShellEdit::HistoryDown),
        (b"\x1b[C", ShellEdit::CursorRight),
        (b"\x1b[D", ShellEdit::CursorLeft),
    ] {
        assert_eq!(drive(seq), vec![want], "seq {seq:?}");
    }
}

#[test]
fn esc_ss3_arrows_and_home_end() {
    for (seq, want) in [
        (b"\x1bOA" as &[u8], ShellEdit::HistoryUp),
        (b"\x1bOB", ShellEdit::HistoryDown),
        (b"\x1bOC", ShellEdit::CursorRight),
        (b"\x1bOD", ShellEdit::CursorLeft),
        (b"\x1bOH", ShellEdit::CursorHome), // SS3 Home (xterm app-mode)
        (b"\x1bOF", ShellEdit::CursorEnd),  // SS3 End
    ] {
        assert_eq!(drive(seq), vec![want], "seq {seq:?}");
    }
}

#[test]
fn esc_home_end_all_forms() {
    for (seq, want) in [
        (b"\x1b[H" as &[u8], ShellEdit::CursorHome),
        (b"\x1b[F", ShellEdit::CursorEnd),
        (b"\x1b[1~", ShellEdit::CursorHome),
        (b"\x1b[7~", ShellEdit::CursorHome),
        (b"\x1b[4~", ShellEdit::CursorEnd),
        (b"\x1b[8~", ShellEdit::CursorEnd),
        (b"\x1b[1;5H", ShellEdit::CursorHome), // Ctrl-Home
        (b"\x1b[1;5F", ShellEdit::CursorEnd),  // Ctrl-End
    ] {
        assert_eq!(drive(seq), vec![want], "seq {seq:?}");
    }
}

#[test]
fn esc_delete_and_param_invalidation() {
    assert_eq!(drive(b"\x1b[3~"), vec![ShellEdit::DeleteAt]);
    // Multi-digit params invalidate rather than misfire a single-digit
    // action — the r1 machine would have forward-deleted on 'ESC[31~'
    // (stale '3' param).
    assert_eq!(drive(b"\x1b[31~"), vec![ShellEdit::None]);
    assert_eq!(drive(b"\x1b[13~"), vec![ShellEdit::None]);
    // Modified-param Delete (Ctrl-Delete) likewise swallows.
    assert_eq!(drive(b"\x1b[3;5~"), vec![ShellEdit::None]);
    // Bracketed-paste and DEC private sequences stay swallowed.
    assert_eq!(drive(b"\x1b[200~"), vec![ShellEdit::None]);
    assert_eq!(drive(b"\x1b[?2004h"), vec![ShellEdit::None]);
    assert_eq!(drive(b"\x1b[?25h"), vec![ShellEdit::None]);
}

#[test]
fn esc_restart_on_stray_esc() {
    // The r1 machine ate the second ESC *and* the '[', leaking 'A' into
    // the line as text. Now the second ESC restarts the sequence.
    assert_eq!(drive(b"\x1b\x1b[A"), vec![ShellEdit::HistoryUp]);
    assert_eq!(drive(b"\x1b[\x1b[D"), vec![ShellEdit::CursorLeft]);
    assert_eq!(drive(b"\x1bO\x1b[B"), vec![ShellEdit::HistoryDown]);
    // Triple-nested: every ESC restarts cleanly.
    assert_eq!(drive(b"\x1b\x1b\x1b[A"), vec![ShellEdit::HistoryUp]);
}

#[test]
fn esc_c0_passthrough() {
    // ECMA-48: a C0 byte inside a sequence executes without disturbing
    // the pending sequence — previously eaten as a param byte (same
    // bug class as the swallowed Ctrl-C).
    assert_eq!(
        drive(b"\x1b[\x17A"),
        vec![ShellEdit::KillWordBack, ShellEdit::HistoryUp]
    );
    assert_eq!(
        drive(b"\x1b\x0c[D"),
        // A C0 after a *lone* ESC: the ESC dies and the control
        // executes (ECMA-48) — the following '[D' is then literal
        // text, typed as two Inserts.
        vec![ShellEdit::Redraw, ShellEdit::Insert, ShellEdit::Insert]
    );
    assert_eq!(drive(b"\x1b\x17"), vec![ShellEdit::KillWordBack]);
    assert_eq!(
        drive(b"\x1b[3\x7f~"),
        // 0x7F is >= 0x40: it *terminates* the sequence as an unknown
        // final (DEL is not a CSI final), then '~' is a printable byte.
        vec![ShellEdit::None, ShellEdit::Insert]
    );
}

#[test]
fn esc_swallows_and_metas() {
    // ESC x (Meta-style) swallows the pair — no action, no Insert.
    assert_eq!(drive(b"\x1bx"), Vec::<ShellEdit>::new());
    // Unknown CSI final swallows as Action(None).
    assert_eq!(drive(b"\x1b[Z"), vec![ShellEdit::None]);
    // Lone ESC then a normal key: ESC swallows, 'x' is eaten as the
    // sequence's final byte — never typed.
    assert_eq!(drive(b"\x1b\x5bx"), vec![ShellEdit::None]);
}

#[test]
fn esc_mixed_stream() {
    // Bare text, an arrow, more text — the Insert actions interleave.
    assert_eq!(
        drive(b"a\x1b[Ab"),
        vec![ShellEdit::Insert, ShellEdit::HistoryUp, ShellEdit::Insert]
    );
    // Ctrl-C preempts mid-sequence and resets it: the trailing 'A' is
    // a bare printable, not an arrow.
    assert_eq!(
        drive(b"\x1b[\x03A"),
        vec![ShellEdit::Cancel, ShellEdit::Insert]
    );
}

// ─────────────────────── help-coverage contract ───────────────────────

const MAIN_RS: &str = include_str!("../../../src/main.rs");

/// Slice `src` from `sig` to the next top-level `fn ` (or EOF).
fn fn_span<'a>(src: &'a str, sig: &str) -> &'a str {
    let start = src
        .find(sig)
        .unwrap_or_else(|| panic!("{sig}: function signature not found"));
    let rest = &src[start..];
    let end = rest.find("\nfn ").map(|i| start + i).unwrap_or(src.len());
    &src[start..end]
}

/// Collect every `*b"..."` literal appearing after each `anchor`
/// occurrence inside `body`, mapped through `verb_of` (dispatch verbs
/// carry trailing args: "dmesg -c" -> "dmesg", "help " -> "help").
fn verbs_after(body: &str, anchor: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut off = 0usize;
    while let Some(rel) = body[off..].find(anchor) {
        let mut i = off + rel + anchor.len();
        // Expect the `*b"` literal opener within a short window.
        let win = &body[i..usize::min(i + 40, body.len())];
        let Some(p) = win.find("*b\"") else {
            off = i;
            continue;
        };
        i += p + 3;
        let Some(e) = body[i..].find('"').map(|e| i + e) else {
            break;
        };
        let lit = &body[i..e];
        let verb = lit.split(' ').next().unwrap_or(lit);
        let verb = verb.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if !verb.is_empty() && !out.iter().any(|v| v == verb) {
            out.push(verb.to_string());
        }
        off = e;
    }
    out
}

/// Word-boundary containment: `w` appears in `hay` flanked by
/// non-alphanumeric bytes (so "ls" can't match inside "lsinit").
fn contains_word(hay: &str, w: &str) -> bool {
    hay.match_indices(w).any(|(i, _)| {
        let before_ok = i == 0 || !hay.as_bytes()[i - 1].is_ascii_alphanumeric();
        let after = i + w.len();
        let after_ok = after >= hay.len() || !hay.as_bytes()[after].is_ascii_alphanumeric();
        before_ok && after_ok
    })
}

/// The bare-`help` listing text: every `*b"..."` literal inside the
/// `help` arm of execute_command (from the "help" exact match to the
/// "help " prefix arm).
fn help_listing_text(exec_body: &str) -> String {
    let a = exec_body
        .find("*b\"help\" as *const u8, 4)")
        .expect("help arm not found in execute_command");
    let b = exec_body[a..]
        .find("*b\"help \" as *const u8, 5)")
        .map(|i| a + i)
        .expect("'help ' arm not found in execute_command");
    let region = &exec_body[a..b];
    let mut text = String::new();
    let mut off = 0usize;
    while let Some(p) = region[off..].find("*b\"") {
        let i = off + p + 3;
        let Some(e) = region[i..].find('"').map(|e| i + e) else {
            break;
        };
        text.push_str(&region[i..e]);
        text.push('\n');
        off = e;
    }
    text
}

/// Every dispatchable verb must have a `help <verb>` topic AND appear
/// in the bare `help` listing; every topic and every listing entry
/// must be dispatchable. The four legs together make help
/// self-auditing: a dispatch arm added without its docs fails here.
#[test]
fn shell_help_covers_every_dispatchable_verb() {
    // cp/mv/mkdir/rmdir dispatch lives in  (held
    // out of execute_command's frame for stack headroom — see its doc);
    // both spans feed the dispatch verb set.
    // cp/mv/mkdir/rmdir dispatch lives in `shell_pair_command` (held
    // out of execute_command's frame for stack headroom — see its doc);
    // both spans feed the dispatch verb set.
    let exec = format!(
        "{}{}",
        fn_span(MAIN_RS, "fn execute_command("),
        fn_span(MAIN_RS, "fn shell_pair_command(")
    );
    let exec = exec.as_str();
    let topics_fn = fn_span(MAIN_RS, "fn shell_help_topic(");

    let mut dispatch = verbs_after(exec, "raw_eq(cmd_ptr, cmd_len,");
    dispatch.extend(verbs_after(exec, "raw_starts_with(cmd_ptr, cmd_len,"));
    dispatch.sort();
    dispatch.dedup();
    assert!(
        dispatch.len() >= 15,
        "dispatch verb table looks too small ({dispatch:?}) — extraction broken?"
    );

    let mut topics = verbs_after(topics_fn, "raw_eq(topic_ptr, topic_len,");
    topics.sort();
    topics.dedup();

    let listing = help_listing_text(exec);
    assert!(
        listing.contains("Available commands:"),
        "help listing header missing — extraction broken?"
    );

    for v in &dispatch {
        assert!(
            topics.iter().any(|t| t == v),
            "dispatch verb '{v}' has no `help {v}` topic (shell_help_topic)"
        );
        assert!(
            contains_word(&listing, v),
            "dispatch verb '{v}' is missing from the bare 'help' listing"
        );
    }
    for t in &topics {
        assert!(
            dispatch.iter().any(|v| v == t),
            "help topic '{t}' has no dispatch arm in execute_command"
        );
    }
    // Every listing entry's own verb is dispatchable: entry literals
    // begin "  <lowercase word>" (the 'keys:' cheat-sheet line is
    // exempt — it lists keybindings, not a command).
    let mut off = 0usize;
    while let Some(p) = listing[off..].find("  ") {
        let i = off + p + 2;
        let rest = &listing[i..];
        let word: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        if !word.is_empty() && word.chars().next().unwrap().is_ascii_lowercase() && word != "keys" {
            assert!(
                dispatch.iter().any(|v| v == &word),
                "bare-'help' listing entry '{word}' has no dispatch arm"
            );
        }
        off = i;
    }
}
