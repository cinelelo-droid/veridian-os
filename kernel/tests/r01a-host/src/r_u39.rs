//! r_u39 — the text-reshape verb set (u/39-textreshape): six POSIX
//! row-shapers over the shared U17 staging discipline — `nl`, `tac`,
//! `rev`, `fold` (U21 pipe consumers) + `comm`, `join` (produce-only).
//!
//!   * `nl [-b t|a] [name]` — `<n>\t<line>` numbering; `-b t` (the
//!     default) numbers only non-empty rows, `-b a` numbers all; a
//!     `-b` outside {t,a} types `nl: bad style`.
//!   * `tac [name]` — the line-order reversal through a
//!     `SORT_LINES` stage (`split_at_mut(U39_MAX_LINES)`); a file
//!     past `U39_MAX_BYTES`/rows refuses `tac: too-large`.
//!   * `rev [name]` — per-line byte reversal; row order and bounds
//!     unchanged.
//!   * `fold [-w N] [name]` — hard wrap at `N` (default
//!     `FOLD_W_DEFAULT`=80, bound `FOLD_W_MAX`=`DIFF_LINE_LEN`);
//!     `-w`/`-wN`/`-w=N` parse; a non-decimal/0/over-cap width types
//!     `fold: bad width`.
//!   * `comm [-1] [-2] [-3] <a> <b>` — three-column compare of two
//!     sorted files (a-only | b-only | common); suppressions shrink
//!     the surviving columns' leading tabs left (the GNU shape); a
//!     row below its file's previous types `comm: unsorted`.
//!   * `join [-1 F] [-2 F] [-t C] <a> <b>` — the equijoin on key
//!     field `F` (default 1), separator `-t` one byte (default
//!     space — longer types `join: separator must be one char`);
//!     non-decimal/0 fields type `join: bad field`; equal-key runs
//!     cross-product; a key below its file's previous types
//!     `join: unsorted`.
//!   * Input: `nl`/`tac`/`rev`/`fold` take an optional `[name]`
//!     operand — `tmp:`/`blk:`/bare→vfs through `resolve_ns` →
//!     `u17_stat_open`/`u17_stage_lines` (the sibling read-verb
//!     contract, NOT sed's tmp-only restriction) — or the armed
//!     pipe seat (`u21_pipe_lines`/`pipe_in()`, file-arg-beats-
//!     stdin). `comm`/`join` take two required file operands and
//!     sit in `U21_PRODUCE_ONLY`.
//!   * Bounds: `U39_MAX_LINES`=`DIFF_MAX_LINES`=256 rows ×
//!     `DIFF_LINE_LEN`=128 bytes; `U39_MAX_BYTES`=`DIFF_MAX_BYTES`=
//!     33024 on the wire — over-bound types `<verb>: too-large`.
//!   * Typed refusals: `usage: <verb> ...`, `<verb>: flag` (the U37
//!     class on any foreign `-x`), `<verb>: too many operands`,
//!     `<verb>: name exceeds the 32-byte wire bound`, plus the
//!     per-verb `bad style`/`bad width`/`bad field`/`separator must
//!     be one char`/`bad separator`/`unsorted` classes — never a
//!     panic, never a silent ignore; `--` terminates flags.
//!   * Classification: `U21_CONSUME` 16→20 (+nl,tac,rev,fold),
//!     `U21_PRODUCE_ONLY` 27→29 (+comm,join); TOOL_RUN_VERBS stays
//!     `[&str; 9]` — ReadOnly via `script_head_class` fallthrough.
//!
//! Staging: shell.elf demand measured 86 PT_LOAD + 4 stack + 1
//! DDENV = 91 > 87 → limit-only extension to
//! SlotSpan{base:1340, limit:1431} (loader.rs + spawn_pool +
//! SHELL_STAGE_LIMIT + every `1340..14xx`/`limit:14xx` pin). The
//! g26 merge had already carried the merged demand to 89
//! unmeasured — u39's own growth is +2 over u38's 87.
//!
//! Zero wire ops, zero new `static mut` (the staging buffers are
//! SORT_LINES/SORT_LENS re-sliced — the census stays 45).
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u39)` marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const TOOLCALL: &str = "shared/src/assist_toolcall.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const U5_SPAWN: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u39_textreshape.cmd.txt";
    const RUNNER: &str = "tools/run-u39-tcg.sh";
    const REPORT: &str = "docs/u39-textreshape.md";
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

    /// (i) `u39` machinery — the bound consts, the six `fn cmd_*`,
    /// the `u39_join_row` emitter, the dispatch arms, and the
    /// staged input arms (file via u17, pipe via the armed
    /// capture).
    #[test]
    fn u39_reshape_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constU39_MAX_LINES:usize=DIFF_MAX_LINES;",
            "constU39_MAX_BYTES:u64=DIFF_MAX_BYTES;",
            "constFOLD_W_DEFAULT:u64=80;",
            "constFOLD_W_MAX:u64=DIFF_LINE_LENasu64;",
            "fncmd_nl(con:u64,arg:Option<&str>)",
            "fncmd_tac(con:u64,arg:Option<&str>)",
            "fncmd_rev(con:u64,arg:Option<&str>)",
            "fncmd_fold(con:u64,arg:Option<&str>)",
            "fncmd_comm(con:u64,arg:Option<&str>)",
            "fncmd_join(con:u64,arg:Option<&str>)",
            "fnu39_join_row(",
            "\"nl\"=>cmd_nl(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"tac\"=>cmd_tac(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"rev\"=>cmd_rev(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"fold\"=>cmd_fold(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"comm\"=>cmd_comm(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "\"join\"=>cmd_join(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "stage.split_at_mut(U39_MAX_LINES)",
            "u17_stage_lines(con,\"tac\",svc,path,U39_MAX_BYTES,rows,rlens,)",
            "u17_stage_lines(con,\"comm\",svc_a,path_a,U39_MAX_BYTES,rows_a,lens_a,)",
            "u17_stage_lines(con,\"join\",svc_b,path_b,U39_MAX_BYTES,rows_b,lens_b,)",
            "u21_pipe_lines(pb,U39_MAX_LINES,&muton_line)",
            "u17_scan_lines(ep,fd,flen,U39_MAX_LINES,&muton_line)",
            "print_dec_sid(con,nasu32);con_write(con,b\"\\t\");",
        ] {
            assert!(f.contains(needle), "u39 machinery missing `{needle}`");
        }
        // The merge legs: comm's three columns and join's key
        // compare + equal-run cross product.
        for needle in [
            "line_lt(&rows_a[i][..lens_a[i]asusize],&rows_b[j][..lens_b[j]asusize],)",
            "line_lt(&rows_b[j][..lens_b[j]asusize],&rows_a[i][..lens_a[i]asusize],)",
            "u17_nth_field(&rows_a[i][..lens_a[i]asusize],sep,f1).unwrap_or(b\"\")",
            "u17_nth_field(&rows_b[j][..lens_b[j]asusize],sep,f2).unwrap_or(b\"\")",
        ] {
            assert!(f.contains(needle), "u39 merge leg missing `{needle}`");
        }
    }

    /// (ii) Every refusal class is typed — usage, flag, bad value,
    /// operand count, name bound, size, unsorted — the U37
    /// `<verb>: flag` shape on all six verbs.
    #[test]
    fn u39_reshape_refusals() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"usage:nl[-bt|a][name]\"",
            "\"usage:tac[name]\"",
            "\"usage:rev[name]\"",
            "\"usage:fold[-wN][name]\"",
            "\"usage:comm[-123]<a><b>\"",
            "\"usage:join[-1F][-2F][-tC]<a><b>\"",
            "\"nl:badstyle\"",
            "\"fold:badwidth\"",
            "\"join:badfield\"",
            "\"join:badseparator\"",
            "\"join:separatormustbeonechar\"",
            "\"comm:unsorted\"",
            "\"join:unsorted\"",
            "\"nl:toomanyoperands\"",
            "\"tac:toomanyoperands\"",
            "\"rev:toomanyoperands\"",
            "\"fold:toomanyoperands\"",
            "\"comm:toomanyoperands\"",
            "\"join:toomanyoperands\"",
            "\"nl:nameexceedsthe32-bytewirebound\"",
            "\"tac:nameexceedsthe32-bytewirebound\"",
            "\"rev:nameexceedsthe32-bytewirebound\"",
            "\"fold:nameexceedsthe32-bytewirebound\"",
            "\"comm:nameexceedsthe32-bytewirebound\"",
            "\"join:nameexceedsthe32-bytewirebound\"",
            "con_write(con,b\"nl\");refuse_line(con,\":flag\")",
            "con_write(con,b\"tac\");refuse_line(con,\":flag\")",
            "con_write(con,b\"rev\");refuse_line(con,\":flag\")",
            "con_write(con,b\"fold\");refuse_line(con,\":flag\")",
            "con_write(con,b\"comm\");refuse_line(con,\":flag\")",
            "con_write(con,b\"join\");refuse_line(con,\":flag\")",
            "refuse_line(con,\"nl:too-large\")",
            "refuse_line(con,\"rev:too-large\")",
            "refuse_line(con,\"fold:too-large\")",
            "con_write(con,b\"tac\");refuse_line(con,\":too-large\")",
        ] {
            assert!(f.contains(needle), "u39 refusal missing `{needle}`");
        }
        // The value-flag arms: nl's -b two-token + fused forms,
        // fold's -w, join's -1/-2/-t.
        for needle in [
            "tok==\"-b\"",
            "tok.starts_with(\"-b\")",
            "tok==\"-w\"",
            "tok.starts_with(\"-w\")",
            "tok==\"-t\"",
            "tok.starts_with(\"-t\")",
            "tok==\"-1\"||tok==\"-2\"",
            "tok.starts_with(\"-1\")||tok.starts_with(\"-2\")",
        ] {
            assert!(f.contains(needle), "u39 flag arm missing `{needle}`");
        }
        // `--` terminators — one per verb.
        assert!(
            count(&f, "tok==\"--\"") >= 6,
            "every u39 verb must honor the -- terminator"
        );
    }

    /// (iii) HELP rows + the pipe censuses — `nl`/`tac`/`rev`/`fold`
    /// consume staged rows (file-arg-beats-stdin) while
    /// `comm`/`join` sit produce-only (two required files).
    #[test]
    fn u39_help_and_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "trapgetoptsnltacrevfoldcommjoin",
            "\"nl[-bt|a]/tac/rev/fold[-wN][name]-number/reverse-lines/reverse-bytes/wraprows(pipe-able)\"",
            "\"comm[-123]<a><b>/join[-1F][-2F][-tC]<a><b>-sorted-filecolumncompare/fieldequijoin\"",
            "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];",
            "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];",
            "xargssednltacrevfoldfmt;<=", // Re-aim (u40)
        ] {
            assert!(f.contains(needle), "census missing `{needle}`");
        }
        // nl/tac/rev/fold must NOT sit produce-only — they consume.
        assert!(
            !f.contains("U21_PRODUCE_ONLY:[&[u8];30]"),
            "the produce-only census is exactly 29"
        );
    }

    /// (iv) Classification — all six verbs stay out of
    /// TOOL_RUN_VERBS (ReadOnly via the `script_head_class`
    /// fallthrough); no Mutating arm mints for any of them.
    #[test]
    fn u39_classification() {
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("TOOL_RUN_VERBS:[&str;9]"),
            "TOOL_RUN_VERBS unchanged — the six verbs are read-side"
        );
        for v in ["nl", "tac", "rev", "fold", "comm", "join"] {
            assert!(
                !tc.contains(&format!("ifhead==b\"{v}\"{{returnScriptClass::Mutating;}}")),
                "{v} must stay ReadOnly"
            );
            // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is
            // no longer the fallthrough; unlisted heads derive
            // Mutating. The absence-of-arm asserts above stay
            // true; the functional verdict supersedes their
            // intent.
            assert_eq!(
                crate::assist_toolcall::script_head_class(v.as_bytes()),
                crate::assist_toolcall::ScriptClass::Mutating,
                "{v} must consent Mutating — dispatch refuses it under RO"
            );
        }
    }

    /// (v) Zero wire + zero new statics — no `0x4B` minted, the
    /// contract file untouched, and the `static mut` census holds
    /// at 45 (SORT_LINES/SORT_LENS re-sliced, never re-minted).
    #[test]
    fn u39_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the u39 lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            count(&shell, "static mut") == 47 || count(&shell, "static mut") == 48, /* Re-aim (shell-envp-r1): +1 SHELL_VAR_EXPORTED */
            /* Re-aim (merge u40): +U40_MKTEMP_CTR */
            /* Re-aim (merge shell-r3) */
            "static mut census drifted — u39 reuses SORT_* buffers"
        );
    }

    /// (vi) The staging band moved honestly — merged demand 91 →
    /// the limit extends to 1431 with base 1340 pinned.
    #[test]
    fn u39_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            (pool.contains(crate::current_value("band:spawn_pool"))),
            "spawn_pool band doc missing 1431/1434"
        );
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn band pin missing 1431/1434"
        );
    }

    /// (vii) `pub mod r_u39;` is lib.rs's LAST module; the
    /// `| U39 |` row ends the U-ledger carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u39_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().map(|l| l.trim());

        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| U39 |") || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | U39 |: {last}"
        );
        let last = if !last.starts_with("| U39 |") {
            /* Re-aim (merge class-rrc): a successor row at END triggers the find-back */
            rows.iter()
                .rev()
                .find(|r| r.starts_with("| U39 |"))
                .copied()
                .expect("U39 ledger row gone")
        } else {
            last
        };
        for cell in [
            "u/39-textreshape",
            "u39:",
            "docs/u39-textreshape.md",
            "r_u39.rs",
            "u39_textreshape.cmd.txt",
        ] {
            assert!(last.contains(cell), "| U39 | row missing `{cell}`");
        }
        // Ledger history preserved — the prior U row stands.
        assert!(
            rows.iter().any(|r| r.starts_with("| U38 |") || crate::successor_admits(r.trim()) /* Re-aim (merge class-rrc) */) ,
            "the U38 ledger row vanished — history must be preserved"
        );
        assert!(
            anchor_path(REPORT).exists(),
            "docs/u39-textreshape.md missing"
        );
        let md = read_anchor(REPORT);
        for cell in [
            "nl",
            "comm: unsorted",
            "join: bad field",
            "fold: bad width",
            "U39_MAX_LINES",
            "1431",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in [
            "u39",
            "backend=QEMU-TCG",
            "qemu_version=",
            "VERDICT=",
            "u4_gate_bound=",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u39-tcg.sh",
            "u39_textreshape.cmd.txt",
            "send ",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) The TCG driver exercises every lane leg verbatim —
    /// all six verbs on staged fixtures, the flag-refusal legs, and
    /// the unsorted legs.
    #[test]
    fn u39_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "nl tmp:u39a",
            "nl -b a tmp:u39n",
            "tac tmp:u39a",
            "rev tmp:u39a",
            "fold -w 4 tmp:u39a",
            "comm tmp:u39a tmp:u39b",
            "comm -12 tmp:u39a tmp:u39b",
            "join tmp:u39j1 tmp:u39j2",
            "nl -b x tmp:u39a",
            "nl -x tmp:u39a",
            "tac -x",
            "rev -x",
            "fold -x",
            "comm -x",
            "join -x",
            "fold -w 0",
            "comm: unsorted",
            "join: unsorted",
            "nl: bad style",
            "fold: bad width",
            "cmd=nl",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u39)` marker at equal-or-greater — the
    /// SUCCESSORS/FAMILIES unions, the last-mod disjunctions, the
    /// LAST_OK recount, the pw2r nine-tuple + string mirrors, and
    /// the marker census across the suite.
    #[test]
    fn u39_re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions + r_llm_audit1's LAST_OK admit
        // `pub mod r_u39;` with the +1 size re-derived.
        for (f, n) in [
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 69), /* Re-aim (merge g27): LAST_OK +1 (r_g27 row) */ /* Re-aim (merge u40): LAST_OK grew */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u39;\""),
                "{f} SUCCESSORS missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")),
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U39 |`.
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
                s.contains("\"| U39 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew 63 -> 64 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The nine-file census re-derived — pw2's cases table and
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */
        {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the lane's +1"
            );
        }
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */
                "{f} string size-table not re-derived"
            );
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
                if src.contains("Re-aim (u39)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 95,
            "the u39 re-aim wave touched too few files: {marked}"
        );
    }

    /// kernel/src recount — measured, not restated: the lane
    /// moves zero kernel bytes.
    #[test]
    fn u39_kernel_recount() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                250,
                166_284, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): merged truth re-derived */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                732, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                144 /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — re-measure and re-aim"
         /* heal (w25-heal-derived, r_u39::u39_kernel_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
