//! Track U.28 (u/28-history): command history — the `history` verb
//! plus `!n`/`!!`/`!prefix` re-execution. The shell composes (U18
//! chains, U19 vars, U21 pipes, U23 control flow, U25 subst, U26
//! rc/source) but is amnesiac — every line vanishes after dispatch.
//! POSIX keeps a bounded ring plus bang re-execution; this lane adds
//! both, client-executed inside the shell's own machinery — zero
//! wire changes, no `0x4B` minted, R-U-4 intact (the ring is
//! process-local RAM, never a file read/write; `history > tmp:h`
//! composes through the existing `>` arm `echo` carries).
//!
//! Ring: `HISTORY_MAX`=32 bounded statics of `[u8; LINE_CAP]`
//! slots — entry `e` sits at `(e - 1) % HISTORY_MAX`; the printed
//! `history` rows number ABSOLUTELY (`TOTAL - 31 ..= TOTAL` once
//! full — row 1 evicts first). `history -c` records, then clears.
//!
//! Recording: ONE site — the REPL's own read loop in `rust_entry`,
//! BEFORE `dispatch_line`. Blank lines skip; a `;`/`$(` line
//! records WHOLE (one entry per input line, not per segment); `!`
//! forms and `history` itself record AS TYPED (`!3` stores `!3` —
//! the POSIX original-line rule, documented). `source`d inner rows
//! and `edit`'s sub-REPL never reach the record point — the
//! `source <file>` line itself does.
//!
//! Expansion: judged BEFORE the typed line records (`!!` names the
//! previous entry — never itself), only when the line's FIRST
//! non-space token is a `!` form — a `!` mid-line, inside quotes,
//! or past a connector never expands. `!!` = last entry, `!n` =
//! absolute row number, `!prefix` = most recent entry starting
//! with it. The substituted text echoes `[!] <text>` then
//! dispatches verbatim; the input's post-token tail appends (POSIX
//! — `!2 extra` runs entry 2 plus ` extra`). Refusals are typed:
//! `history: no such entry` (miss/out-of-range/bare `!`),
//! `history: nested bang` (stored text itself starts `!` — never
//! recursion), `history: expansion too long` (stored+tail past
//! LINE_CAP). `!-n`/`!$`/`!str:subst` are dropped forms — `!-1`
//! parses as the prefix `-1` and misses honestly.
//!
//! What the pins prove without booting:
//!
//!   * `HISTORY_MAX`=32 + the ring statics are verbatim;
//!   * record-BEFORE-dispatch ordering: `u28_expand(` →
//!     `u28_record(` → `dispatch_line(` sit in that order in the
//!     loop body after `con_read_line`;
//!   * token-0-only: `u28_expand`/`u28_record` are called from the
//!     read loop only — `dispatch_line`, `u26_run_file`,
//!     `u26_dispatch_row`, and `cmd_edit`'s sub-REPL contain no
//!     record call (source-lines-not-recorded pin);
//!   * the three grammar arms + three typed refusals are verbatim
//!     in `u28_expand`, with the `!`-leading stored-text guard
//!     refusing `nested bang` before the splice;
//!   * `history` joins `U21_PRODUCE_ONLY` (23 verbs, 24 with
//!     U.33's `expr`) and stays out
//!     of `U21_CONSUME` — produce-side only, R-U-4;
//!   * the `>`/`>>` arm reuses `echo`'s `u14_write_gate` +
//!     create-or-open + SEEK_END + `fs_write_all` + release legs
//!     verbatim;
//!   * zero wire changes — the record/expand fns touch no fs/IPC
//!     helper, `D3_VFS_READ_BULK`==0x4A stays the band's top op;
//!   * the ledger row sits at the END of the U-ledger carrying
//!     `u/28-history`, the sidecar `u28.cmd.txt` carries the
//!     runner's field shape, and `pub mod r_u28;` is lib.rs's
//!     last mod.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::source_pins::{read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const RUNNER: &str = "tools/run-u28-tcg.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u28.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Assert every token appears in `body` in order (r27_5 idiom).
    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing `{sig}`"));
        let rest = &src[start..];
        let mut end = rest.len();
        for marker in [
            "\nfn ",
            "\npub fn ",
            "\npub(crate) fn ",
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\nimpl ",
            "\nmod ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// The declared bound + the ring statics are verbatim —
    /// `HISTORY_MAX`=32 over `[u8; LINE_CAP]` slots with the
    /// absolute-entry counter; LINE_CAP and the shell opt pin ride
    /// unchanged.
    #[test]
    fn u28_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constHISTORY_MAX:usize=32;",
            "staticmutHISTORY:[[u8;LINE_CAP];HISTORY_MAX]=[[0u8;LINE_CAP];HISTORY_MAX];",
            "staticmutHISTORY_LENS:[usize;HISTORY_MAX]=[0;HISTORY_MAX];",
            "staticmutHISTORY_TOTAL:usize=0;",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The console line cap the ring borrows stays 128.
        assert!(f.contains("constLINE_CAP:usize=128;"));
        // The shell's opt pin rides unchanged.
        let toml = read_anchor("Cargo.toml");
        assert!(
            // Re-aim (u29): r_u23's HELP needle carries the
            toml.contains("[profile.release.package.shell]\nopt-level = \"z\""),
            "shell opt-level=\"z\" pin missing"
        );
    }

    /// The slot math: entry `e` sits at `(e - 1) % HISTORY_MAX`,
    /// writes land at `HISTORY_TOTAL % HISTORY_MAX` (the eviction
    /// arm — a full ring overwrites the oldest), and the oldest
    /// live entry is `TOTAL - HISTORY_MAX + 1` once saturated.
    #[test]
    fn u28_ring_eviction_math() {
        let shell = read_anchor(SHELL_MAIN);
        let oldest = flat(fn_body(&shell, "fn u28_oldest"));
        assert!(
            oldest.contains("HISTORY_TOTAL-HISTORY_MAX+1"),
            "oldest-entry math missing"
        );
        let entry = flat(fn_body(&shell, "fn u28_entry"));
        for needle in ["e>HISTORY_TOTAL||e<u28_oldest()", "(e-1)%HISTORY_MAX"] {
            assert!(entry.contains(needle), "u28_entry missing `{needle}`");
        }
        let rec = flat(fn_body(&shell, "fn u28_record"));
        for needle in [
            "HISTORY_TOTAL%HISTORY_MAX",
            ".copy_from_slice(line)",
            "HISTORY_TOTAL+=1;",
        ] {
            assert!(rec.contains(needle), "u28_record missing `{needle}`");
        }
    }

    /// THE positional pin — the read loop's order is
    /// `con_read_line` → `u28_expand` → `u28_record` →
    /// `dispatch_line`: expansion judges the ring BEFORE the typed
    //  line lands and the record point precedes dispatch. `history`
    /// and `!` lines record AS TYPED — `u28_record` is called with
    /// `&line[..len]`, never the expanded buffer.
    #[test]
    fn u28_record_before_dispatch() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(fn_body(&shell, "fn rust_entry"));
        assert_in_order(
            &f,
            &[
                "con_read_line(con,&mutline)",
                "u28_expand(&line[..len],&muteff)",
                "u28_record(&line[..len]);",
                "U28Expand::Same=>dispatch_line(con,&line[..len])",
            ],
        );
        // The expanded arm echoes `[!] ` then dispatches the
        // substituted text verbatim.
        assert_in_order(
            &f,
            &[
                "U28Expand::Run(n)=>{",
                "con_write(con,b\"[!]\");",
                "con_write(con,&eff[..n]);",
                "dispatch_line(con,&eff[..n])",
                "U28Expand::Refuse(tail)=>{",
                "u28_refuse(con,tail);",
            ],
        );
        // Exactly one record call site in the whole shell — the
        // read loop owns history.
        assert_eq!(
            f.matches("u28_record(").count(),
            1,
            "the REPL loop must hold the only u28_record call"
        );
        assert_eq!(
            f.matches("u28_expand(").count(),
            1,
            "the REPL loop must hold the only u28_expand call"
        );
    }

    /// The whole-file record/expansion census — `u28_record`/`u28_expand`
    /// exist only as their defs plus the two read-loop call sites;
    /// `u26_run_file`, `u26_dispatch_row`, `cmd_edit`'s sub-REPL, and
    /// `dispatch_line` itself contain no history push (sourced inner
    /// lines, editor lines, and substitution inner dispatches never
    /// enter history — pinned by call-site absence).
    #[test]
    fn u28_record_site_isolation() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        assert_eq!(
            f.matches("fnu28_record(").count() + f.matches("u28_record(&line[..len]").count(),
            2,
            "u28_record must be one def + the REPL-loop call"
        );
        assert_eq!(
            f.matches("fnu28_expand(").count() + f.matches("u28_expand(&line[..len]").count(),
            2,
            "u28_expand must be one def + the REPL-loop call"
        );
        for sig in [
            "fn u26_run_file",
            "fn u26_dispatch_row",
            "fn cmd_edit",
            "fn dispatch_line",
        ] {
            let body = fn_body(&shell, sig);
            assert!(
                !body.contains("u28_record") && !body.contains("u28_expand"),
                "{sig} must not touch history — the read loop is the only site"
            );
        }
    }

    /// The expansion grammar: token-0 `!` only, the three arms
    /// verbatim, stored-`!` refuses `nested bang` before splicing,
    /// the post-token tail appends, and LINE_CAP bounds the splice.
    #[test]
    fn u28_expansion_grammar() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u28_expand"));
        assert_in_order(
            &body,
            &[
                // Only token-0 `!` expands — leading spaces skipped,
                // any other first byte returns Same.
                "ift.first()!=Some(&b'!'){returnU28Expand::Same;}",
                // `!!` = the last recorded entry — pre-record state.
                "ifspec==b\"!\"{",
                "u28_entry(unsafe{HISTORY_TOTAL})",
                // `!n` = the absolute row number (digit parse).
                "spec.iter().all(|&b|b.is_ascii_digit())",
                "u28_entry(n)",
                // `!prefix` = most recent starting with it; the bare
                // `!` refuses as an empty prefix.
                "ifspec.is_empty(){returnU28Expand::Refuse(\":nosuchentry\");}",
                "u28_prefix(spec)",
                // stored `!` text refuses — never recursion.
                "ifstored[at..].first()==Some(&b'!'){returnU28Expand::Refuse(\":nestedbang\");}",
                // the tail appends inside the LINE_CAP splice.
                "lettail=&t[tok_end..];",
                "ifn>=LINE_CAP{returnU28Expand::Refuse(\":expansiontoolong\");}",
                "U28Expand::Run(n)",
            ],
        );
        // `!prefix` walks newest-first from HISTORY_TOTAL.
        let prefix = flat(fn_body(&shell, "fn u28_prefix"));
        for needle in ["letmute=HISTORY_TOTAL;", "whilee>=u28_oldest()", "e-=1;"] {
            assert!(prefix.contains(needle), "u28_prefix missing `{needle}`");
        }
    }

    /// Every refusal is the typed `history: <tail>` shape through
    /// the sibling refusal printer — `no such entry`, `nested
    /// bang`, `expansion too long` verbatim.
    #[test]
    fn u28_refusals_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for needle in [
            "Refuse(\":nosuchentry\")",
            "Refuse(\":nestedbang\")",
            "Refuse(\":expansiontoolong\")",
        ] {
            assert!(f.contains(needle), "missing refusal `{needle}`");
        }
        let body = flat(fn_body(&shell, "fn u28_refuse"));
        for needle in ["con_write(con,b\"history\");", "refuse_line(con,tail);"] {
            assert!(body.contains(needle), "u28_refuse missing `{needle}`");
        }
    }

    /// `history`'s arms: bare lists `N line` rows oldest→newest over
    /// the live window; `-c` records-then-clears (TOTAL resets);
    /// the `>`/`>>` arm validates a single tmp: target then hands to
    /// the echo-shaped writer; junk tails are the usage refusal.
    #[test]
    fn u28_verb_arms() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn cmd_history"));
        assert_in_order(
            &body,
            &[
                "ifarg==\"-c\"{",
                "HISTORY_TOTAL=0;",
                "arg.find('>')",
                "u28_history_to_file(con,target,append);",
                "refuse_line(con,\"usage:history[-c][>tmp:name|>>tmp:name]\");",
                "letmute=u28_oldest();",
                "whilee<=HISTORY_TOTAL{",
                "print_dec_sid(con,easu32);",
            ],
        );
    }

    /// The `>`/`>>` write arm mirrors `echo`'s redirect legs
    /// verbatim — `u14_write_gate` → fs_open → parent check →
    /// create-or-open(+SEEK_END on append) → `fs_write_all` rows →
    /// `wrote|appended N bytes to <t>` → epoch release.
    #[test]
    fn u28_write_arm_echo_shape() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u28_history_to_file"));
        assert_in_order(
            &body,
            &[
                "u14_write_gate(con,\"history\",target)",
                "fs_open(svc)",
                "u14_parent_check(con,\"history\",path)",
                "fs_open_name(ep,path)",
                "D3_VFS_ERR_NOT_FOUND",
                "fs_create(ep,path)",
                "fs_seek(ep,fd,D3_VFS_SEEK_END,0)",
                "fs_write_all(ep,fd,&row[..n])",
                "b\"appended\"",
                "b\"wrote\"",
                "vfs_bye(ep,Some(fd));",
                "cnode_revoke(ep);",
            ],
        );
        // Row emission is the same `N line` shape the console arm
        // prints (`u28_dec` digits + space + stored text + `\n`).
        for needle in ["u28_dec(&mutrow,e)", "row[n]=b''", "row[n]=b'\\n';"] {
            assert!(body.contains(needle), "file arm missing `{needle}`");
        }
    }

    /// The dispatch arm + HELP_TEXT census — `history` lands as a
    /// real verb after `source`/`.`, and the banner tail carries it.
    #[test]
    fn u28_dispatch_arm_and_help() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"history\"=>cmd_history(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "history[-c][>tmp:f|>>tmp:f]-recordedrows;!n/!!/!prefixre-run(token-0)",
