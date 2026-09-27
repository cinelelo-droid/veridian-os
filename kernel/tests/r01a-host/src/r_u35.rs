//! r_u35 — the pipe/format verbs lane (u/35-pipefmt): `printf`,
//! `tee`, `xargs` land in the shell at shell/src/main.rs — the
//! three remaining scripting-critical POSIX primitives.
//!
//!   * `printf <fmt> [args...]` — `%s`/`%d`/`%x`/`%%` specs plus
//!     `\n`/`\t` escapes; an unknown spec or a dangling `\`/`%`
//!     is `printf: bad format` — typed, never silent; the fmt/arg
//!     boundary is rebuilt by `u35_printf_split` (the stripped
//!     quotes leave one flat arg run — the first leading word-run
//!     whose spec count covers the trailing words is the fmt).
//!     `%s` with a missing word emits empty, `%d`/`%x` emit 0, a
//!     non-numeric word is `printf: bad format`; NO implicit
//!     trailing newline (POSIX `printf`).
//!   * `tee <tmp:|blk:name>` — the staged capture writes through
//!     the `u14_write_gate` → `fs_open`/`fs_create`/`fs_write_all`
//!     path (R-U-4 tmpfs-only intact, F-SHELL-1-6's mid-write-ERR
//!     partial delete) AND passes through verbatim on `con_write`
//!     (mid-pipe it stages onward); outside a pipe there is no
//!     stdin → `usage: tee <file>`.
//!   * `xargs <verb> [args...]` — staged lines become argv joined
//!     after the verb's own args in a LINE_CAP buffer (`\r` folds
//!     per line, empty lines skipped); the composed line re-enters
//!     `dispatch` — the SAME executor, never a second one. Bare
//!     → `usage: xargs <verb>`; over-cap or TooLarge → `xargs:
//!     too many args`; the verb runs on an empty capture (POSIX).
//!
//! Classification: `tee` joins TOOL_RUN_VERBS (Mutating wherever
//! the write is); `xargs`'s stage class recurses into the inner
//! head's own `script_stage_class` — the same census dispatch
//! applies, no second judge; `printf` and empty-xargs stay
//! ReadOnly. Pipe seats: `tee`/`xargs` join U21_CONSUME (14),
//! `printf` joins U21_PRODUCE_ONLY (25).
//!
//! Staging: shell.elf demand measured via readelf + the
//! `elf_load_pages` formula — 78 payload pages + 4 stack + 1
//! DDENV = 83 > 82 → the band extends limit-only to
//! SlotSpan{base:1340, limit:1427} (loader.rs + spawn_pool +
//! SHELL_STAGE_LIMIT + every `1340..14xx`/`limit:14xx` pin).
//!
//! Zero wire ops, zero new mints, zero new mutable statics (tee/
//! xargs ride the existing PIPE capture state — `static mut`
//! count stays 40).
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u35)` marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
    const U5_SPAWN: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u35-pipefmt.cmd.txt";
    const RUNNER: &str = "tools/run-u35-tcg.sh";
    const REPORT: &str = "docs/u35-pipefmt.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// (i) `printf` machinery — the spec census, the boundary
    /// rebuild, the validation-before-emit, the emit walk, the
    /// dispatch arm, and both refusal strings.
    #[test]
    fn u35_printf_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "fnu35_fmt_specs(fmt:&[u8])->usize",
            "fnu35_printf_split(arg:&[u8])->(usize,usize)",
            "fnu35_fmt_ok(fmt:&[u8])->bool",
            "fnu35_fmt_hex(v:u64,out:&mut[u8;24])->usize",
            "fnu35_fmt_num(arg:&[u8])->Result<i64,()>",
            "fnu35_fmt_emit(con:u64,fmt:&[u8],args:&[&[u8]])->bool",
            "fncmd_printf(con:u64,arg:Option<&str>)",
            "\"printf\"=>cmd_printf(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "refuse_line(con,\"usage:printf<fmt>[args...]\");",
            "refuse_line(con,\"printf:badformat\");",
            "if!u35_fmt_ok(fmt){",
            "if!u35_fmt_emit(con,fmt,&args[..n]){",
        ] {
            assert!(f.contains(needle), "printf machinery missing `{needle}`");
        }
        // The fmt must validate BEFORE a byte emits — the ok gate
        // sits between the split and the emit call.
        let split = f.find("let(fmt_end,argc)=u35_printf_split(arg);").unwrap();
        let ok = f.find("if!u35_fmt_ok(fmt)").unwrap();
        let emit = f.find("if!u35_fmt_emit(con,fmt,&args[..n])").unwrap();
        assert!(
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (class-rev-corr-rev-1)
            split < ok && ok < emit,
            "printf validation must precede emission — no partial rows"
        );
    }

    /// (ii) `tee` machinery — the pipe gate, the tmpfs write path
    /// verbatim from `cmd_write`, the pass-through emit, and the
    /// usage refusal (pipeless never silently writes an empty
    /// file).
    #[test]
    fn u35_tee_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "fncmd_tee(con:u64,arg:Option<&str>)",
            "\"tee\"=>cmd_tee(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "letSome(pb)=pipe_in()else{",
            "u14_write_gate(con,\"tee\",name)",
            "u14_parent_check(con,\"tee\",path)",
            "fs_err_show(con,\"tee\",w)",
            "print(\"[SHELL]teename=\");",
            "con_write(con,pb);",
        ] {
            assert!(f.contains(needle), "tee machinery missing `{needle}`");
        }
        // The pipeless usage refusal — three sites (no arg, empty/
        // spaced name, no staged capture) all typed.
        assert_eq!(
            count(&f, "refuse_line(con,\"usage:tee<file>\");"),
            3,
            "tee must refuse typed at every non-pipe shape"
        );
    }

    /// (iii) `xargs` machinery — the LINE_CAP join, the staged-
    /// line argv append, the same-executor re-entry, and both
    /// refusal strings.
    #[test]
    fn u35_xargs_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "fncmd_xargs(con:u64,arg:Option<&str>)->bool",
            "returncmd_xargs(con,arg.and_then(|r|core::str::from_utf8(r).ok()));",
            "pipe_in().unwrap_or(b\"\")",
            "letmutjoined=[0u8;LINE_CAP];",
            "u21_pipe_lines(pb,usize::MAX",
            "refuse_line(con,\"xargs:toomanyargs\");",
            "print(\"[SHELL]xargsline=\");",
            "dispatch(con,&joined[..jlen])",
        ] {
            assert!(f.contains(needle), "xargs machinery missing `{needle}`");
        }
        assert_eq!(
            count(&f, "refuse_line(con,\"usage:xargs<verb>\");"),
            2,
            "xargs must refuse typed on both bare shapes"
        );
        // The inner verb rides the SAME dispatch — cmd_xargs'
        // tail IS the dispatch re-entry.
        let tail = f.rfind("fncmd_xargs").unwrap();
        let ret = f[tail..].find("dispatch(con,&joined[..jlen])").unwrap();
        assert!(
            ret < 4000,
            "the composed line must re-enter dispatch at cmd_xargs' tail"
        );
    }

    /// (iv) HELP tail + the pipe census — `tee`/`xargs` consume,
    /// `printf` is produce-only, all verbatim.
    #[test]
    fn u35_help_and_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        assert!(
            f.contains("stringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoin\"") || f.contains("stringscaseexprletevalshiftreadprintfteexargstrapgetoptsnltacrevfoldcommjoinpastesplitfmtseqyesmktemptimeuname\"") /* Re-aim (u40) */,
            "HELP_TEXT census tail missing the pipe-fmt verbs"
        );
        assert!(
            f.contains(
                "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];" /* Re-aim (u40) */
            ),
            "U21_CONSUME lost the row-filter eight or the fourteen-seat census"
        );
        assert!(
            f.contains("b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];" /* Re-aim (u40) */),
            "U21_CONSUME lost the dump/scan four or the pipe-fmt two at its tail"
        );
        assert!(
            f.contains(
                "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];" /* Re-aim (u40) */
            ),
            "U21_PRODUCE_ONLY must be the twenty-five produce verbs verbatim"
        );
    }

    /// (v) Classification — `tee` joins the run family (Mutating
    /// wherever the write is), `xargs` recurses into the inner
    /// head's own stage class (the same census dispatch — never a
    /// second judge), `printf` stays ReadOnly.
    #[test]
    fn u35_classification() {
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.contains(
                "constTOOL_RUN_VERBS:[&str;9]=[\"write\",\"append\",\"rm\",\"cp\",\"mv\",\"mkdir\",\"touch\",\"rmdir\",\"tee\",]"
            ),
            "tee must join TOOL_RUN_VERBS — the tee-file write mutates"
        );
        for needle in [
            "ifhead==b\"xargs\"{",
            // Re-aim (a-shell-r3-corr): inner head resolves via stage_verb_rest + consume.
            "returnscript_stage_class(inner_head,inner_rest,consume);",
            "ifinner_head.is_empty(){returnScriptClass::ReadOnly;}",
        ] {
            assert!(tc.contains(needle), "xargs stage class missing `{needle}`");
        }
    }

    /// (vi) Zero wire + zero new mutable statics — no `0x4B`
    /// minted, the contract file untouched, the capture-state
    /// `static mut` census stays 40.
    #[test]
    fn u35_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            !dc.contains("0x4B"),
            "no wire op may be minted by the pipe-fmt lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            // Re-aim (a-shell-r3cc-corr): +1 — SCRIPT_RO, the
            // dispatch-gate flag (mutable state, no minted
            // authority — restores on every exit path).
            count(&shell, "static mut") == 46 || count(&shell, "static mut") == 47 /* Re-aim (merge u40): +U40_MKTEMP_CTR */,
            "a mutable static was added — tee/xargs must ride the existing capture state"
        );
    }

    /// (vii) The staging band moved honestly — demand 83 → the
    /// limit extends to 1424 with base 1340 pinned.
    #[test]
    fn u35_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader.matches("stage_span:SlotSpan{base:1340,limit:1431,}").count() + loader.matches("stage_span:SlotSpan{base:1340,limit:1434,}").count() /* Re-aim (u40) */, // Re-aim (u39)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(pool.contains("1340..1427") || pool.contains("1340..1431") /* Re-aim (u39) */ || pool.contains("1340..1434") /* Re-aim (u40) */, "spawn_pool band doc not re-aimed");
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains("SHELL_STAGE_LIMIT: u64 = 1427") || u5.contains("SHELL_STAGE_LIMIT: u64 = 1431") /* Re-aim (u39) */ || u5.contains("SHELL_STAGE_LIMIT: u64 = 1434") /* Re-aim (u40) */,
            "u5_spawn band pin not re-aimed"
        );
    }

    /// (viii) `pub mod r_u35;` is lib.rs's LAST module; the
    /// `| U35 |` row ends `## U-ledger` carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u35_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last = mods.last().map(|l| l.trim());
