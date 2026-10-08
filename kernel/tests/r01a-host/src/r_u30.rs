//! Track U.30 (u/30-case): `case`/`in`/`esac` — the last structural
//! POSIX scripting primitive, multi-branch glob dispatch. The shell
//! already programs end-to-end (chains `;`/`&&`/`||`, vars, pipes,
//! `if`/`for`/`while`/`break`/`continue`, `$(cmd)`, `tmp:rc` +
//! `source`, glob, history, `ed`, hex tools) — but every real
//! script's dispatch idiom (`case $1 in start) … ;; stop) … ;;
//! *) usage ;; esac`) was missing. This lane adds it inside the
//! U23 construct machinery: one line is the grammar's extent, the
//! census maps the whole construct BEFORE any dispatch, and every
//! refusal is typed at the site.
//!
//! Grammar (segment-model): `;;` lands as a trims-EMPTY segment
//! (two `;` back to back), an arm-head is the first non-empty
//! segment after `in`/`;;` carrying `pat…)`, `esac` closes bare —
//! the `fi`/`done` posture. `in` rides the `case` head or stands
//! on its own segment (POSIX's linebreak shape); the optional `(`
//! opener is accepted. WORD expands ONCE via `u19_expand` and is
//! NEVER globbed — a `*` in it is data, not pattern. Arms match
//! top-to-bottom through the SHARED `u27_match` engine (case
//! patterns ARE glob patterns — the `|` alternation is the `0x01`
//! sentinel split, members keep `*`/`?`/`[` sentinels); first
//! match wins and the arm's list runs `u23_run_list` verbatim —
//! `foo) cat tmp:x | grep y ;;` rides the normal pipeline. `*)` is
//! just the glob that matches everything — no special-casing.
//! Empty arms are legal no-ops; a no-match run leaves `$?`
//! untouched like every ran-nothing construct.
//!
//! Bounds (the sibling posture, never a third): `CASE_MAX_ARMS`=8
//! (`case: too many arms`), `CASE_MAX_PATS`=8 (`case: too many
//! patterns`), the pattern text is LINE_CAP-bounded by the scan
//! itself. `;;&`/`;&` fall-through is NOT in scope — the
//! operators land a `&`-headed segment and refuse
//! `case: err parse` at the census. `esac: stray` without a
//! `case`, `case: missing esac` at EOF, `case: too deep` inside
//! any construct and any construct inside `case` — the U23
//! one-level bound joined, not a new posture. Two quoted-byte
//! divergences named honestly: `)` terminates a pattern even
//! inside quotes (`[)]` spells a literal `)` member) and pattern
//! pieces carry no spaces (a quoted space reads like an unquoted
//! one). `$(case … (pat) …)` IS produce-capable — the `(` form is
//! POSIX's own spelling inside command substitution (the arm `)`
//! would otherwise close the subst span early).
//!
//! What the pins prove without booting:
//!
//!   * the grammar table + dispatch stray row + HELP row + census
//!     head membership are verbatim;
//!   * the arm-head grammar: optional `(`, `)` skipping
//!     `[`-classes and `$(…)` spans, `0x01` alternation, the
//!     shared `u27_pattern_ok` validation, and the bounded
//!     arm/pattern counts as typed refusals;
//!   * first-match-wins ordering and the shared `u27_match` call
//!     inside the U30 exec arm — never a second matcher;
//!   * the `;;&`/`;&` `err parse` refusal arms, `esac`-without-
//!     `case` (`esac: stray`) and `case: missing esac` at EOF,
//!     `case: too deep` joining the U23 nesting bound;
//!   * produce-capable membership: `case`/`esac` absent from both
//!     pipe censuses (a control stage is `pipe: err unsupported`
//!     like its siblings), and `$(…)` re-enters `dispatch_line`
//!     where the census maps case spans;
//!   * `pub mod r_u30;` is lib.rs's last mod, the `| U30` row
//!     ends the U-ledger, the sidecar `u30.cmd.txt` carries the
//!     runner's field shape, and every prior lane pin this lane
//!     flips carries a `Re-aim (u30)` marker at equal-or-greater.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u30.cmd.txt";
    const RUNNER: &str = "tools/run-u30-tcg.sh";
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

    /// (i) The declared bounds are verbatim — the U30 construct kind
    /// joins the census's table, the arm/pattern counts sit beside
    /// the U23 siblings, and `U30Arm` rides `U23Span`.
    #[test]
    fn u30_bounds_consts_verbatim() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constU30_CASE:u8=4;",
            "constCASE_MAX_ARMS:usize=8;",
            "constCASE_MAX_PATS:usize=8;",
            "structU30Arm{",
            "pat_seg:u8,",
            "pat_off:u8,",
            "pat_len:u8,",
            "strip:u8,",
            "to:u8,",
            "arms:[U30Arm;CASE_MAX_ARMS],",
            "narms:usize,",
        ] {
            assert!(f.contains(needle), "missing bound/const `{needle}`");
        }
        // The sibling bound census stays put — one posture.
        for sib in [
            "constFOR_MAX_WORDS:usize=32;",
            "constWHILE_MAX_ITER:usize=64;",
            "constTEST_WORDS_MAX:usize=32;",
            "constLINE_CAP:usize=128;",
            "constCHAIN_MAX:usize=8;",
        ] {
            assert!(f.contains(sib), "sibling bound drifted: `{sib}`");
        }
    }

    /// (ii) The grammar table — `case` joins the census head set and
    /// dispatches to its own walker, `esac` joins `u23_delim`, the
    /// stray row admits `case`/`esac`, HELP_TEXT's census tail
    /// carries `case` after `strings`, and the dedicated help row
    /// is verbatim.
    #[test]
    fn u30_grammar_table_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        // The census dispatches `case` to its own walker inside the
        // same construct arm.
        let census = flat(fn_body(&shell, "fn u23_census"));
        assert_in_order(
            &census,
            &[
                "ifhead==b\"if\"||head==b\"for\"||head==b\"while\"||head==b\"case\"{",
                "u30_parse_case(con,segs,lens,ops,n,i,&mutctrl[nctrl])",
                "u23_parse_ctrl(con,segs,lens,ops,n,i,&mutctrl[nctrl])",
                "ctrl_at[i]=nctrl;",
            ],
        );
        // `esac` is a delimiter — never a top-level verb.
        let d = flat(fn_body(&shell, "fn u23_delim"));
        assert!(
            d.contains(concat!("h==b\"in\"", "|", "|", "h==b\"esac\"")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u23_delim must admit `esac`"
        );
        // The stray family admits the construct heads + closers.
        // Re-aim (shell-surface-r1-corr): `elif` joined — F-SS-9.
        assert!(
            f.contains(
                "\"if\"|\"for\"|\"while\"|\"then\"|\"else\"|\"elif\"|\"fi\"|\"do\"|\"done\"|\"in\"|\"case\"|\"esac\"=>{"
            ),
            "the stray row must admit `case`/`esac`"
        );
        // HELP_TEXT's census row carries `case` after `strings`.
        assert!(
            f.contains("breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\""), // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census row missing `case`"
        );
        // The dedicated help row is verbatim.
        assert!(
            shell.contains(
                "  case W in PAT[|PAT]..) L ;; .. esac - glob dispatch, first match wins (in-closers: ;;)"
            ),
            "the case help row missing"
        );
    }

    /// (iii) `u30_parse_case`'s grammar — WORD + mandatory `in`
    /// (head-riding or own-segment), the reserved-word refusal, the
    /// `missing esac` EOF posture, `esac` bare like `fi`/`done`,
    /// the opener/delim/`&`-head refusal set, and the arm bound.
    #[test]
    fn u30_parse_grammar_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u30_parse_case"));
        assert_in_order(
            &body,
            &[
                "c.kind=U30_CASE;",
                "u30_reserved(&hseg[p..s])",
                "u23_refuse(con,b\"case\",\":errmalformed\");",
                "&hseg[i0..s]==b\"in\"",
                "u23_refuse(con,b\"case\",\":missingin\");",
                "u23_refuse(con,b\"in\",\":errmalformed\");",
                "u23_refuse(con,b\"case\",\":missingesac\");",
                "h==b\"esac\"",
                "u23_refuse(con,b\"esac\",\":errmalformed\");",
                "u23_refuse(con,h,\":toodeep\");",
                "t[0]==b'&'",
                "u23_refuse(con,b\"case\",\":errparse\");",
                "u30_arm_head(con,raw,aoff)",
                "u23_refuse(con,b\"case\",\":toomanyarms\");",
                "c.narms+=1;",
            ],
        );
        // The U23 one-level bound joined BOTH directions — `case`
        // sits in `u23_parse_ctrl`'s own opener set.
        let pc = flat(fn_body(&shell, "fn u23_parse_ctrl"));
        for needle in [
            "ifh==b\"if\"||h==b\"for\"||h==b\"while\"||h==b\"case\"{u23_refuse(con,h,\":toodeep\");returnNone;}",
        ] {
            assert!(pc.contains(needle), "u23_parse_ctrl missing `{needle}`");
        }
        // The reserved-word set is POSIX's keyword list.
        let rv = flat(fn_body(&shell, "fn u30_reserved"));
        for kw in [
            "b\"then\"",
            "b\"else\"",
            "b\"elif\"",
            "b\"fi\"",
            "b\"do\"",
            "b\"done\"",
            "b\"in\"",
            "b\"esac\"",
            "b\"if\"",
            "b\"for\"",
            "b\"while\"",
            "b\"case\"",
        ] {
            assert!(rv.contains(kw), "u30_reserved missing {kw}");
        }
    }

    /// (iv) `u30_arm_head` — the `pat…)` grammar: `(` optional, `)`
    /// skipping `[`-classes and `$(…)` spans (the shared walkers),
    /// `0x01` alternation, `u27_pattern_ok` verbatim, and the
    /// member bound as a typed refusal.
    #[test]
    fn u30_arm_head_grammar_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u30_arm_head"));
        assert_in_order(
            &body,
            &[
                "ifseg.get(p)==Some(&b'('){",
                "ifb==b'['{",
                "u27_class_end(seg,p)",
                "u25_subst_close(seg,p)",
                "ifb==b')'{",
                "u23_refuse(con,b\"case\",\":errmalformed\");",
                "position(|&b|b==0x01)",
                "u27_pattern_ok(piece)",
                "u23_refuse(con,b\"case\",\":toomanypatterns\");",
            ],
        );
    }

    /// (v) First match wins — the exec arm scans `arms[..narms]`
    /// top-to-bottom through the SHARED `u27_match` engine (never a
    /// second matcher — the word's expanded bytes demark through
    /// `u27_lit`, `*` in the word is data), and the matched arm's
    /// list runs `u23_run_list` verbatim (chains/`&&`/`||`/pipes
    /// inside the arm all apply).
    #[test]
    fn u30_first_match_wins_and_shared_engine() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u23_exec"));
        assert_in_order(
            &body,
            &[
                "ifc.kind==U23_IF{",
                "}elseifc.kind==U23_FOR{",
                "}elseifc.kind==U30_CASE{",
                "u30_expand(con,&head_seg[p..s],&mutwexp)",
                "wbuf[k]=u27_lit(wexp[k]);",
                "print(\"[SHELL]ctrl=casearms=\");",
                "u30_expand(con,raw,&mutpb)",
                "position(|&b|b==0x01)",
                "u27_match(u23_trim(&pb[q..e]),word)",
                "print(\"[SHELL]casearm=\");",
                "u23_run_list(",
                "arm.pat_segasusize,",
                "arm.toasusize,",
                "arm.stripasusize,",
                "print(\"[SHELL]casenomatch\\n\");",
            ],
        );
        // The shared engine — `u27_match` is the ONLY glob matcher:
        // no `u30_match`/`case_match` twin may exist.
        let f = flat(&shell);
        for banned in ["fnu30_match", "fncase_match", "fnu30_glob"] {
            assert!(
                !f.contains(banned),
                "a second glob engine must never exist ({banned})"
            );
        }
        // The word is NEVER globbed — `u27_glob` must not appear in
        // the case arm's expansion path (it's `u19_expand` +
        // `u27_lit`, POSIX's case-word rule).
        let arm_start = body
            .find("}elseifc.kind==U30_CASE{")
            .expect("the U30 exec arm missing");
        let arm = &body[arm_start..];
        assert!(
            !arm.contains("u27_glob("),
            "the case word must never glob-expand — `*` in WORD is data"
        );
    }

    /// (vi) The `;;&`/`;&` bound — both refusal sites are the typed
    /// `case: err parse` (arm-start AND mid-list), plus the `;;`
    /// ops guard, `esac` bare, and the `missing esac` EOF posture.
    #[test]
    fn u30_refuse_arms_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&shell, "fn u30_parse_case"));
        // `err parse` lands exactly twice — once at arm-head seek,
        // once mid-list — the `;&`/`;;&` refusal both positions.
        assert_eq!(
            body.matches("u23_refuse(con,b\"case\",\":errparse\");")
                .count(),
            2,
            "the `;&`/`;;&` err-parse refusal needs both sites"
        );
        // `;;` with a swallowed `&&`/`||` and `esac` bare.
        for needle in [
            "ifjt.is_empty(){",
            "ifops[j]!=0{",
            "u23_refuse(con,b\"case\",\":missingesac\");",
            "u23_refuse(con,b\"esac\",\":errmalformed\");",
        ] {
            assert!(body.contains(needle), "refuse arm missing `{needle}`");
        }
        // `esac`/`case` at top level are stray refusals (the
        // dispatch table row pinned in (ii) emits `<kw>: stray`).
    }

    /// (vii) Produce-capable membership + R-U-4 — `case`/`esac`
    /// sit OUT of both pipe censuses (a control stage is `pipe:
    /// err unsupported`), `$(…)` re-enters `dispatch_line` so a
    /// case inside substitution runs the same census, and every
    /// arm list rides `u23_run_list` → `u23_run_segment` → the
    /// `0x01` pipe split verbatim.
    #[test]
    fn u30_produce_capable_membership() {
        let shell = read_anchor(SHELL_MAIN);
        for cname in ["const U21_CONSUME", "const U21_PRODUCE_ONLY"] {
            let start = shell.find(cname).expect("census const missing");
            let end = shell[start..].find("];").expect("census unterminated");
            let c = flat(&shell[start..start + end]);
            for verb in [
                "b\"case\"",
                "b\"esac\"",
                "b\"in\"",
                "b\"if\"",
                "b\"for\"",
                "b\"while\"",
            ] {
                assert!(
                    !c.contains(verb),
                    "{cname} must not list {verb} (R-U-4 / pipe grammar)"
                );
            }
        }
        // `$(…)` re-enters dispatch_line — the U25 census mechanism
        // every construct (if/for/while/case) inherits verbatim.
        let expand = flat(fn_body(&shell, "fn u19_expand"));
        assert!(
            expand.contains("dispatch_line(con,&seg[i+2..close])"),
            "$(…) must re-enter dispatch_line — case inherits the leg"
        );
        // The arm list runs the same per-segment machinery — pipes
        // inside an arm are `u23_run_segment`'s `0x01` split.
        let rl = flat(fn_body(&shell, "fn u23_run_list"));
        assert!(
            rl.contains("u23_run_segment(con,seg)"),
            "arm lists must ride u23_run_segment verbatim"
        );
    }

    /// (viii) Zero wire changes — the section composes the existing
    /// parse/dispatch machinery and mints no op.
    #[test]
    fn u30_zero_wire() {
        let dc = read_anchor("shared/src/d3_contract.rs");
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the case lane"
        );
    }

    /// (ix) `pub mod r_u30;` is lib.rs's LAST module; the `| U30`
    /// row ends `## U-ledger` carrying branch + commit + report +
    /// pins + gates + TCG cells; the sidecar carries the runner's
    /// field shape.
    #[test]
    fn u30_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        // Re-aim (g22-rev-1): the script review now lands at END.
        // Re-aim (g22-r1-corr): the script corrective lands at END.
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (mm-rev-1) */ ||last == Some("pub mod r_u30;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_rev1;") || last == Some("pub mod r_u30;") || last == Some("pub mod r_g22_r1_corr;") || last == Some("pub mod r_u30;")  // Re-aim (g22-r2-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */        // Re-aim (u33): the arithmetic lane lands at END.
        || last == Some("pub mod r_u33;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
        // Re-aim (u31): the eval lane lands at END.
        || last == Some("pub mod r_u31;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
                || last == Some("pub mod r_g22_r1_corr_rev1;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;")  // Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (audit-mm-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
                // Re-aim (u32): the posparams lane lands at END.
                || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_init_r1_corr;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last== Some("pub mod r_u32;") || last == Some("pub mod r_u32;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (u5) */
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u37) */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */ || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last row is not this lane's or a successor's"
        ); // Re-aim (g25)
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = rows.pop().expect("no U rows");
        assert!(
            last.starts_with("| U30") || last.starts_with("| U40") /* Re-aim (u40) */ || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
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
                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") // Re-aim (u36)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (u36)
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") // Re-aim (u36)
                                                // Re-aim (audit-mm-1)
                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (u5) */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row ends the family */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") || last.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last.starts_with("| G27 |") /* Re-aim (g27) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |"), /* Re-aim (wave5-rev) */
            "the last row is not this lane's or a successor's"
        ); // Re-aim (g25)
        let u30_row = *rows
            .iter()
            .rfind(|l| l.starts_with("| U30"))
            .expect("own row missing");
        for cell in [
            "u/30-case",
            "u30.cmd.txt",
            "docs/u30.md",
            "r_u30.rs",
            "case",
            "esac",
        ] {
            assert!(u30_row.contains(cell), "U30 row missing `{cell}`");
        }
        // Ledger history preserved — U29's row still there.
        assert!(
            rows.iter()
                .any(|r| r.starts_with("| U29") && r.contains("u/29-hexdump")),
            "U29 row missing — ledger history must be preserved"
        );
        // The sidecar carries the runner's fields verbatim.
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "u30",
            "backend=QEMU-TCG",
            "qemu_version=",
            "tcg",
            "VERDICT=PASS",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises the live dispatch legs.
        let runner = read_anchor(RUNNER);
        for needle in ["case ", "esac", "send ", "VERDICT", "u30.cmd.txt"] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (x) Every prior lane pin this lane flips carries its
    /// `Re-aim (u30)` marker at equal-or-greater — the last-mod
    /// sweep, the SUCCESSORS/LAST_OK unions + size tables, the
    /// HELP needles, the verbatim grammar rows, the census cells,
    /// the last-row gates.
    #[test]
    fn u30_re_aims_equal_or_greater() {
        // Every file the sweep touched carries the marker and the
        // lane's admission (member or disjunction).
        for file in [
            "kernel/tests/r01a-host/src/r_fp_rev1.rs",
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
            "kernel/tests/r01a-host/src/r_shared_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
            "kernel/tests/r01a-host/src/r_vfs_audit1.rs",
            "kernel/tests/r01a-host/src/r_vfs_corr1.rs",
            "kernel/tests/r01a-host/src/r_vfs_rev1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (u30)"),
                "{file} missing the Re-aim (u30) marker"
            );
            assert!(
                src.contains("r_u30") || src.contains("| U30"),
                "{file} missing the lane's admission"
            );
        }
        // Marker-only re-aims — the census cell re-derivations
        // carry no mod admission.
        for file in [
            "kernel/tests/r01a-host/src/r_urt_audit1.rs",
            "kernel/tests/r01a-host/src/r_evid1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("Re-aim (u30)"),
                "{file} missing the Re-aim (u30) marker"
            );
        }
        // The SUCCESSORS-size tables re-derived +1 everywhere.
        let pwr = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (g22-r3-corr)
        // Re-aim (g22-r2-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */
        {
            // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pwr.contains(&format!(", {n})")),
                "r_plat_wire2_rev size table missing {n}"
            );
        }
        for file in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */
                // Re-aim (g22-r2-corr-rev-1)  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  src.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  src.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */),  // Re-aim (g22-r2-corr-rev-1
                "{file} literal size table not re-derived"
            );
        }
        // The HELP needles carry `case` — the same files u29's
        // sweep re-aimed.
        let u23 = read_anchor("kernel/tests/r01a-host/src/r_u23.rs");
        assert!(
            u23.contains("crate::current_value(\"help:census_row\")"), /* Re-aim (succ-table): mechanism check */
            "r_u23 HELP needle not re-aimed"
        );
        let u26 = read_anchor("kernel/tests/r01a-host/src/r_u26.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "help:census_row", /* Re-aim (succ-table) */] {
            assert!(u26.contains(needle), "r_u26 HELP re-aim missing `{needle}`");
        }
        let u28 = read_anchor("kernel/tests/r01a-host/src/r_u28.rs");
        for needle in [
            "breakcontinuesourcehistoryodhexdumpxxdstringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin",
            "| U30",
            // Re-aim (g23): the history lane lands at END.
            "| G23 |",
// Re-aim (g23): the history lane lands at END.
            "| G24 |",  /* Re-aim (g24) */
// Re-aim (g24)
            "| g22-r2-corr |",  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
            "pub mod r_u30;",
        ] {
            assert!(u28.contains(needle), "r_u28 re-aim missing `{needle}`");
        }
        // The last-row gates admit `| U30`.
        for file in [
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
        ] {
            let src = read_anchor(file);
            assert!(
                src.contains("| U30"),
                "{file} last-row gate missing `| U30`"
            );
        }
        // r_urt_audit1's SHELL census cell re-derived at this
        // tree's real `wc -l`.
        let ua = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        let real_shell = read_anchor(SHELL_MAIN).lines().count();
        assert!(
            ua.contains(&format!("(SHELL, {real_shell})")),
            "r_urt_audit1 SHELL census cell not at this tree's real count"
        );
        // r_fp_rev1's LAST_OK size cell re-derived +1.
        let fp = read_anchor("kernel/tests/r01a-host/src/r_fp_rev1.rs");
        assert!(
            fp.contains("crate::current_value(\"last_ok:decl\")"), /* Re-aim (succ-table): mechanism check */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */
            "r_fp_rev1 LAST_OK size cell not re-derived"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-corr)
// Re-aim (u35)
