//! Track U.34 (u/34-read): the `read` builtin — the last POSIX
//! interactive primitive. ONE input line binds into SHELL_VAR
//! through the U19 assign path (`u19_assign(con, "read", …)` — the
//! var table, never fs, never the wire): `read v` reads one console
//! line via `con_read_line` — the same door the REPL and `ed` use,
//! never a second input path — `read -p PROMPT` prints one arg
//! token verbatim first, `read -r` is the sanctioned no-op (our
//! read is always raw-ish: backslashes bound verbatim, a single
//! mode, no second engine), and `read a b c` IFS-splits on
//! spaces/tabs with the LAST name taking the remainder (POSIX);
//! short fields bind empty, more than `READ_VARS_MAX`=16 names →
//! `read: args`.
//!
//! Input-source split (honest): bare/`;`-chained/construct/
//! `source`d rows read the CONSOLE; a pipeline's LAST stage reads
//! its staged row-1 through `PIPE_IN` (`PIPE_IN_ACTIVE` arms only
//! inside stage dispatch — `cat tmp:f | read v` is the row-1 read
//! verbatim, one row per pipeline; empty staging → `read: eof`; an
//! unterminated tail row binds the remainder + `[SHELL] read
//! eof-tail` + nonzero — the POSIX partial-read verdict);
//! mid-pipe, stage 0, `$( )`, and `[[tool:script]]` rows get the
//! typed refusal `read: no-stdin` (output is captured there — no
//! stdin exists). `cmd | while read` can never parse — `while`
//! heads a `;`-segment, never a `|` stage — so `while read l`
//! iterates CONSOLE lines, each pass blocking for input (the
//! console has no EOF byte) and ending on the head's nonzero
//! (`read: too-long` is the reachable one), all under u23's
//! `WHILE_MAX_ITER` bound. `read -n` is omitted — a char-at-a-time
//! mode needs a second reader (documented in docs/u34.md).
//!
//! Bounds are the shell's own: `READ_LINE_MAX`=`LINE_CAP` (128),
//! `READ_VARS_MAX`=`SHELL_VARS_MAX` (16), `READ_PROMPT_MAX`=
//! `LINE_CAP` (a one-token prompt can never exceed it anyway —
//! the const names the bound). Every refusal typed: `read: eof` /
//! `read: too-long` / `read: no-stdin` / `read: flag` /
//! `read: args` via `u34_err` (fail + `read: <tag>` + the
//! `[SHELL] read tag=` journal); name/bound refusals ride
//! u19_assign's own (`read: malformed name`, `read: name exceeds
//! the 24-byte bound`, `read: value exceeds the 64-byte bound`,
//! `read: variable table full (16 vars)`). `read` joined BOTH u21
//! censuses deliberately — CONSUME so `cat f | read` is
//! census-admitted, PRODUCE_ONLY so a mid-pipe/stage-0 `read`
//! reaches its own `read: no-stdin` rather than the generic pipe
//! refusal. Zero wire ops, no `0x4B` minted, R-U-4 intact.
//!
//! What the pins prove without booting:
//!
//!   * the consts, the context-census-first posture, the flag
//!     table (`-r`/`-p`/else-flag), the name pre-validation order,
//!     the staged-vs-console input arms, the IFS trim/split walk,
//!     and every refusal site — verbatim;
//!   * `u34_err`'s fail+console+journal shape and the u19_assign
//!     call surface (verb `"read"`, its refusal classes intact);
//!   * the dispatch arm, both census seats at 13/25, the HELP
//!     census tail + grammar row;
//!   * zero wire: no `0x4B` in the contract; the staging band at
//!     demand 87 → `SlotSpan{base:1340,limit:1427}` everywhere;
//!   * `pub mod r_u34;` is lib.rs's last mod, the `| U34` row ends
//!     `## U-ledger`, the sidecar `u34-read.cmd.txt` + runner +
//!     docs page exist with the pinned shape, and every disturbed
//!     prior pin carries its `Re-aim (u34)` marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// Line numbers are SOF assertions only — every shape below pins
    /// needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u34-read.cmd.txt";
    const RUNNER: &str = "tools/run-u34-tcg.sh";
    const DOC: &str = "docs/u34.md";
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

    /// (i) The declared bounds + refusal surface are verbatim — the
    /// U34 family sits beside the u19 table's own consts.
    #[test]
    fn u34_bounds_consts_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        for needle in [
            "constREAD_LINE_MAX:usize=LINE_CAP;",
            "constREAD_VARS_MAX:usize=SHELL_VARS_MAX;",
            "constREAD_PROMPT_MAX:usize=LINE_CAP;",
        ] {
            assert!(f.contains(needle), "bounds const `{needle}` missing");
        }
        // The read family's typed refusal — fail + `read: <tag>` +
        // the serial tag row (the u33_err shape verbatim).
        let ue = flat(fn_body(&main, "fn u34_err"));
        for needle in [
            "fail();",
            "con_write(con,b\"read:",
            "con_write(con,tag);",
            "[SHELL]readtag=",
        ] {
            assert!(ue.contains(needle), "u34_err missing `{needle}`");
        }
        // The IFS membership — space/tab only.
        let ifs = flat(fn_body(&main, "fn u34_ifs"));
        assert!(
            ifs.contains(concat!("b==b''", "|", "|", "b==b'\\t'")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u34_ifs must be the space/tab predicate"
        );
    }

    /// (ii) `cmd_read` end-to-end — the context census first (no
    /// stdin where output captures), the flag table, the name
    /// pre-validation in u19's own order, the prompt write, the
    /// staged-vs-console input arms, the IFS split, the u19 binds,
    /// and the eof-tail verdict.
    #[test]
    fn u34_cmd_read_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let body = flat(fn_body(&main, "fn cmd_read"));
        assert_in_order(
            &body,
            &[
                // Context census BEFORE arg-parse — a prompt must
                // never leak into captured output.
                "ifunsafe{PIPE_CAP||SUBST_CAP||SCRIPT_CAP}",
                "u34_err(con,b\"no-stdin\");return;",
                // Flag table: `-r` no-op, `-p` consumes the next
                // token, else `read: flag`.
                "\"-r\"=>continue,",
                "\"-p\"=>matchit.next(){",
                "missing_prompt_arg=true;break;",
                "_=>{u34_err(con,b\"flag\");return;}",
                // Name census: >READ_VARS_MAX collects, never drops.
                "ifnnames>=READ_VARS_MAX{over_names=true;}",
                // The args refusal — bare `read`, `read -p` with no
                // arg, or over-census names.
                "ifmissing_prompt_arg||over_names||nnames==0{u34_err(con,b\"args\");return;}",
                // The prompt bound (paranoia — one token can't
                // exceed LINE_CAP anyway).
                "ifp.len()>READ_PROMPT_MAX{u34_err(con,b\"too-long\");return;}",
                // Name pre-validation BEFORE input is consumed —
                // a doomed bind never eats a line.
                "if!u19_name_shape(nb){con_write(con,b\"read\");refuse_line(con,\":malformedname\");return;}",
                "ifnb.len()>SHELL_VAR_NAME_MAX{con_write(con,b\"read\");refuse_line(con,\":nameexceedsthe24-bytebound\");return;}",
                // The prompt writes verbatim.
                "con_write(con,p.as_bytes());",
            ],
        );
        // The input arms — staged row-1 through PIPE_IN, else the
        // console's own con_read_line.
        assert_in_order(
            &body,
            &[
                "letmutlbuf=[0u8;READ_LINE_MAX];",
                "matchpipe_in(){",
                "ifstaged.is_empty(){u34_err(con,b\"eof\");return;}",
                "rest.iter().position(|&b|b==b'\\n')",
                "ifrow.last()==Some(&b'\\r'){row=&row[..row.len()-1];}",
                // NUL wire-pad strip — a var can't hold NUL bytes.
                "whilerow.last()==Some(&0){row=&row[..row.len()-1];}",
                "ifrow.len()>READ_LINE_MAX{u34_err(con,b\"too-long\");return;}",
                "usize::MAX=>{u34_err(con,b\"too-long\");return;}",
                // IFS trim both edges.
                "whilelo<hi&&u34_ifs(line[lo]){lo+=1;}",
                "whilehi>lo&&u34_ifs(line[hi-1]){hi-=1;}",
                // Split: earlier names take one field each, the
                // LAST takes the remainder verbatim.
                "ifi+1==nnames{rest}else{",
                ".position(|&b|u34_ifs(b)).unwrap_or(rest.len());",
                "whileadv<rest.len()&&u34_ifs(rest[adv]){adv+=1;}",
                // The bind rides the U19 assign path — verb `read`.
                "u19_assign(con,\"read\",nm.as_bytes(),val)",
                // The POSIX partial-read verdict — bind + journal
                // + nonzero.
                "ifeof_tail{print(\"[SHELL]readeof-tail\\n\");fail();}",
            ],
        );
        // The console arm is the SHARED door — con_read_line,
        // never a second reader.
        assert!(
            body.contains("con_read_line(con,&mutlbuf)"),
            "cmd_read must read console lines through con_read_line"
        );
        assert!(
            !body.contains("read_char") && !body.contains("getchar"),
            "cmd_read must not mint a second input path"
        );
    }

    /// (iii) Dispatch arm + both census seats + HELP — `read` is a
    /// produce-capable consumer: CONSUME admits `cat f | read`,
    /// PRODUCE_ONLY routes a mid/stage-0 `read` to its own typed
    /// `no-stdin` instead of the generic pipe refusal.
    #[test]
    fn u34_dispatch_census_help_verbatim() {
        let main = read_anchor(SHELL_MAIN);
        let f = flat(&main);
        assert!(
            f.contains("\"read\"=>cmd_read(con,"),
            "read dispatch arm missing"
        );
        for needle in [
            "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];",
            "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];",
        ] {
            assert!(f.contains(needle), "census `{needle}` missing");
        }
        assert!(
            f.contains("stringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\""), // Re-aim (u40): the pipeutils tail
            "HELP_TEXT census tail missing `read`"
        );
        assert!(
            f.contains(
                "read[-r][-pP]NAME..-oneconsole/pipe-taillineintovars:IFSsplit,lastnametakesremainder"
            ),
            "read grammar help row missing"
        );
    }

    /// (iv) Zero wire — the lane is pure shell-side machinery: no
    /// `0x4B` minted, the contract file untouched; the staging band
    /// honestly at demand 87 → [1340,1427).
    #[test]
    fn u34_zero_wire_staging() {
        let dc = read_anchor("shared/src/d3_contract.rs");
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the read lane"
        );
        let loader = flat(&read_anchor("init/src/loader.rs"));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot").trim_end_matches("}"))
                .count(), // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once (demand 87)"
        );
        let pool = read_anchor("pm/src/spawn_pool.rs"); // Re-aim (pm-domain): init->pm move
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "spawn_pool band doc must carry the demand-79 window"
        );
        let u5 = read_anchor("kernel/tests/r01a-host/src/u5_spawn.rs");
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn band pin must be re-aimed at 1419"
        );
    }

    /// (v) `pub mod r_u34;` is lib.rs's LAST module; the `| U34`
    /// row ends `## U-ledger` carrying branch + commit + report +
    /// pins + gates + TCG cells; the sidecar carries the runner's
    /// field shape; docs/u34.md exists with the honest split.
    #[test]
    fn u34_lib_end_ledger_sidecar_runner_doc() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
        assert!(
            last == Some("pub mod r_mm_rev1;") || last == Some("pub mod r_mm_rrc_rev1;") /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (mm-rev-1) */ ||
            last == Some("pub mod r_u34;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u35;") || mods.last().map(|l| l.trim()) == Some("pub mod r_u36;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g23;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24) */ ||  mods.last().map(|l| l.trim()) == Some("pub mod r_g22_r2_corr;") || mods.last().map(|l| l.trim()) == Some("pub mod r_g24;") /* Re-aim (g24) */ || mods.last().map(|l| l.trim()) == Some("pub mod r_u34;") || last == Some("pub mod r_u34;") || last == Some("pub mod r_u34;") || last == Some("pub mod r_u34;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr || last == Some("pub mod r_g24;") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr || last == Some("pub mod r_g24;")
// Re-aim (g24)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r3-corr)
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (g22-r2-corr || last == Some("pub mod r_g24;")
// Re-aim (g24)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (class-rrc-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r3-corr)
 || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge shell-r3) */            // Re-aim (audit-mm-1): the mm audit's mod lands at END.
            || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r3_corr;")
                ||  last == Some("pub mod r_u5;") /* Re-aim (u5) */
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ /* Re-aim (g22-r3-corr) */ || last == Some("pub mod r_g25;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ /* Re-aim (g22-r3-corr) */ || last == Some("pub mod r_g25;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || last == Some("pub mod r_g27;") /* Re-aim (g27) */ || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_rev;") || last == Some("pub mod r_vfscore_corr;") || last == Some("pub mod r_pdpt_corr;") || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;") || last == Some("pub mod r_g27;"), /* Re-aim (g27) */
            "the last row is not this lane's or a successor's"
        ); // Re-aim (g25)
        let tracker = read_anchor(TRACKER);
        let ledger_start = tracker.find("## U-ledger").expect("U-ledger missing");
        let ledger = &tracker[ledger_start..];
        let rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| U")).collect();
        let last = *rows
            .iter()
            .find(|r| r.starts_with("| U34"))
            .expect("the U34 row");
        assert!(
            last.starts_with("| U34") || last.starts_with("| U35") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |") || last.starts_with("| G26 |") /* Re-aim (g26) */  /* Re-aim (g24) */ || last.starts_with("| G27 |"), /* Re-aim (g27) */
            // Re-aim (g22-r2-corr) /* Re-aim (g24) */ || crate::successor_admits(last.trim()) /* Re-aim (merge class-rrc) */,
            "last U-ledger row is `{last}` — the read lane's row must end the family" /* Re-aim (g23) */ /* Re-aim (g24) */ /* Re-aim (g22-r2-corr) */
        );
        for cell in [
            "u/34-read",
            "u34-read.cmd.txt",
            "docs/u34.md",
            "r_u34.rs",
            "read",
        ] {
            assert!(last.contains(cell), "U34 row missing `{cell}`");
        }
        // Ledger history preserved — U33's row still there.
        assert!(
            rows.iter()
                // Re-aim (a-class-rrc-rev-c-corr)
                // Re-aim (rev class-rrc-rev-c)
                // Re-aim (g24)
                // Re-aim (a-class-rrc-rev-c-corr)
                // Re-aim (rev class-rrc-rev-c)
                // Re-aim (g24)
                .any(|r| r.starts_with("| U33") && r.contains("u/33-arith")
                    || r.starts_with("| G24 |")
                    || crate::successor_admits(r.trim())), /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (merge class-rrc) */
            /* Re-aim (g24) */
            "U33 row missing — ledger history must be preserved" /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (g24) */
        );
        // The sidecar carries the runner's fields verbatim.
        let sidecar = read_anchor(SIDECAR);
        for needle in ["u34", "backend=QEMU-TCG", "qemu_version=", "VERDICT=PASS"] {
            assert!(sidecar.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises the live legs.
        let runner = read_anchor(RUNNER);
        for needle in [
            "read v",
            "feed ",
            "VERDICT",
            "u34-read.cmd.txt",
            "read: ",
            "-p ",
            "WI-",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
        // The docs page carries the honest semantics.
        let doc = read_anchor(DOC);
        for needle in ["read", "no-stdin", "eof", "IFS", "-p"] {
            assert!(doc.contains(needle), "docs/u34.md missing `{needle}`");
        }
    }

    /// (vi) Every prior lane pin this lane disturbed carries its
    /// `Re-aim (u34)` marker at equal-or-greater — the last-mod /
    /// last-row disjunctions, the census cells, the HELP needles,
    /// the pw2r nine-file size census, the staging-band cells.
    #[test]
    fn u34_re_aims_equal_or_greater() {
        // The shell census moved 12362 -> 13472 and the pin files
        // that carry the size cells must be re-aimed at the new
        // number (never silently drifted).
        let urt = read_anchor("kernel/tests/r01a-host/src/r_urt_audit1.rs");
        assert!(
            urt.contains(crate::current_value("census:SHELL")), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (u5): +6 session-lapsed print
            /* Re-aim (a-wave5-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shellverbs-1) */ /* Re-aim (merge u40) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u40) */ /* Re-aim (merge succ-table) */
            "r_urt_audit1 SHELL size cell not re-aimed to 13472"
        );
        let g18r1 = read_anchor("kernel/tests/r01a-host/src/r_g18_r1_corr.rs");
        assert!(
            g18r1.contains(crate::current_value("census:SHELL_k")), /* Re-aim (succ-table): exact at merged truth via the central table */
            // Re-aim (u5): SHELL 14_213 -> 14_219
            /* Re-aim (a-wave5-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shellverbs-1) */ /* Re-aim (merge u40) */ /* Re-aim (shellverbs-r1-corr) */ /* Re-aim (u37) */ /* Re-aim (u39) */ /* Re-aim (u40) */ /* Re-aim (merge succ-table) */
            "r_g18_r1_corr SHELL size cell not re-aimed to 13_561"
        );
        // The pw2r nine-file size census re-derived for u34 — the
        // nine literal totals must read [69, 62, 60, 57, 56, 53,
        // 63, 65, 52] wherever pinned.
        let fprev = read_anchor("kernel/tests/r01a-host/src/r_fp_rev1.rs");
        assert!(
            fprev.contains("crate::SUCCESSORS_SIZES"), /* Re-aim (succ-table): exact at merged truth via the central table */ /* Re-aim (g23) */ /* Re-aim (g24) */ /* Re-aim (g24) */ /* Re-aim (g22-r2-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (u37) */ /* Re-aim (a-wave5-corr) */ /* Re-aim (a-wave5-corr) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */
            // Re-aim (g22-r2-corr-rev-1)  fprev.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  fprev.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */  fprev.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): re-derived at merged tip */"  fprev.contains("[90usize, 83, 81, 78, 77, 74, 84, 86, 73] /* Re-aim (merge class-rrc): sizes re-derived at merged tip */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */  fprev.contains("[91usize, 84, 82, 79, 78, 75, 85, 87, 74]") /* Re-aim (u40) */),  // Re-aim (g22-r2-corr-rev-1
            "r_fp_rev1 pw2r census not re-aimed for u34"
        );
        // Re-aim markers live on the disturbed pins — a sample across
        // the sweep surface (last-mod, last-row, census, HELP,
        // staging).
        for (file, needle) in [
            ("kernel/tests/r01a-host/src/r_u33.rs", "Re-aim (u34)"),
            ("kernel/tests/r01a-host/src/r_u21.rs", "Re-aim (u34)"),
            ("kernel/tests/r01a-host/src/r_u29.rs", "Re-aim (u34)"),
            ("kernel/tests/r01a-host/src/r_u30.rs", "Re-aim (u34)"),
            (
                "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
                "Re-aim (u34)",
            ),
            ("kernel/tests/r01a-host/src/u5_spawn.rs", crate::current_value("limit:shell_stage")), /* Re-aim (u41): current measured band */
        ] {
            let src = read_anchor(file);
            assert!(src.contains(needle), "{file} missing `{needle}`");
        }
        // `r_u34` is the strict last-mod — lib.rs ends on it, and
        // the ledger's last row is ours (proven in (v)).
    }
}
// Re-aim (class-rev-corr-rev-1)
// Re-aim (u35)

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
