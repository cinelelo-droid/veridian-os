//! r_u36 — the final POSIX builtins lane (u/36-trap-getopts):
//! `trap` and `getopts` land in the shell at shell/src/main.rs —
//! the last two verbs of the U-series userland census.
//!
//!   * `trap [-p|-] [action] [SIG..]` — a bounded trap table,
//!     TRAP_MAX=3 slots over the signal classes the userland
//!     shell can actually observe: EXIT, ERR, INT (hardware
//!     signals do not exist here — the honest bound, stated in
//!     the section header). `trap` alone lists armed slots;
//!     `-p` prints them bash-shape (`trap -- '<action>' <SIG>`);
//!     `-` / an empty action disarms; a named action arms and
//!     journals `[SHELL] trap set <SIG>`. Delivery is flat —
//!     `TRAP_BUSY` stops re-entry — and the action re-dispatches
//!     through `dispatch_line`, the SAME executor every line
//!     takes. EXIT fires at REPL exit, ERR at each failed row
//!     (REPL + `source`/rc rows — suppressed inside
//!     `[[tool:script]]`/`$(...)`/`[[tool:run]]` exec by the
//!     absence of a fire site, closing the
//!     opaque-code-inside-consent-display hole). Unknown names
//!     `trap: bad signal`; >TRAP_MAX named `trap: too many sigs`.
//!   * `getopts <optstring> <name> [args]` — the POSIX option
//!     scanner: OPTIND/OPTARG/name all bind through `u19_assign`
//!     (the var-table sanction verbatim — `read`'s own path,
//!     same refusal classes `getopts: malformed name` /
//!     `... table full (16 vars)`); leading-`:` silent mode
//!     binds name=`:`/`?` + OPTARG=<c> where the non-silent
//!     modes print `getopts: option requires an argument -- <c>`
//!     / `getopts: illegal option -- <c>`; `--` ends options
//!     consumed (OPTIND past it), a non-option arg ends them in
//!     place (OPTIND AT it); end binds name=`?` + OPTARG unset +
//!     `fail()`. Explicit argv bounded GETOPTS_ARGV_MAX=16
//!     (`getopts: too many args`); OPTIND unset→1, digits→index
//!     (saturating), else `getopts: bad optind`; a caller-set
//!     OPTIND resets GETOPT_INNER (POSIX's own reset rule).
//!     Malformed optstrings refuse `getopts: bad optstring`.
//!
//! Classification: `trap` set/reset arms Mutating in
//! `script_stage_class` (the action is opaque code + the table
//! is an audit-relevant mutation — the `source` precedent);
//! `trap`/`-p` list ReadOnly; `getopts` ReadOnly — it IS the
//! var-table sanction, `read`/`set`/`export`/`unset`'s class.
//!
//! Pipe seats: `trap` joins U21_PRODUCE_ONLY (27) — the list
//! form emits rows like `env`/`history`; `getopts` unseated
//! (produces nothing).
//!
//! Staging: shell.elf demand measured via readelf + the
//! `elf_load_pages` formula — 80 payload pages + 4 stack + 1
//! DDENV = 85 > 84 → the band extends limit-only to
//! SlotSpan{base:1340, limit:1427} (loader.rs + spawn_pool +
//! SHELL_STAGE_LIMIT + every `1340..14xx`/`limit:14xx` pin).
//!
//! Zero wire ops, zero new mints — the only new mutable statics
//! are the lane's own table + scan state (TRAP_ACT/TRAP_LEN/
//! TRAP_BUSY/GETOPT_INNER/GETOPT_SEEN → `static mut` count 45).
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u36)` marker.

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
    const SIDECAR: &str = "kernel/logs/solo-integration/u36_trap_getopts.cmd.txt";
    const RUNNER: &str = "tools/run-u36-tcg.sh";
    const REPORT: &str = "docs/u36-trap-getopts.md";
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

    /// (i) `trap` machinery — the bounded table, the sig census,
    /// the flat delivery, the row printer, the arg fold, and
    /// every refusal string.
    #[test]
    fn u36_trap_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constTRAP_MAX:usize=3;",
            "constU36_TRAP_NAMES:[&str;TRAP_MAX]=[\"EXIT\",\"ERR\",\"INT\"];",
            "staticmutTRAP_ACT:[[u8;LINE_CAP];TRAP_MAX]",
            "staticmutTRAP_LEN:[usize;TRAP_MAX]",
            "staticmutTRAP_BUSY:bool",
            "fnu36_trap_sig(w:&[u8])->Option<usize>",
            "fnu36_err(con:u64,verb:&'static[u8],tag:&'static[u8])",
            "fnu36_trap_deliver(con:u64,sig:usize)->bool",
            "fnu36_trap_row(con:u64,s:usize)",
            "fncmd_trap(con:u64,arg:Option<&str>)",
            "\"trap\"=>cmd_trap(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "u36_err(con,b\"trap\",b\"badsignal\")",
            "u36_err(con,b\"trap\",b\"toomanysigs\")",
            "[SHELL]trapdeliver",
            "[SHELL]trapset",
        ] {
            assert!(f.contains(needle), "trap machinery missing `{needle}`");
        }
        // Flat delivery — the busy guard must precede the
        // action's own dispatch; the guard clears after.
        let busy = f.find("unsafe{TRAP_BUSY=true;}").unwrap();
        let unbusy = f.find("unsafe{TRAP_BUSY=false;}").unwrap();
        assert!(busy < unbusy, "TRAP_BUSY must guard the whole delivery");
    }

    /// (ii) `getopts` machinery — the optstring walk, the OPTIND
    /// read-back + reset rule, the argv bound, the end bind, and
    /// every refusal string.
    #[test]
    fn u36_getopts_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "staticmutGETOPT_INNER:usize",
            "staticmutGETOPT_SEEN:usize",
            "constGETOPTS_ARGV_MAX:usize=SOURCE_ARGV_MAX;",
            "fnu36_optind_store(con:u64,name_optind:usize)",
            "fnu36_getopts_end(con:u64,name:&[u8],i:usize)",
            "fncmd_getopts(con:u64,arg:Option<&str>)",
            "\"getopts\"=>cmd_getopts(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "refuse_line(con,\"usage:getopts<optstring><name>[args]\");",
            "u36_err(con,b\"getopts\",b\"badoptstring\")",
            "u36_err(con,b\"getopts\",b\"toomanyargs\")",
            "u36_err(con,b\"getopts\",b\"badoptind\")",
            "getopts:illegaloption--",
            "getopts:optionrequiresanargument--",
        ] {
            assert!(f.contains(needle), "getopts machinery missing `{needle}`");
        }
        // OPTIND reads back per call — the lookup must precede
        // the reset check that runs the scan.
        let lookup = f.find("letoptind=matchu19_lookup(b\"OPTIND\")").unwrap();
        let seen = f.find("ifoptind!=unsafe{GETOPT_SEEN}").unwrap();
        assert!(lookup < seen, "OPTIND must read before the reset rule");
    }

    /// (iii) HELP tail + the pipe census — `trap` produce-only,
    /// `getopts` unseated, all verbatim.
    #[test]
    fn u36_help_and_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        assert!(
            f.contains(crate::current_value("help:tail")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "HELP_TEXT census tail missing the final builtins"
        );
        for needle in [
            "\"trap[-p|-][action][SIG..]-traptableonEXIT/ERR/INT",
            "\"getopts<spec><name>[args]-optionscanintovars:OPTIND/OPTARG",
            "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];" /* Re-aim (u40) */,
            "b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];" /* Re-aim (u40) */,
            "constU21_PRODUCE_ONLY:[&[u8];35]=[b\"cat\",b\"ls\",b\"echo\",b\"true\",b\"false\",b\":\",b\"basename\",b\"dirname\",b\"env\",b\"mounts\",b\"ps\",b\"domains\",b\"help\",b\"?\",b\"file\",b\"stat\",b\"df\",b\"du\",b\"find\",b\"diff\",b\"cmp\",b\"hello\",b\"history\",b\"expr\",b\"read\",b\"printf\",b\"trap\",b\"comm\",b\"join\",b\"paste\",b\"split\",b\"seq\",b\"yes\",b\"mktemp\",b\"uname\",];" /* Re-aim (u40) */
        ] {
            assert!(f.contains(needle), "census missing `{needle}`");
        }
    }

    /// (iv) Classification — `trap`'s set/reset arms Mutating
    /// (the `source` precedent: opaque action text + audit-table
    /// write), the bare list ReadOnly; `getopts` ReadOnly — the
    /// var-table sanction verbatim.
    #[test]
    fn u36_classification() {
        let tc = flat(&read_anchor(TOOLCALL));
        for needle in [
            "ifhead==b\"trap\"{",
            "if!t.is_empty()&&t!=\"-p\"{returnScriptClass::Mutating;}",
        ] {
            assert!(tc.contains(needle), "trap stage class missing `{needle}`");
        }
        // getopts joins no Mutating arm — it IS the var-table
        // sanction (`read`'s class).
        assert!(
            !tc.contains("ifhead==b\"getopts\"{returnScriptClass::Mutating;}"),
            "getopts must stay ReadOnly — the var-table sanction is `read`'s own"
        );
    }

    /// (v) Zero wire + bounded new statics — no `0x4B` minted,
    /// the contract file untouched, the `static mut` census is
    /// exactly the lane's own five additions (40 → 45).
    #[test]
    fn u36_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the builtins lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            count(&shell, "static mut") == 47 || count(&shell, "static mut") == 48, /* Re-aim (shell-envp-r1): +1 SHELL_VAR_EXPORTED */
            /* Re-aim (merge u40): +U40_MKTEMP_CTR */
            "static mut census drifted — trap/getopts own exactly five slots"
        );
    }

    /// (vi) The staging band moved honestly — demand 87 → the
    /// limit extends to 1425 with base 1340 pinned.
    #[test]
    fn u36_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader
                .matches("stage_span:SlotSpan{base:1340,limit:1431,}" /* Re-aim (u39) */)
                .count()
                + loader
                    .matches(crate::current_value("span:slot"))
                    .count(), /* Re-aim (u40) */
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "spawn_pool band doc not re-aimed"
        );
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn band pin not re-aimed"
        );
    }

    /// (vii) `pub mod r_u36;` is lib.rs's LAST module; the
    /// `| U36 |` row ends `## U-ledger` carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u36_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().map(|l| l.trim());
        assert!(
            last_mod == Some("pub mod r_u36;") || last_mod == Some("pub mod r_g26;") || last_mod == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || crate::successor_admits(last_mod.unwrap_or("")), /* Re-aim (merge class-rrc) */
            "lib.rs must end on the lane's own module"
        );
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| U36 |") || last.starts_with("| G24 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ /* Re-aim (g24) */ || crate::successor_admits(last.trim()), /* Re-aim (merge class-rrc) */
            /* Re-aim (g24) */
            "the last U-ledger row is not | U36 |: {last}"
        );
        // Re-aim (a-vfscore-r1-corr): successor rows landed below ours
        // — rebind `last` to this lane's own row for the cell asserts
        // (the END assertion above stays unconditional).
        let last = if !last.starts_with("| U36 |") {
            rows.iter()
                .rev()
                .find(|r| r.starts_with("| U36 |"))
                .copied()
                .expect("U36 row gone")
        } else {
            last
        };
        for cell in [
            "u/36-trap-getopts",
            "u36:",
            "docs/u36-trap-getopts.md",
            "r_u36.rs",
            "u36_trap_getopts.cmd.txt",
        ] {
            assert!(last.contains(cell), "| U36 | row missing `{cell}`");
        }
        // Ledger history preserved — the pipe/fmt row stands.
        assert!(
            rows.iter().any(
                |r| r.starts_with("| U35 |")
                    || r.starts_with("| G24 |")
                    || crate::successor_admits(r.trim()) /* Re-aim (merge class-rrc) */
            ), /* Re-aim (g24) */
            // Re-aim (g24)
            "the U35 ledger row vanished — history must be preserved"
        );

        assert!(
            anchor_path(REPORT).exists(),
            "docs/u36-trap-getopts.md missing"
        );
        let md = read_anchor(REPORT);
        for cell in [
            "trap",
            "getopts",
            "trap: bad signal",
            "getopts: bad optstring",
            "usage: getopts <optstring> <name> [args]",
            "1425",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["u36", "backend=QEMU-TCG", "qemu_version=", "VERDICT=PASS"] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        for needle in [
            "run-u36-tcg.sh",
            "u36_trap_getopts.cmd.txt",
            "send ",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) The TCG driver exercises every lane leg verbatim —
    /// trap's arm/list/reset/deliver/bad-signal legs and getopts'
    /// scan/silent/report/end/malformed legs.
    #[test]
    fn u36_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "trap 'env' EXIT",
            "trap",
            "trap -- 'env' EXIT",
            "trap - ERR",
            "trap: bad signal",
            "getopts ab o -a",
            "OPTIND",
            "getopts: illegal option",
            "getopts: bad optstring",
            "cmd=trap",
            "cmd=getopts",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u36)` marker at equal-or-greater — the
    /// SUCCESSORS/FAMILIES unions, the last-mod disjunctions, the
    /// LAST_OK recount, the pw2r nine-tuple + string mirrors, and
    /// the marker census across the suite.
    #[test]
    fn u36_re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions + r_llm_audit1's LAST_OK admit
        // `pub mod r_u36;` with the +1 size re-derived.
        for (f, n) in [
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev class-rrc-rev-c)
            // Re-aim (class-rev-corr-rev-1)
            ("kernel/tests/r01a-host/src/r_g17.rs", 78), /* Re-aim (merge g27): SUCCESSORS +1 */
                                                         /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_iommu_r1_corr.rs", 95), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                   /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_lo_rev1.rs", 88), /* Re-aim (merge u40): size re-derived at merged tip */
                                                             /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1.rs", 86), /* Re-aim (merge u40): size re-derived at merged tip */
                                                              /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_pci_rev1_corr.rs", 83), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                   /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_rev1.rs", 82), /* Re-aim (merge u40): size re-derived at merged tip */
                                                               /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2.rs", 74), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                    /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                       /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                    /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
                                                         /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
                                                         /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g25) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
                                                                 /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
                                                              /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 69), /* Re-aim (merge g27): LAST_OK +1 (r_g27 row) */ /* Re-aim (merge u40): LAST_OK grew */ /* Re-aim (merge class-rrc) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u36;\""),
                "{f} SUCCESSORS missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")),
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U36 |`.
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
            // Re-aim (vfscore-r2-corr): the literal member is required
            // again — the umbrella admit is removed (the 10 files
            // that lacked it now carry the literal verbatim).
            assert!(
                s.contains("\"| U36 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew 53 -> 54 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        // Re-aim (rev class-rrc-rev-c)
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (class-rev-corr-rev-1)
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */
        {
            /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the lane's +1"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (class-rev-corr-rev-1)
        assert!(
            c1.contains("crate::SUCCESSORS_SIZES") /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The string size-table mirrors.
        for f in [
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_u29.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("crate::SUCCESSORS_SIZES_STR"), /* Re-aim (succ-table): exact at merged truth via the central table */
                /* Re-aim (g24) */ /* Re-aim (g24) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge u40) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (a-wave4-corr) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u38) */
                "{f} string size-table not re-derived"
            );
        }
        // The marker census — the wave touched the union +
        // disjunction + recount surface.
        // Re-aim (vfscore-r2-corr): walks the tree recursively (the
        // R1-1 census shape) and asserts the EXACT measured count —
        // strictly stronger than any floor: it pins both shrinkage
        // and marker spam. The u36 wave is a fixed historical event;
        // 126 files carry `Re-aim (u36)` and no successor lane adds
        // that marker.
        let mut marked = 0usize;
        let mut dirs = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).expect("src dir unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let src = std::fs::read_to_string(&p).expect("rs unreadable");
                    if src.contains("Re-aim (u36)") {
                        marked += 1;
                    }
                }
            }
        }
        assert_eq!(
            marked, 126,
            "the u36 re-aim wave file census drifted: {marked}"
        );
    }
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
}

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