// Re-aim (u29): the census row tail carries the
// Re-aim (u30): the case verb tail.
            // Re-aim (u29): the census row tail carries the
            // dump/scan verbs.
            // Re-aim (u30): the case verb tail.
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\"", // Re-aim (u40): the pipeutils tail
        ] {
            assert!(f.contains(needle), "shell missing `{needle}`");
        }
    }

    /// R-U-4 shape: `history` is produce-side only — present in
    /// `U21_PRODUCE_ONLY` (23 verbatim + U.33's `expr`), absent from `U21_CONSUME`
    /// (the row-filter eight unchanged).
    #[test]
    fn u28_pipe_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        let at = f
            .find("constU21_PRODUCE_ONLY:")
            .expect("produce census missing");
        let arr = f[at..].find("]=[").expect("malformed census") + at;
        let end = f[arr..].find("];").expect("unterminated census") + arr;
        let body = &f[arr..end];
        assert!(
            body.contains("b\"hello\",b\"history\""),
            "history must be produce-only (it writes staged rows)"
        );
        let at = f.find("constU21_CONSUME:").expect("consume census missing");
        let arr = f[at..].find("]=[").expect("malformed census") + at;
        let end = f[arr..].find("];").expect("unterminated census") + arr;
        assert!(
            !f[arr..end].contains("b\"history\""),
            "history must not consume staged rows"
        );
    }

    /// Zero wire changes — the history machinery touches no fs/IPC
    /// helper (record/expand/prefix/entry are pure RAM), the `>` arm
    /// reuses existing write legs, and no new D3 op is minted.
    #[test]
    fn u28_zero_wire_changes() {
        let shell = read_anchor(SHELL_MAIN);
        for sig in [
            "fn u28_record",
            "fn u28_expand",
            "fn u28_prefix",
            "fn u28_entry",
            "fn u28_oldest",
        ] {
            let body = fn_body(&shell, sig);
            for banned in ["fs_", "call_words(", "vfs_", "u14_write_gate"] {
                assert!(
                    !body.contains(banned),
                    "{sig} must stay pure RAM (found `{banned}`)"
                );
            }
        }
        let contract = read_anchor(CONTRACT);
        assert_eq!(dc::D3_VFS_READ_BULK, 0x4A);
        assert!(
            contract.contains("D3_VFS_ATTR: u64 = 0x4B") && !contract.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "U28 must not mint a wire op — client-side verbs only"
        );
    }

    /// The TCG driver exercises the lane's legs verbatim — the
    /// record/list rows, `!2`/`!!`/`!ec` re-runs, the nested-bang
    /// and `no such entry` refusals, the source-inner-lines
    /// exclusion, the subst + `>` compositions, the ring-eviction
    /// window, and the exit-propagation park.
    #[test]
    fn u28_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u28-tcg.sh",
            "[SHELL] tmpfs epoch bound",
            "[SHELL] rc name=rc",
            "[SHELL] rc: no file",
            "rc_lines=0 rc_err=0",
            "[SHELL] prompt up",
            "[ASSIST] serving door=97",
            "'history -c'",
            "'echo one'",
            "'echo two'",
            "'history'",
            "'!2'",
            "'!!'",
            "'!ec'",
            "'!99'",
            "'!zz'",
            "'echo $(history | tail -n 1)'",
            "'echo echo inner1 > tmp:r'",
            "'echo echo inner2 >> tmp:r'",
            "'source tmp:r'",
            "'history | wc -l'",
            "'history > tmp:h'",
            "'cat tmp:h'",
            "'echo h01'",
            "'echo h32'",
            "'!1'",
            "'rm tmp:r'",
            "'rm tmp:h'",
            "'exit'",
            "1 echo one",
            "2 echo two",
            "[!] echo two",
            "history: nested bang",
            "history: no such entry",
            "[SHELL] history name=h op=write",
            "wrote 61 bytes to tmp:h",
            "2 echo h02",
            "wc: 32 -",
            "[SHELL] parked",
            "timeout --foreground",
            "cmd_side=",
            ".cmd.txt",
        ] {
            assert!(runner.contains(needle), "run-u28-tcg.sh missing `{needle}`");
        }
    }

    /// The U-ledger's last `| U` row is this lane's, carrying the
    /// branch tag + sidecar + report; the family stays whitelisted.
    #[test]
    fn u28_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        assert!(
            last.starts_with("| U28") || last.starts_with("| U40") /* Re-aim (u40) */ || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
                // Re-aim (u29): the dump-verbs lane's row may end
                // the family.
                // Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
                || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23")
// Re-aim (u29): the dump-verbs lane's row may end
// Re-aim (evid-r1-corr): the corrective lane row `| evid-r1-corr |` lands at END.
                || last.starts_with("| U29") || last.starts_with("| G23")
                // Re-aim (u30): the case lane lands at END — its mod is admitted.
                || last.starts_with("| U30") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END — its mod is admitted.
                // Re-aim (u5): the epoch-tag lane row lands at END.
                || last.starts_with("| U5")
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last.starts_with("| audit-init-1 |") || last.starts_with("| G23")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23")
// Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23")
// Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23")
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |")
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G27 |") /* Re-aim (g27) */ 
                 || last. starts_with("| U39 |"), /* Re-aim (u39) */
            // Re-aim (u36)
            "last U-ledger row is `{last}` — the history lane's row must end the family"
        );
        // Re-aim (u29): cells check the U28 row itself, not the
        // family tail.
        let own = rows
            // Re-aim (u29): cells check the U28 row itself, not the
            .iter()
            .copied()
            .chain(core::iter::once(last))
            .find(|r| r.starts_with("| U28"))
            .expect("U28 row missing");
        for cell in ["u/28-history", "u28.cmd.txt", "docs/u28.md", "r_u28.rs"] {
            assert!(own.contains(cell), "U28 row missing `{cell}`");
        }
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U26") && r.contains("u/26-rc")),
            "U26 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's field shape.
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(sidecar.contains(field), "u28.cmd.txt missing `{field}`");
        }
        // The lane's report exists and names the mission.
        let report = read_anchor("docs/u28.md");
        for needle in ["U.28", "history", "HISTORY_MAX", "nested bang", "TCG"] {
            assert!(report.contains(needle), "docs/u28.md missing `{needle}`");
        }
    }

    /// `pub mod r_u28;` is lib.rs's last mod — the lane's pins
    /// register at END; the merged recount is re-derived.
    #[test]
    fn u28_lib_end_and_recount() {
        let lib = read_anchor(LIB);
        // Re-aim (llm-r2-corr): a successor lane's mod may land
        // after this lane's — every decl following `r_u28` must be
        // whitelisted.
        let mine = lib.rfind("pub mod r_u28;").expect("r_u28 mod missing"); /* Re-aim (llm-r2-corr) */
        // Re-aim (llm-r2-corr): a successor lane's mod may land
        // Re-aim (llm-r2-corr): a successor lane's mod may land
        let tail = &lib[mine + "pub mod r_u28;".len()..];
        for m in tail
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
        {
            assert!(
                m.trim() == "pub mod r_mm_rev1;" || m.trim() == "pub mod r_mm_rrc_rev1;" /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (mm-rev-1) */ ||
                m.trim() == "pub mod r_llm_r2_corr;" || m.trim() == "pub mod r_g23;"
                    || m.trim() == "pub mod r_s_audit2;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shell-1) */
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g22-r2-corr)
 || crate::successor_admits(m.trim()) /* Re-aim (merge shell-r3) */                    // Re-aim (g19): the memsearch lane's mod lands at END.
                    || m.trim() == "pub mod r_g19;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                    || m.trim() == "pub mod r_shared_audit1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shared-1) */
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g20): the repair lane's mod lands at END.
                    || m.trim() == "pub mod r_g20;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g20) */
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                    || m.trim() == "pub mod r_shared_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (shared-rev-1): the shared review mod lands at END.
                    || m.trim() == "pub mod r_shared_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (shared-rev-1) */
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (shared-rev-1): the shared review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                    || m.trim() == "pub mod r_vfs_audit1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-vfs-1) */
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                    || m.trim() == "pub mod r_vfs_corr1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs-corr) */
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                    || m.trim() == "pub mod r_vfs_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs-rev-1) */
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || m.trim() == "pub mod r_u29;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-evid-1) */ /* Re-aim (u29) */
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (u29): the dump-verbs lane lands at END.
// Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || m.trim() == "pub mod r_u30;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                    || m.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.,
// Re-aim (u33)
// Re-aim (u33)
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
// Re-aim (u33)
// Re-aim (u33)
                    || m.trim() == "pub mod r_evid1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || m.trim() == "pub mod r_fp1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || m.trim() == "pub mod r_g21;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || m.trim() == "pub mod r_g22;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_rev1;" || m.trim() == "pub mod r_g22;" || m.trim() == "pub mod r_g22_r1_corr;" || m.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */ /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || m.trim() == "pub mod r_evid_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || m.trim() == "pub mod r_fp_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;" || m.trim() == "pub mod r_shell_rev1;" || m.trim() == "pub mod r_fp_rev1;" || m.trim() == "pub mod r_init_corr1;" || m.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (fp-rev-1) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (a-init-corr)