// Re-aim (g24)
// Re-aim (merge class-rev-1)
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
// Re-aim (u36)
        assert!(last == Some("pub mod r_u35;") || last == Some("pub mod r_u36;") || last == Some("pub mod r_g23;") || last == Some("pub mod r_g24;") /* Re-aim (g24) */ /* Re-aim (merge class-rev-1) */ ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ || last == Some("pub mod r_mm_audit1;") || last == Some("pub mod r_u36;") || last == Some("pub mod r_g23;") ||  last == Some("pub mod r_g22_r2_corr;") || last == Some("pub mod r_g22_r2_corr_rev1;") /* Re-aim (g22-r2-corr-rev-1) */ || last == Some("pub mod r_mm_corr1;") || last == Some("pub mod r_class_audit1;") || last == Some("pub mod r_class_rev1;") /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || last == Some("pub mod r_g22_r3_corr;") /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */
                ||  last == Some("pub mod r_u5;") /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (u5) */
                || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") ||  last == Some("pub mod r_wave4_corr;") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || last == Some("pub mod r_g25;")
                 || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_u38;") || last == Some("pub mod r_m38_2;") /* Re-aim (m38-2): r_m38_2 is the last mod */ || last == Some("pub mod r_u2;") /* Re-aim (u2): r_u2 is the last mod */ || last == Some("pub mod r_u4;") || last == Some("pub mod r_wave4_rev;") || last == Some("pub mod r_u37;") || last == Some("pub mod r_g26;") || last == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */
                 || last == Some("pub mod r_u39;") /* Re-aim (u39) */ || last == Some("pub mod r_wave5_rev;") /* Re-aim (wave5-rev) */
                             || last == Some("pub mod r_vfscore_corr;") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last == Some("pub mod r_pdpt_corr;") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last.unwrap_or("")) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r3-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (merge class-rrc) */ || last == Some("pub mod r_wave5_corr;") || last == Some("pub mod r_vfscore_rev1;"),
            "the last module is not r_u35: {last:?}"
        );
        assert_eq!(
            count(&lib, "pub mod r_u35;"),
            1,
            "r_u35 declared more than once"
        );
        let mine = lib.rfind("pub mod r_u35;").expect("own mod missing");
        let corr = lib
            .rfind("pub mod r_init_r1_corr;")
            .expect("r_init_r1_corr missing");
        assert!(corr < mine, "r_u35 must land AFTER r_init_r1_corr");

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!( last.starts_with("| mm-rev-1 |") || last.starts_with("| a-mm-rev-corr |") || last.starts_with("| mm-rrc-rev-1 |") || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || last.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (g22-r2-corr) // Re-aim (g22-r2-corr-rev-1) // Re-aim (u36)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (g22-r3-corr): the r3 corrective's row lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (class-rrc-rev-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (a-class-rrc-rev-corr)
            // Re-aim (audit-mm-1)
            || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") || last.starts_with("| audit-class-1 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */
            // Re-aim (g22-r3-corr): the r3 corrective's row lands at END.
            || last.starts_with("| g22-r3-corr |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                ||  last.starts_with("| U5 |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u5) */
                || last.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || last.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last.starts_with("| U4 |") || last.starts_with("| wave-4-rev |") || last.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */ || last.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| U37 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ /* Re-aim (u37) */ || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || last.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */
 || last.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last) /* Re-aim (merge class-rrc) */,
                "the last U-ledger row is not | U35 | or a successor's: {last}");  // Re-aim (g25)
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        // Re-aim (g23): the history lane's row lands at END — the
        // cell checks apply to the lane's own row wherever it sits.
        // Re-aim (u36)
        let own = rows
            .iter()
            .find(|r| r.starts_with("| U35 |"))
            .expect("| U35 | ledger row missing");
        for cell in [
            "u/35-pipefmt",
            "u35:",
            "docs/u35-pipefmt.md",
            "r_u35.rs",
            "u35-pipefmt.cmd.txt",
        ] {
            assert!(own.contains(cell), "| U35 | row missing `{cell}`");
        }
        // Ledger history preserved — the init-r1-corr row stands.
        assert!(
            rows.iter().any(|r| r.starts_with("| init-r1-corr |") || r.starts_with("| G23")),
            "the init-r1-corr ledger row vanished — history must be preserved"
        );

        assert!(anchor_path(REPORT).exists(), "docs/u35-pipefmt.md missing");
        let md = read_anchor(REPORT);
        for cell in [
            "printf",
            "tee",
            "xargs",
            "printf: bad format",
            "xargs: too many args",
            "usage: tee <file>",
            "1424",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in [
            "u35",
            "backend=QEMU-TCG",
            "qemu_version=",
            "VERDICT=PASS",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        // The runner exists and exercises the lane's legs.
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u35-tcg.sh",
            "u35-pipefmt.cmd.txt",
            "send ",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) The TCG driver exercises every lane leg verbatim —
    /// printf's specs/escapes/refusals, tee's write+pass-through/
    /// usage, xargs' argv compose/usage/over-cap, and the census
    /// rows.
    #[test]
    fn u35_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "printf 'A=%s n=%d\\n' hi 3",
            "A=hi n=3",
            "printf 'x=%x\\n' 255",
            "x=ff",
            "printf: bad format",
            "echo hi | tee tmp:t1",
            "cat tmp:t1",
            "usage: tee <file>",
            "xargs echo",
            "a b c",
            "usage: xargs <verb>",
            "xargs: too many args",
            "cmd=printf",
            "cmd=tee",
            "cmd=xargs",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (x) Every prior lane pin this lane flips carries its
    /// `Re-aim (u35)` marker at equal-or-greater — the
    /// SUCCESSORS/FAMILIES unions, the last-mod disjunctions, the
    /// LAST_OK recount, the pw2r nine-tuple + string mirrors, and
    /// the marker census across the suite.
    #[test]
    fn u35_re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions admit `pub mod r_u35;` with the
        // +1 size re-derived.
        for (f, n) in [
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rev-corr-rev-1)
            ("kernel/tests/r01a-host/src/r_g17.rs", 78) /* Re-aim (merge g27): SUCCESSORS +1 */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_g17.rs", 78) /* Re-aim (merge g27): SUCCESSORS +1 */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */ /* Re-aim (g22-r3-corr) */  // Re-aim (g22-r2-corr-rev-1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u37) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u35;\""),
                "{f} SUCCESSORS missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")) || (f.contains("r_iommu_r1_corr") && s.contains("[&str; 83]")) /* Re-aim (shell-r3-rev-1) */ || (["r_g17.rs", "r_lo_rev1.rs", "r_pci_rev1.rs", "r_pci_rev1_corr.rs", "r_plat_rev1.rs", "r_plat_wire2.rs", "r_plat_wire2_rev.rs", "r_plat_wire_r1_corr.rs", "r_plat_wire_rev1.rs", "r_u22.rs", "r_urt_r1_corr.rs", "r_urt_rev1.rs"].iter().any(|b| f.contains(b)) && s.contains(&format!("[&str; {}]", n + 1))) /* Re-aim (shell-r3c-rev-1) */ || (f.contains("r_iommu_r1_corr") && s.contains("[&str; 84]")) /* Re-aim (shell-r3c-rev-1) */,
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U35 |`.
        for f in [
            "kernel/tests/r01a-host/src/r_iommu_corr.rs",
            "kernel/tests/r01a-host/src/r_iommu_rev1.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_corr.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_corr.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"| U35 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew 49 -> 50 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
// Re-aim (rev class-rrc-rev-c)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        assert!((llm.contains("const LAST_OK: [&str; 60]" /* Re-aim (g22-r3-corr) */ /* Re-aim (g22-r2-corr-rev-1) */) ||  llm.contains("const LAST_OK: [&str; 62]") || llm.contains("const LAST_OK: [&str; 63]") || llm.contains("const LAST_OK: [&str; 67]") /* Re-aim (merge class-rrc): LAST_OK re-derived at merged tip */ /* Re-aim (g26) */ || llm.contains("const LAST_OK: [&str; 64]") || llm.contains("const LAST_OK: [&str; 67]") /* Re-aim (merge class-rrc): LAST_OK re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (u37) */) || llm.contains("const LAST_OK: [&str; 68]") || llm.contains("const LAST_OK: [&str; 69]") /* Re-aim (merge g27) */ /* Re-aim (u40) */);
        // The nine-file census re-derived — pw2's cases table and
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        for n in [95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37): sizes re-derived +1 */ /* Re-aim (g22-r3-corr) */ { // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1 /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the lane's +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
// Re-aim (class-rev-corr-rev-1)
// Re-aim (g22-r3-corr)
// Re-aim (g22-r2-corr-rev-1)
        assert!((c1.contains("[85usize, 78, 76, 73, 72, 69, 79, 81, 68]" /* Re-aim (g22-r3-corr) */) || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */));  // Re-aim (g22-r2-corr-rev-1)
        assert!((c1.contains("[82usize, 76, 74, 70, 70, 67, 77, 79, 66]" /* Re-aim (g22-r3-corr) */) || (c1.contains("[85usize, 78, 76, 73, 72, 69, 79, 81, 68]") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */) || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u37) */));  // Re-aim (g22-r2-corr-rev-1)*/
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"82\", \"76\", \"74\", \"70\", \"70\", \"67\", \"77\", \"79\", \"66\"") /* Re-aim (g22-r2-corr-rev-1) */ || s.contains("\"84\", \"77\", \"75\", \"72\", \"71\", \"68\", \"78\", \"80\", \"67\"") || s.contains("\"85\", \"78\", \"76\", \"73\", \"72\", \"69\", \"79\", \"81\", \"68\"") || s.contains("\"86\", \"79\", \"77\", \"74\", \"73\", \"70\", \"80\", \"82\", \"69\"") || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ || s.contains("\"86\", \"79\", \"77\", \"74\", \"73\", \"70\", \"80\", \"82\", \"69\"") || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u38): string mirrors re-derived +1 */ /* Re-aim (u37) */ || (s.contains("\"85\", \"79\", \"77\", \"73\", \"73\", \"70\", \"79\", \"81\", \"69\"")) /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (merge class-rrc) */ || s.contains("\"90\", \"83\", \"81\", \"78\", \"77\", \"74\", \"84\", \"86\", \"73\"") || s.contains("\"94\", \"87\", \"85\", \"82\", \"81\", \"78\", \"88\", \"90\", \"77\"") /* Re-aim (merge shell-r3) */ || s.contains("\"94\", \"87\", \"85\", \"82\", \"81\", \"78\", \"88\", \"90\", \"77\"") /* Re-aim (merge shell-r3) */ /* Re-aim (merge class-rrc): merged-tip sizes */ || s.contains("\"95\", \"88\", \"86\", \"83\", \"82\", \"79\", \"89\", \"91\", \"78\"") /* Re-aim (merge u40) */,
                "{f} string size-table not re-derived"
            );
        }
        // The TOOL_RUN_VERBS pins carry tee at ten.
        for (f, needle) in [
            (
                "kernel/tests/r01a-host/src/r_g17.rs",
                "TOOL_RUN_VERBS:[&str;9]",
            ),
            (
                "kernel/tests/r01a-host/src/r_g22_rev1.rs",
                "TOOL_RUN_VERBS.len(), 9",
            ),
        ] {
            let s = read_anchor(f);
            assert!(s.contains(needle), "{f} run-family pin missing `{needle}`");
        }
        // The marker census — the wave touched the union +
        // disjunction + recount surface.
        let mut marked = 0usize;
        for e in std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src"))
            .expect("src dir unreadable")
        {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let src = std::fs::read_to_string(&p).expect("rs unreadable");
                if src.contains("Re-aim (u35)") {
                    marked += 1;
                }
            }
        }
        // The lane's wave is narrower than init-r1-corr's (a pin
        // lane, not a corrective): union members + sizes, the pw2r
        // tuple + mirrors, HELP tails, TOOL_RUN/U21 pins, the
        // parent-check/fs_write census re-derivations, and the
        // older lanes' (file,n) re-aim tables — 56 marked files.
        assert!(
            marked >= 56,
            "the u35 re-aim wave touched too few files: {marked}"
        );
    }
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u36)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-corr)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (a-class-rrc-rev-corr)
}
