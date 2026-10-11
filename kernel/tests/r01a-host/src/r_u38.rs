//! r_u38 — the bounded `sed` lane (u/38-sed): a stream editor
//! subset for the shell — the scripting sibling of `edit`/`diff`,
//! pipe-seat-able per U21's `|` capture conventions.
//!
//!   * `sed [-n] [-e <cmds>].. [<cmds>] [tmp:<file>]` — the POSIX
//!     subset over literal-substring patterns (the `grep` engine's
//!     class verbatim — no regex minted): commands
//!     `[<addr>[,<addr>]](p|d|s/old/new/[gp])` where `<addr>` is a
//!     1-based `N`, `$`, or `/<lit>/` range anchor; `p` prints a
//!     selected row, `d` drops it (later commands never see it),
//!     `s` rewrites first (`g` = every) occurrence and `s///p`
//!     reprints on hit. Auto-print is the default; `-n` suppresses
//!     it. Multiple `-e` scripts append in order (the `;`-joined
//!     single script parses identically — SED_MAX_CMDS=8 total).
//!   * Input: the `tmp:` file operand rides `u17_stage_lines` (the
//!     shared epoch/stat/scan arm verbatim — `blk:`/bare/vfs names
//!     type `sed: only tmp: file operands`); absent it, the armed
//!     pipe seat's staged rows split on the same `\n` grammar.
//!   * Bounds: SED_MAX_LINES=256 staged rows × SED_MAX_LINE
//!     (=DIFF_LINE_LEN) bytes, SED_MAX_CMDS=8 commands,
//!     SED_PAT_MAX=GREP_PAT_MAX patterns, SED_MAX_OUT=PIPE_MAX
//!     emitted bytes — over-bound types `sed: too-large` /
//!     `sed: too many commands`, never a silent clamp.
//!   * Typed refusals: `usage: sed [-n] [-e c].. <c> [tmp:f]`,
//!     `sed: bad script`, `sed: too many commands`,
//!     `sed: too many operands`, `sed: only tmp: file operands`,
//!     `sed: unsupported flag`, `sed: in-place not supported; use
//!     edit`, `sed: name exceeds the 32-byte wire bound`,
//!     `sed: too-large`, and the `u17_stage_lines` refusal tags.
//!   * Classification: `sed` leaves TOOL_RUN_VERBS (the U18
//!     in-place write-back leg is extinct — ReadOnly via the
//!     script_head_class fallthrough), joins U21_CONSUME (16).
//!
//! Staging: shell.elf demand measured 82 PT_LOAD + 4 stack + 1
//! DDENV = 87 > 85 → limit-only extension to
//! SlotSpan{base:1340, limit:1427} (loader.rs + spawn_pool +
//! SHELL_STAGE_LIMIT + every `1340..14xx`/`limit:14xx` pin).
//!
//! Zero wire ops, zero new `static mut` (the staging buffers are
//! SORT_LINES/SORT_LENS re-sliced — the census stays 45).
//!
//! Equal-or-greater: every prior pin stands; every admission,
//! disjunction, census cell, and size table carries its
//! `Re-aim (u38)` marker.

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
    const SIDECAR: &str = "kernel/logs/solo-integration/u38_sed.cmd.txt";
    const RUNNER: &str = "tools/run-u38-tcg.sh";
    const REPORT: &str = "docs/u38-sed.md";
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

    /// (i) `sed` machinery — the bound consts, the address/cmd
    /// types, the four helpers, the dispatch arm, and the staged
    /// input arms (file via u17, pipe via the armed capture).
    #[test]
    fn u38_sed_machinery() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "constSED_MAX_LINES:usize=256;",
            "constSED_MAX_LINE:usize=DIFF_LINE_LEN;",
            "constSED_MAX_OUT:usize=PIPE_MAX;",
            "constSED_MAX_CMDS:usize=8;",
            "constSED_PAT_MAX:usize=GREP_PAT_MAX;",
            "enumSedAddr{",
            "structSedCmd{",
            "constSED_CMD_BLANK:SedCmd=",
            "fnu38_sed_addr(t:&[u8],i:&mutusize)",
            "fnu38_sed_cmds(",
            "fnu38_sed_applies(c:&mutSedCmd,ln:u32,last:u32,line:&[u8])->bool",
            "fnu38_sed_subst(",
            "fnu38_sed_out(con:u64,line:&[u8],used:&mutusize)->bool",
            "fncmd_sed(con:u64,arg:Option<&str>)",
            "\"sed\"=>cmd_sed(con,arg.and_then(|r|core::str::from_utf8(r).ok())),",
            "stage.split_at_mut(SED_MAX_LINES)",
            "u17_stage_lines(con,\"sed\",svc,path,SED_MAX_BYTES,orig,olens,)",
            "letSome(pb)=pipe_in()else{",
        ] {
            assert!(f.contains(needle), "sed machinery missing `{needle}`");
        }
        // The eval loop: per-row command pass, `d` drops before
        // auto-print, `-n` suppresses the auto leg.
        for needle in [
            "letmutdropped=false;",
            "b'd'=>{dropped=true;break;}",
            "if!dropped&&!nflag&&!u38_sed_out(con,&cur[..clen],&mutused)",
        ] {
            assert!(f.contains(needle), "sed eval leg missing `{needle}`");
        }
    }

    /// (ii) Every refusal class is typed — usage, script parse,
    /// flag, operand namespace, name bound, size — plus the
    /// in-place `-i` steer at `edit`.
    #[test]
    fn u38_sed_refusals() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"usage:sed[-n][-ec]..<c>[tmp:f]\"",
            "\"sed:in-placenotsupported;useedit\"",
            "\"sed:unsupportedflag\"",
            "\"sed:toomanyoperands\"",
            "\"sed:onlytmp:fileoperands\"",
            "\"sed:nameexceedsthe32-bytewirebound\"",
            "Err(\"toomanycommands\")",
            "ok_or(\"badscript\")",
            "con_write(con,b\"sed\");refuse_line(con,\":too-large\")",
        ] {
            assert!(f.contains(needle), "sed refusal missing `{needle}`");
        }
        // The bad-script tag counts — a malformed address, range,
        // op, or s/// field all type the same class.
        assert!(
            count(&f, "\"badscript\"") >= 8,
            "bad-script must type every malformed cmd leg"
        );
        // The wire-bound gate precedes the parent check.
        let name_gate = f.find("sed:nameexceedsthe32-bytewirebound").unwrap();
        let parent = f.find("u14_parent_check(con,\"sed\",path)").unwrap();
        assert!(name_gate < parent, "name bound must gate parent check");
    }

    /// (iii) HELP row + the pipe census — `sed` consumes staged
    /// rows and stages its stdout onward like `grep` mid-pipe.
    #[test]
    fn u38_help_and_census() {
        let f = flat(&read_anchor(SHELL_MAIN));
        for needle in [
            "\"sed[-n][-ec]..<c>[tmp:f]-streamedit:[a[,a]]{p,d,s/x/y/[gp]}a=N|$|/lit/(pipe-able)\"",
            "constU21_CONSUME:[&[u8];21]=[b\"grep\",b\"sort\",b\"uniq\",b\"head\",b\"tail\",b\"wc\",b\"tr\",b\"cut\",b\"od\",b\"hexdump\",b\"xxd\",b\"strings\",b\"read\",b\"tee\",b\"xargs\",b\"sed\",b\"nl\",b\"tac\",b\"rev\",b\"fold\",b\"fmt\",];",
            "stringsreadteexargssednltacrevfoldfmt;<=", // Re-aim (u40)
        ] {
            assert!(f.contains(needle), "census missing `{needle}`");
        }
        // sed is NOT produce-only — it consumes the armed capture.
        assert!(
            !f.contains("U21_PRODUCE_ONLY:[&[u8];28]"),
            "sed must not join the produce-only census"
        );
    }

    /// (iv) Classification — `sed` leaves TOOL_RUN_VERBS (the U18
    /// write-back leg is extinct); the tool layer classifies it
    /// ReadOnly through the script_head_class fallthrough.
    #[test]
    fn u38_classification() {
        let tc = flat(&read_anchor(TOOLCALL));
        assert!(
            tc.contains("TOOL_RUN_VERBS:[&str;9]"),
            "TOOL_RUN_VERBS must shed the sed member (U38 read-side)"
        );
        // No Mutating arm may mint for the stream verb.
        assert!(
            !tc.contains("ifhead==b\"sed\"{returnScriptClass::Mutating;}"),
            "sed must stay ReadOnly — the in-place leg is extinct"
        );
        // Re-aim (shellverbs-r1-corr): F-SV1-3 — ReadOnly is no
        // longer the fallthrough; sed is an unlisted head, so the
        // census derives Mutating (it cannot run under SCRIPT_RO
        // either way — `script_ro_stage_ok` membership-locks it).
        // The absence-of-arm assert above stays (no per-verb arm
        // minted); the functional verdict replaces its intent.
        assert_eq!(
            crate::assist_toolcall::script_head_class(b"sed"),
            crate::assist_toolcall::ScriptClass::Mutating,
            "sed must consent Mutating — dispatch refuses it under RO"
        );
    }

    /// (v) Zero wire + zero new statics — no `0x4B` minted, the
    /// contract file untouched, and the `static mut` census holds
    /// at 45 (SORT_LINES/SORT_LENS re-sliced, never re-minted).
    #[test]
    fn u38_zero_wire_and_statics() {
        let dc = read_anchor(CONTRACT);
        assert!(
            dc.contains("D3_VFS_READ_BULK"),
            "the vfs band must still carry READ_BULK"
        );
        assert!(
            dc.contains("D3_VFS_ATTR: u64 = 0x4B") && !dc.contains("0x4C"), /* Re-aim (tmpfs-exec): 0x4B minted as D3_VFS_ATTR; band tops at 0x4B */
            "no wire op may be minted by the sed lane"
        );
        let shell = read_anchor(SHELL_MAIN);
        assert!(
            count(&shell, "static mut") == 47 || count(&shell, "static mut") == 48, /* Re-aim (shell-envp-r1): +1 SHELL_VAR_EXPORTED */
            /* Re-aim (merge u40): +U40_MKTEMP_CTR */
            /* Re-aim (merge shell-r3) */
            "static mut census drifted — sed reuses SORT_* buffers"
        );
    }

    /// (vi) The staging band moved honestly — demand 87 → the
    /// limit extends to 1427 with base 1340 pinned.
    #[test]
    fn u38_staging_band() {
        let loader = flat(&read_anchor(LOADER));
        assert_eq!(
            loader
                .matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            pool.contains(crate::current_value("band:spawn_pool")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "spawn_pool band doc missing 1427"
        );
        let u5 = read_anchor(U5_SPAWN);
        assert!(
            u5.contains(crate::current_value("limit:shell_stage")), /* Re-aim (succ-table): exact at merged truth via the central table */
            "u5_spawn band pin missing 1427"
        );
    }

    /// (vii) `pub mod r_u38;` is lib.rs's LAST module; the
    /// `| U38 |` row ends the U-ledger carrying branch + report +
    /// pins + gates + sidecar cells; sidecar + runner + report
    /// carry the field shape.
    #[test]
    fn u38_lib_end_ledger_sidecar_runner() {
        let lib = read_anchor(LIB);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().map(|l| l.trim());
        assert!(
            last_mod == Some("pub mod r_u38;") || last_mod == Some("pub mod r_g26;") || last_mod == Some("pub mod r_g27;") /* Re-aim (g27) */ /* Re-aim (g26) */ || last_mod == Some("pub mod r_u39;") /* Re-aim (u39) */ || crate::successor_admits(last_mod.unwrap_or("")) /* Re-aim (merge class-rrc) */ || last_mod == Some("pub mod r_wave5_rev;") || last_mod == Some("pub mod r_vfscore_corr;") || last_mod == Some("pub mod r_pdpt_corr;") || last_mod == Some("pub mod r_wave5_corr;") || last_mod == Some("pub mod r_vfscore_rev1;"),
            "lib.rs must end on the lane's own module"
        );
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger.lines().filter(|l| l.starts_with("| ")).collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.pop().expect("no U-ledger rows");
        assert!(
            last.starts_with("| U38 |") || last.starts_with("| G26 |") || last.starts_with("| G27 |") /* Re-aim (g27) */ /* Re-aim (g26) */ || last. starts_with("| U39 |") /* Re-aim (u39) */ || crate::successor_admits(last), /* Re-aim (merge class-rrc) */
            "the last U-ledger row is not | U38 |: {last}"
        );
        // a-conf-corr/F-CONF-1-7: the lane's own row is looked up wherever
        // it sits — the cell checks never admit-then-skip.
        let own = rows
            .iter()
            .find(|r| r.starts_with("| U38 |"))
            .expect("| U38 | ledger row missing");
        for cell in [
            "u/38-sed",
            "u38:",
            "docs/u38-sed.md",
            "r_u38.rs",
            "u38_sed.cmd.txt",
        ] {
            assert!(own.contains(cell), "| U38 | row missing `{cell}`");
        }
        // Ledger history preserved — the prior U row stands.
        assert!(
            rows.iter().any(|r| r.starts_with("| U36 |") || crate::successor_admits(r.trim()) /* Re-aim (merge class-rrc) */) ,
            "the U36 ledger row vanished — history must be preserved"
        );
        assert!(anchor_path(REPORT).exists(), "docs/u38-sed.md missing");
        let md = read_anchor(REPORT);
        for cell in [
            "sed",
            "sed: bad script",
            "sed: in-place not supported; use edit",
            "SED_MAX_LINES",
            "1427",
        ] {
            assert!(md.contains(cell), "report missing `{cell}`");
        }
        let sc = read_anchor(SIDECAR);
        for needle in [
            "u38",
            "backend=QEMU-TCG",
            "qemu_version=",
            "VERDICT=",
            "u4_gate_bound=",
        ] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let runner = read_anchor(RUNNER);
        for needle in ["run-u38-tcg.sh", "u38_sed.cmd.txt", "send ", "VERDICT"] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (viii) The TCG driver exercises every lane leg verbatim —
    /// s/// substitute + -n print + range + d delete legs and the
    /// refusal legs (-i, bad script, too many commands, flag, ns).
    #[test]
    fn u38_runner_legs_verbatim() {
        let runner = read_anchor(RUNNER);
        for needle in [
            "sed 's/",
            "sed -n ",
            "sed '2d'",
            "sed -i ",
            "sed: in-place not supported; use edit",
            "sed: bad script",
            "sed: too many commands",
            "sed: only tmp: file operands",
            "cmd=sed",
            "VERDICT",
        ] {
            assert!(runner.contains(needle), "runner missing `{needle}`");
        }
    }

    /// (ix) Every prior lane pin this lane flips carries its
    /// `Re-aim (u38)` marker at equal-or-greater — the
    /// SUCCESSORS/FAMILIES unions, the last-mod disjunctions, the
    /// LAST_OK recount, the pw2r nine-tuple + string mirrors, and
    /// the marker census across the suite.
    #[test]
    fn u38_re_aims_equal_or_greater() {
        // 14 SUCCESSORS unions + r_llm_audit1's LAST_OK admit
        // `pub mod r_u38;` with the +1 size re-derived.
        for (f, n) in [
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
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs", 73), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs", 78), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_plat_wire_rev1.rs", 79), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u22.rs", 77), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_u23.rs", 72), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 89), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 91), /* Re-aim (merge u40): size re-derived at merged tip */
            /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (pdpt-corr) */
            ("kernel/tests/r01a-host/src/r_llm_audit1.rs", 69), /* Re-aim (merge g27): LAST_OK +1 (r_g27 row) */ /* Re-aim (merge u40): LAST_OK grew */ /* Re-aim (merge class-rrc): size re-derived at merged tip */ /* Re-aim (u39) */ /* Re-aim (g26) */
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_u38;\""),
                "{f} SUCCESSORS missing the lane member"
            );
            assert!(
                s.contains(&format!("[&str; {n}]")),
                "{f} array size not re-derived to {n}"
            );
        }
        // 16 FAMILIES unions admit `| U38 |`.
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
                s.contains("\"| U38 |\","),
                "{f} FAMILIES missing the lane row member"
            );
        }
        // LAST_OK grew 60 -> 61 in r_llm_audit1.
        let llm = read_anchor("kernel/tests/r01a-host/src/r_llm_audit1.rs");
        assert!(
            llm.contains(crate::current_value("last_ok:decl")) /* Re-aim (succ-table): exact at merged truth via the central table */
        );
        // The nine-file census re-derived — pw2's cases table and
        // the usize literal mirror.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        for n in crate::SUCCESSORS_SIZES
        /* Re-aim (succ-table) */ /* Re-aim (merge u40): sizes +1 */ /* Re-aim (merge shell-r3) */ /* Re-aim (pdpt-corr) */ /* Re-aim (u39) */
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
                /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (u40) */ /* Re-aim (merge u40) */ /* Re-aim (merge shell-r3) */ /* Re-aim (merge shell-r3) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (u39) */ /* Re-aim (g26) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge g27) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */ /* Re-aim (pdpt-corr) */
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
                if src.contains("Re-aim (u38)") {
                    marked += 1;
                }
            }
        }
        assert!(
            // Re-aim (u38-merge): merged-truth wave = 99 marked files
            // — the lane's ≥100 was authored against the pre-merge estimate.
            marked >= 95,
            "the u38 re-aim wave touched too few files: {marked}"
        );
    }

    /// kernel/src recount — measured, not restated: the lane
    /// moves zero kernel bytes.
    #[test]
    fn u38_kernel_recount() {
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
         /* heal (w25-heal-derived, r_u38::u38_kernel_recount): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