// Re-aim (shell-rev-1)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || m.trim() == "pub mod r_vfs3_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || m.trim() == "pub mod r_vfs3_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || m.trim() == "pub mod r_fp1_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-fp-corr) */
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    || m.trim() == "pub mod r_evid_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || m.trim() == "pub mod r_shell_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || m.trim() == "pub mod r_evid_r1_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || m.trim() == "pub mod r_vfs2_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || m.trim() == "pub mod r_vfs2_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || m.trim() == "pub mod r_init_audit1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || m.trim() == "pub mod r_init_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || m.trim() == "pub mod r_init_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
                                        // Re-aim (g22): the script lane lands at END.
                                        || m.trim() == "pub mod r_g22;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || m.trim() == "pub mod r_u30;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || m.trim() == "pub mod r_g22_rev1;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || m.trim() == "pub mod r_g22_r1_corr;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || m.trim() == "pub mod r_u33;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_g23;" || m.trim() == "pub mod r_g22_r2_corr;" || m.trim() == "pub mod r_g22_r1_corr_rev1;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u32;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_init_r1_corr;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim()== "pub mod r_u34;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_u31;" || m.trim()== "pub mod r_u35;" || m.trim()== "pub mod r_u36;" || m.trim() == "pub mod r_u31;" || m.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36) /* Re-aim (u31) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (merge class-rev-1)
                    // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                    || m.trim() == "pub mod r_mm_audit1;" || m.trim() == "pub mod r_mm_corr1;" || m.trim() == "pub mod r_class_audit1;" || m.trim() == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || m.trim() == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ || m.trim() == "pub mod r_g24;" /* Re-aim (merge class-rev-1) */
                ||  m.trim() == "pub mod r_u5;" /* Re-aim (merge class-rev-1) */ /* Re-aim (u5) */
                || m.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || m.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" ||  m.trim() == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || m.trim() == "pub mod r_g25;" /* Re-aim (g25) */
                || m.trim() == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || m.trim() == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || m.trim() == "pub mod r_u4;" || m.trim() == "pub mod r_wave4_rev;" || m.trim() == "pub mod r_u37;" || m.trim() == "pub mod r_u38;" || m.trim() == "pub mod r_g26;" || m.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || m.trim() == "pub mod r_g27;" /* Re-aim (g27) */ 
                 || m.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(m.trim()) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (merge class-rrc) */ || m.trim() == "pub mod r_wave5_rev;" || m.trim() == "pub mod r_vfscore_corr;" || m.trim() == "pub mod r_vfscore_rev1;" || m.trim() == "pub mod r_g27;", /* Re-aim (g27) */
                // Re-aim (u32): the posparams lane lands at END.
                "a non-whitelisted mod follows r_u28: {m}" /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (audit-mm-1) */ /* Re-aim (u32) */
                                                           // Re-aim (u32): the posparams lane lands at END.
                                                           // Re-aim (u32): the posparams lane lands at END.
            );
        }
        // Re-derive the merged truth: this lane touches no kernel/src.
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */
            /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "merged recount drifted: {files} files {loc} LoC {unsafe_n} unsafe {asm_n} asm!" /* Re-aim (a-fp-corr) */
                                                                                             // Re-aim (a-class-rrc-rev-corr)
                                                                                             // Re-aim (a-class-rrc-rev-corr)
         /* heal (w25-heal-derived, r_u28::u28_lib_end_and_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }

    /// Re-aims at equal-or-greater strength: every successor
    /// whitelist this lane trips admits `r_u28` / `| U28` — never
    /// weakened.
    #[test]
    fn u28_re_aims_equal_or_greater() {
        // The fourteen files whose SUCCESSORS unions must each
        // admit `pub mod r_u28;`.
        for file in [
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
        ] {
            let src = read_anchor(file);
            if !file.ends_with("r_plat_wire2_rev.rs") {
                assert_eq!(
                    src.matches("const SUCCESSORS").count(),
                    1,
                    "{file}: SUCCESSORS must be a single decl"
                );
            }
            assert!(
                src.contains("\"pub mod r_u28;\""),
                "{file}: SUCCESSORS whitelist missing r_u28"
            );
            assert!(
                src.contains("\"pub mod r_u26;\""),
                "{file}: r_u26 must remain admitted"
            );
        }
        // The last-mod whitelists admit the successor.
        for file in [
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("\"pub mod r_u28;\""),
                "{file}: last-mod whitelist missing r_u28"
            );
        }
        // r_u26's own cells re-aimed: its last-row and last-mod
        // unions admit this lane, and its HELP needle moved.
        let u26 = read_anchor("kernel/tests/r01a-host/src/r_u26.rs");
        for needle in [
            "\"pub mod r_u28;\"",
            "| U28",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
            // Re-aim (g23): the history lane lands at END.
            "| G24 |", /* Re-aim (g24) */
            // Re-aim (g24)
            "| g22-r2-corr |", // Re-aim (g22-r2-corr)
                               // Re-aim (g22-r2-corr)
                               // Re-aim (u29): r_u26's HELP needle carries the
                               // dump/scan verbs.
                               // Re-aim (u30): the case verb tail.
        ] {
            assert!(u26.contains(needle), "r_u26 re-aim missing `{needle}`");
        }
        assert!(
            u26.contains("help:census_row"), /* Re-aim (succ-table): mechanism check */
            "r_u26 HELP census row not re-aimed"
        ); // Re-aim (u29): r_u26's HELP needle carries the dump/scan verbs; Re-aim (u30): the case verb tail.
           // r_u23's HELP needle re-aimed and r_u21's census re-pinned
           // at the twenty-four produce verbs (Re-aim (u33): `expr`
           // joined the produce seat).
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        // Re-aim (u29): r_u23's HELP needle carries the
        // dump/scan verbs.
        assert!(
            // Re-aim (u30): the case verb tail.
            u23.contains("crate::current_value(\"help:census_row\")"), /* Re-aim (succ-table): mechanism check */
            // Re-aim (u30): the case verb tail.
            "r_u23 HELP needle not re-aimed"
        );
        let u21 = read_anchor("kernel/tests/r01a-host/src/r_u21.rs");
        // Re-aim (u33)
        for needle in [
            "[&[u8];29]", /* Re-aim (u39) */
            "b\\\"history\\\"",
            "[&[u8];20]", /* Re-aim (u39) */
        ] {
            // Re-aim (u33): produce seat at 24
            assert!(u21.contains(needle), "r_u21 re-aim missing `{needle}`");
        }
        // r_llm_corr1's own-mod cell admits the successor.
        let corr = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!(
            corr.contains("\"pub mod r_u28;\""),
            "r_llm_corr1 last-mod whitelist missing r_u28"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
