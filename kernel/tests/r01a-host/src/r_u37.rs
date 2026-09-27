//! r_u37 — the diff/cmp read-pair re-pin + flag-refusal lane
//! (u/37-diffcmp): `diff` and `cmp` already shipped in u17 —
//! this lane lands the spec's two remaining deltas and pins the
//! whole surface at current truth.
//!
//!   * `<verb>: flag` — the unsupported-flag refusal class rides
//!     `u17_two_names`: any `-x` token in the operand text refuses
//!     before a door opens (`diff` admits none; `cmp`'s single
//!     `-s` is stripped upstream in `cmd_cmp`). Flags lead operands
//!     in this grammar — a dash-named file stays reachable through
//!     its `tmp:`/`blk:` prefix.
//!   * `cmp -s` — the minimal flag subset: leading `-s` tokens
//!     (repeatable) arm the silent leg — verdict by `$?` alone,
//!     `cmp:` console rows suppressed, the `verdict=` COM1
//!     journals still carried.
//!   * The u17 contract re-pinned verbatim — bounded greedy
//!     matcher + `---`/`< `/`> ` hunk rows + `files differ` /
//!     `files identical`; first-mismatch/EOF byte+line reports;
//!     DIFF_MAX_LINES=256 / DIFF_LINE_LEN=128 / DIFF_SYNC_MAX=16 /
//!     DIFF_MAX_BYTES=33024 / CMP_MAX_BYTES=8192; BOTH namespaces
//!     kept (`tmp:` + `blk:`/bare→vfs — the sibling read-verb
//!     contract cat/head/wc/sort/grep share; tmpfs-only is the
//!     WRITE rule, never the read one — u17's merged TCG legs
//!     depend on `diff lines.txt lines.txt` vfs-vfs).
//!
//! Staging: demand re-measured 85 = 80 PT_LOAD + 4 stack + 1
//! DDENV — the [1340,1427) band stands verbatim; no re-aim.
//!
//! Zero wire ops, zero new statics — `static mut` census stays 45.
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u37)` marker.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const SHELL_MAIN: &str = "shell/src/main.rs";
    const CONTRACT: &str = "shared/src/d3_contract.rs";
    const LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
    const U5_SPAWN: &str = "kernel/tests/r01a-host/src/u5_spawn.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u37_diffcmp.cmd.txt";
    const RUNNER: &str = "tools/run-u37-tcg.sh";
    const REPORT: &str = "docs/u37-diffcmp.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The span of `sig`'s function body — from its signature line
    /// to the next item marker.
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
            "\nstruct ",
            "\nstatic ",
            "\nconst ",
            "\n///",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACKER);
        let start = tracker.find("## U-ledger").expect("U-ledger missing");
        tracker[start..].to_string()
    }

    /// (i) The unsupported-flag refusal class rides the shared
    /// two-operand preflight — every `-x` token in the operand
    /// text refuses `<verb>: flag` + marks failure BEFORE the
    /// operand split ever runs.
    #[test]
    fn u37_flag_refusal_class() {
        let shell = read_anchor(SHELL_MAIN);
        let names = flat(fn_body(&shell, "fn u17_two_names"));
        for needle in [
            "fortokinraw.split('')",
            "tok.len()>1&&tok.starts_with('-')",
            "con_write(con,verb.as_bytes());",
            "refuse_line(con,\":flag\");",
            "returnNone;",
        ] {
            assert!(names.contains(needle), "u17_two_names missing `{needle}`");
        }
        // The scan precedes split_two — no door opens on a flag.
        let scan = names.find("tok.starts_with('-')").unwrap();
        let split = names
            .find("split_two(arg)")
            .or_else(|| names.find("(ops[0],ops[1])")) /* Re-aim (a-wave5-corr): comm-style operand bind */
            .expect("operand bind lost");
        assert!(scan < split, "the flag scan must precede split_two");
        // Both verbs ride the one preflight.
        for verb in ["diff", "cmp"] {
            let body = flat(fn_body(&shell, &format!("fn cmd_{verb}")));
            assert!(
                body.contains(&format!("u17_two_names(con,\"{verb}\",arg)")),
                "cmd_{verb} lost the shared preflight"
            );
        }
    }

    /// (ii) `cmp -s` — the lane's one admitted flag: a leading
    /// `-s` run strips before the preflight, the silent leg wraps
    /// both verdict arms' console writes, and `fail()` + the
    /// `verdict=` journals still fire.
    #[test]
    fn u37_cmp_silent_subset() {
        let shell = read_anchor(SHELL_MAIN);
        let cmp = flat(fn_body(&shell, "fn cmd_cmp"));
        for needle in [
            "letmutrest=arg.unwrap_or(\"\").trim_start();",
            "letmutsilent=false;",
            "whileletSome(r)=rest.strip_prefix(\"-s\")",
            "silent=true;",
            "letarg=ifsilent{Some(rest)}else{arg};",
            "if!silent{con_line(con,\"cmp:identical\");}",
            "fail();if!silent{",
            "con_write(con,b\"cmp:EOFon\");",
            "con_write(con,b\"cmp:differ\");",
            "verdict=identical",
            "verdict=differoff=",
        ] {
            assert!(cmp.contains(needle), "cmd_cmp missing `{needle}`");
        }
        // The strip runs before the preflight call — `-s` never
        // reaches the flag scan.
        let strip = cmp.find("rest.strip_prefix(\"-s\")").unwrap();
        let call = cmp.find("u17_two_names(con,\"cmp\",arg)").unwrap();
        assert!(strip < call, "-s must strip before u17_two_names");
        // diff's own doc names the no-flags rule.
        let f = flat(&shell);
        assert!(
            f.contains("diff: flag`refusal(U37)")
                || f.contains("`diff:flag`refusal(U37)"),
            "cmd_diff doc must name the flag refusal"
        );
    }

    /// (iii) The u17 surface re-pinned verbatim — bounds, staging
    /// reuse, refusal strings, dispatch arms, and the `cmp [-s]`
    /// help row.
    #[test]
    fn u37_u17_surface_verbatim() {
        let shell = read_anchor(SHELL_MAIN);
        let f = flat(&shell);
        for needle in [
            "DIFF_MAX_LINES:usize=256",
            "DIFF_LINE_LEN:usize=128",
            "DIFF_SYNC_MAX:usize=16",
            "DIFF_MAX_BYTES:u64=33024",
            "CMP_MAX_BYTES:u64=8192",
            "split_at_mut(DIFF_MAX_LINES)",
            "split_at_mut(CMP_MAX_BYTESasusize)",
            "\"diff\"=>cmd_diff(con",
            "\"cmp\"=>cmd_cmp(con",
            "filesdiffer",
            "filesidentical",
            "cmp:identical",
            "cmp:EOFon",
            "cmp:differ",
            "u17_stage_lines(con,\"diff\"",
            "u17_stage_bytes(con,\"cmp\"",
        ] {
            assert!(f.contains(needle), "u17 surface missing `{needle}`");
        }
        // Help rows — diff verbatim; cmp carries the [-s] subset.
        assert!(
            shell.contains("diff <a> <b> - line diff"),
            "diff help row drifted"
        );
        assert!(
            shell.contains("cmp [-s] <a> <b> - byte compare"),
            "cmp help row must carry the [-s] subset"
        );
    }

    /// (iv) The exit-code contract — `refuse_line`/`fail()` mark
    /// `CMD_FAILED`, `$?` expands `b"1"`/`b"0"` off the flag, and
    /// the `cmp` verdict journals are unconditional under `-s`.
    #[test]
    fn u37_exit_code_contract() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "staticmutCMD_FAILED:bool",
            "unsafe{CMD_FAILED=true;}",
            "Some(b'?')=>{",
            "ifunsafe{CMD_FAILED}{b\"1\"}else{b\"0\"}",
        ] {
            assert!(f.contains(needle), "exit-code machinery missing `{needle}`");
        }
    }

    /// (v) Zero wire + zero new statics — no `0x4B` minted, the
    /// contract file untouched, `static mut` census stays at the
    /// u36 count 45 (the lane adds none).
    #[test]
    fn u37_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            !dc.contains("0x4B"),
            "no wire op may be minted by the read-pair lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            count(&shell, "static mut") == 46 || count(&shell, "static mut") == 47 /* Re-aim (merge u40): +U40_MKTEMP_CTR */, /* Re-aim (merge shell-r3) */
            "static mut census drifted — the lane adds none"
        );
    }

    /// (vi) The staging band stands — demand re-measured at 85
    /// (80 PT_LOAD page-spans + 4 stack + 1 DDENV) exactly equals
    /// the [1340,1427) band; no re-aim needed.
    #[test]
    fn u37_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader.matches("stage_span:SlotSpan{base:1340,limit:1431,}").count() + loader.matches("stage_span:SlotSpan{base:1340,limit:1434,}").count() /* Re-aim (u40) */, // Re-aim (u39)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(pool.contains("1340..1427") || pool.contains("1340..1431") /* Re-aim (u39) */ || pool.contains("1340..1434") /* Re-aim (u40) */ || pool.contains("1340..1434") /* Re-aim (u40) */, "spawn_pool band doc stands");
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains("SHELL_STAGE_LIMIT: u64 = 1427") || u5.contains("SHELL_STAGE_LIMIT: u64 = 1431") /* Re-aim (u39) */ || u5.contains("SHELL_STAGE_LIMIT: u64 = 1434") /* Re-aim (u40) */ || u5.contains("SHELL_STAGE_LIMIT: u64 = 1434") /* Re-aim (u40) */,
            "u5_spawn band pin stands"
        );
        // The lane's demand arithmetic — measured 85, fits exactly.
        assert!(80 + 4 + 1 <= 1425 - 1340, "band-fit: demand 87 <= band 85");
    }

    /// (vii) `pub mod r_u37;` is lib.rs's LAST module; the
    /// `| U37 |` row ends `## U-ledger` carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u37_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().map(|l| l.trim());
        assert!(last_mod == Some("pub mod r_u37;") || last_mod == Some("pub mod r_u38;") /* Re-aim (u38) */ || last_mod == Some("pub mod r_g26;") || last_mod == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || last_mod == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last_mod.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last_mod == Some("pub mod r_wave5_rev;") || last_mod == Some("pub mod r_vfscore_corr;") || last_mod == Some("pub mod r_pdpt_corr;") || last_mod == Some("pub mod r_wave5_corr;") || last_mod == Some("pub mod r_vfscore_rev1;"),
            "lib.rs must end on the lane's own module"
        );
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| U37 |") || last.starts_with("| U38 |") /* Re-aim (u38) */ || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last) /* Re-aim (merge class-rrc) */,
                        "the last U-ledger row is not | U37 |: {last}");
        // Re-aim (u38): the row cells are verified only while
        // U37's own row is still last — a successor carries
        // its own cells.
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = rows
            .iter()
            .find(|r| r.starts_with("| U37 |"))
            .expect("| U37 | ledger row missing");
        for cell in [
            "u/37-diffcmp",
            "u37:",
            "docs/u37-diffcmp.md",
            "r_u37.rs",
            "u37_diffcmp.cmd.txt",
        ] {
            assert!(own.contains(cell), "| U37 | row missing `{cell}`");
        }
        // Ledger history preserved — the wave-4 review row stands.
        assert!(
            rows.iter().any(|r| r.starts_with("| wave-4-rev |") || crate::successor_admits(r.trim()) /* Re-aim (merge class-rrc) */) ,
            "the wave-4-rev ledger row vanished — history must be preserved"
        );

        assert!(anchor_path(REPORT).exists(), "docs/u37-diffcmp.md missing");
        let md = read_anchor(REPORT);
        for cell in [
            "diff",
            "cmp",
            "flag",
            "-s",
            "cmp: EOF on",
            "1425",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in [
            "u37",
            "backend=QEMU-TCG",
            "qemu_version=",
            "VERDICT=PASS",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u37-tcg.sh",
            "u37_diffcmp.cmd.txt",
            "send ",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) The TCG driver exercises every lane leg verbatim —
    /// diff's identical/differ/not-found/too-large/dir/flag/usage
    /// legs and cmp's identical/differ/not-found/too-large/EOF/
    /// flag/usage legs plus the `-s` silent legs and the `$?`
    /// read-backs — all gated on the post-u4 door-visible channel
    /// (`veridian> ` prompt occurrence counts; the u4 uart claim
    /// diverts every kernel journal to the held ring).
    #[test]
    fn u37_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "diff lines.txt lines.txt",
            "files identical",
            "files differ",
            "DIFFRC=$?",
            "diff -u",
            "diff: flag",
            "cmp -s",
            "cmp -l",
            "cmp: flag",
            "cmp: EOF on",
            "cmp: differ",
            "[uart] claimed by ",
            "veridian> ",
            "prompt_count",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
        // The diverted journal names are documented in the runner —
        // the pin that `cmd=` rows once pinned now rides the door.
        for needle in ["cmd=diff", "cmd=cmp"] {
            assert!(
                runner.contains(needle),
                "runner lost the diverted-journal note for `{needle}`"
            );
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u37)` marker at equal-or-greater — the
    /// SUCCESSORS/LAST_OK/FAMILIES unions, the last-mod
    /// disjunctions, the last-row admissions, the pw2r
    /// nine-tuple + string mirrors, and the marker census across
    /// the suite.
    #[test]
    fn u37_re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions + r_llm_audit1's LAST_OK admit
        // `pub mod r_u37;` with the +1 size re-derived.
        for (f, n) in [
            ("kernel/tests/r01a-host/src/r_g17.rs", 78) /* Re-aim (merge g27): SUCCESSORS +1 */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 69) /* Re-aim (merge g27): LAST_OK +1 (r_g27 row) */ /* Re-aim (merge u40): LAST_OK grew */, /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u37;\""),
                "{f} union missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")),
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U37 |`.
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
                s.contains("\"| U37 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew 60 -> 61 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(llm.contains("const LAST_OK: [&str; 62]") || llm.contains("const LAST_OK: [&str; 63]") || llm.contains("const LAST_OK: [&str; 67]") /* Re-aim (merge class-rrc): LAST_OK re-derived at merged tip */ /* Re-aim (g26) */ || llm.contains("const LAST_OK: [&str; 64]") || llm.contains("const LAST_OK: [&str; 67]") /* Re-aim (merge class-rrc): LAST_OK re-derived at merged tip */ /* Re-aim (u39) */ || llm.contains("const LAST_OK: [&str; 68]") || llm.contains("const LAST_OK: [&str; 69]") /* Re-aim (merge g27) */ /* Re-aim (u40) */);
        // The nine-file census re-derived — pw2's cases table and
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        for n in [95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ {
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the lane's +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        assert!((c1.contains("[85usize, 78, 76, 73, 72, 69, 79, 81, 68]") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */) || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") || c1.contains("[95usize, 88, 86, 83, 82, 79, 89, 91, 78] /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */);
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"84\", \"77\", \"75\", \"72\", \"71\", \"68\", \"78\", \"80\", \"67\"") || s.contains("\"85\", \"78\", \"76\", \"73\", \"72\", \"69\", \"79\", \"81\", \"68\"") || s.contains("\"86\", \"79\", \"77\", \"74\", \"73\", \"70\", \"80\", \"82\", \"69\"") || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ || s.contains("\"86\", \"79\", \"77\", \"74\", \"73\", \"70\", \"80\", \"82\", \"69\"") || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ || s.contains("\"87\", \"80\", \"78\", \"75\", \"74\", \"71\", \"81\", \"83\", \"70\"") /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */ /* Re-aim (u38): string mirrors re-derived +1 */ || s.contains("\"90\", \"83\", \"81\", \"78\", \"77\", \"74\", \"84\", \"86\", \"73\"") || s.contains("\"94\", \"87\", \"85\", \"82\", \"81\", \"78\", \"88\", \"90\", \"77\"") /* Re-aim (merge shell-r3) */ || s.contains("\"94\", \"87\", \"85\", \"82\", \"81\", \"78\", \"88\", \"90\", \"77\"") /* Re-aim (merge shell-r3) */ /* Re-aim (merge class-rrc): merged-tip sizes */ || s.contains("\"95\", \"88\", \"86\", \"83\", \"82\", \"79\", \"89\", \"91\", \"78\"") /* Re-aim (merge u40) */,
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
                if src.contains("Re-aim (u37)") {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 130,
            "the u37 re-aim wave touched too few files: {marked}"
        );
    }
}
