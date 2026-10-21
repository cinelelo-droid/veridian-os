//! Lane-01 `sh <name>` host tests — the real `shellscript` parser
//! functions (`next_line`/`line_end`/`line_clean`/`line_kind`/
//! `sh_allowed`) driven byte-for-byte the way `shell_sh_command` drives
//! them, plus a full-script walker that replays the shell loop's split
//! → trim → classify → cap decision over whole byte strings.

use crate::shellscript::{
    line_clean, line_end, line_kind, next_line, sh_allowed, LineKind, SH_LINE_MAX,
    SH_MAX_DEPTH, SH_SCRIPT_MAX,
};

/// Replay `shell_sh_command`'s loop over `script`: every Command line
/// (within the line cap) is collected verbatim — the exact byte span
/// `execute_command` would be called with; Empty/Comment/over-long
/// lines land in `skipped` buckets by reason.
fn run(script: &str) -> (Vec<String>, Vec<(u64, &'static str)>) {
    let b = script.as_bytes();
    let mut lines = Vec::new();
    let mut skipped = Vec::new();
    let mut off = 0usize;
    let mut lineno = 0u64;
    unsafe {
        while let Some((start, llen, kind, resume)) = next_line(b.as_ptr(), b.len(), off) {
            lineno += 1;
            off = resume;
            match kind {
                LineKind::Command => {}
                LineKind::Empty => {
                    skipped.push((lineno, "empty"));
                    continue;
                }
                LineKind::Comment => {
                    skipped.push((lineno, "comment"));
                    continue;
                }
            }
            if llen > SH_LINE_MAX {
                skipped.push((lineno, "overlong"));
                continue;
            }
            let s = core::str::from_utf8(&b[start..start + llen]).unwrap();
            lines.push(s.to_string());
        }
    }
    (lines, skipped)
}

#[test]
fn depth_guard_admits_only_interactive() {
    assert!(sh_allowed(0), "interactive sh must run");
    assert!(!sh_allowed(1), "script-dispatched sh must refuse");
    assert!(!sh_allowed(2));
    assert!(!sh_allowed(u64::MAX));
    assert_eq!(SH_MAX_DEPTH, 1, "documented cap is 1");
}

#[test]
fn line_end_finds_lf_or_tail() {
    unsafe {
        assert_eq!(line_end(b"abc\ndef".as_ptr(), 7), 3);
        assert_eq!(line_end(b"abc".as_ptr(), 3), 3, "unterminated tail");
        assert_eq!(line_end(b"\n".as_ptr(), 1), 0, "empty first line");
        assert_eq!(line_end(b"".as_ptr(), 0), 0);
        // CR is not a terminator.
        assert_eq!(line_end(b"a\rb\n".as_ptr(), 4), 3);
    }
}

#[test]
fn line_clean_trims_like_the_prompt() {
    unsafe {
        // Leading ' '/'\t' go; trailing ' '/'\t'/'\r' go.
        assert_eq!(line_clean(b"  ls  ".as_ptr(), 6), (2, 2));
        assert_eq!(line_clean(b"\tls\t".as_ptr(), 4), (1, 2));
        assert_eq!(line_clean(b"ls\r".as_ptr(), 3), (0, 2), "CRLF tail");
        assert_eq!(line_clean(b"  \t \r".as_ptr(), 5), (4, 0));
        assert_eq!(line_clean(b"mem".as_ptr(), 3), (0, 3));
        // Interior whitespace survives — `echo a  b` keeps its spaces.
        assert_eq!(line_clean(b" echo a  b ".as_ptr(), 11), (1, 9));
    }
}

#[test]
fn line_kind_classifies_cleaned_spans() {
    unsafe {
        assert_eq!(line_kind(b"".as_ptr(), 0), LineKind::Empty);
        assert_eq!(line_kind(b"# hi".as_ptr(), 4), LineKind::Comment);
        assert_eq!(line_kind(b"ls".as_ptr(), 2), LineKind::Command);
        // '#' deeper in is not a comment — the FIRST byte decides.
        assert_eq!(line_kind(b"a # b".as_ptr(), 5), LineKind::Command);
    }
}

#[test]
fn next_line_walks_whole_script() {
    let script = "# header comment\n\necho A\n   \n\tls -x\t \r\nrun hello\nsh demo.sh";
    let (lines, skipped) = run(script);
    assert_eq!(
        lines,
        vec!["echo A", "ls -x", "run hello", "sh demo.sh"],
        "commands in order, whitespace/CR cleaned"
    );
    assert_eq!(
        skipped,
        vec![(1, "comment"), (2, "empty"), (4, "empty")],
        "physical line numbers for skips"
    );
}

#[test]
fn next_line_comment_needs_first_byte() {
    // `echo hi # tail` is a Command — the marker lands after an echo
    // that prints the '#' verbatim (no mid-line comment stripping).
    let (lines, skipped) = run("echo hi # tail\n# real comment");
    assert_eq!(lines, vec!["echo hi # tail"]);
    assert_eq!(skipped, vec![(2, "comment")]);
    // Leading whitespace before '#' still comments.
    let (lines2, skipped2) = run("   # indented comment\nls");
    assert_eq!(lines2, vec!["ls"]);
    assert_eq!(skipped2, vec![(1, "comment")]);
}

#[test]
fn next_line_unterminated_last_line() {
    let (lines, skipped) = run("ver\nmem");
    assert_eq!(lines, vec!["ver", "mem"]);
    assert!(skipped.is_empty());
    // A trailing '\n' produces no phantom empty line.
    let (lines2, skipped2) = run("ver\n");
    assert_eq!(lines2, vec!["ver"]);
    assert!(skipped2.is_empty());
    // A lone newline is one Empty line, not zero and not two.
    let (lines3, skipped3) = run("\n");
    assert!(lines3.is_empty());
    assert_eq!(skipped3, vec![(1, "empty")]);
    // Empty script: the loop never iterates.
    let (lines4, skipped4) = run("");
    assert!(lines4.is_empty() && skipped4.is_empty());
}

#[test]
fn next_line_crlf_script() {
    let (lines, skipped) = run("echo A\r\n# c\r\nls\r\n");
    assert_eq!(lines, vec!["echo A", "ls"]);
    assert_eq!(skipped, vec![(2, "comment")]);
}

#[test]
fn overlong_line_is_skipped_not_truncated() {
    let long = format!("rm {}", "x".repeat(200));
    let script = format!("ver\n{long}\nmem\n");
    let (lines, skipped) = run(&script);
    assert_eq!(lines, vec!["ver", "mem"], "neighbours run normally");
    assert_eq!(skipped, vec![(2, "overlong")]);
    // Exactly at the cap runs.
    let at_cap = format!("e{}", "x".repeat(SH_LINE_MAX - 1));
    let (lines2, _) = run(&at_cap);
    assert_eq!(lines2[0].len(), SH_LINE_MAX);
    // One past is skipped.
    let over = format!("e{}", "x".repeat(SH_LINE_MAX));
    let (lines3, skipped3) = run(&over);
    assert!(lines3.is_empty());
    assert_eq!(skipped3, vec![(1, "overlong")]);
}

#[test]
fn script_size_bound_matches_transport() {
    assert_eq!(SH_SCRIPT_MAX, 8192, "svc-span stage bound");
    assert_eq!(SH_LINE_MAX, 128, "interactive line-buffer bound");
}

#[test]
fn nested_sh_dispatch_round_trip() {
    // The depth contract end-to-end: the parser flags `sh x` as a
    // Command (it is not a comment — parse does not special-case it);
    // the depth guard is what refuses it at dispatch time.
    let (lines, _) = run("sh inner.sh");
    assert_eq!(lines, vec!["sh inner.sh"]);
    assert!(!sh_allowed(1), "and that command then refuses itself");
}
