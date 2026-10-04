//! r_audit_merge20 -- lane audit-merge-20 (`audit/merge-20`): the
//! first-parent merge-fidelity audit over `013e2f52d..e1ea4a785` --
//! the integrator window since audit-merge-19's coverage tip: 8
//! merges + 3 non-merge first-parent commits (rev lane head
//! `e60751a5f`, gated merge-bake `50da743d9`, integrator heal
//! `e40ae808f`). The window's distinguishing shape: `4c61ded75`
//! (the rev/w18-syscall-census self-fusion landing) re-chains the
//! window-start segment `e742c2b14` + `013e2f52d` into second-parent
//! ancestry (n-AM19-4 class recurrence). This lane's own admits bind
//! `Re-aim (audit-merge-20)` and its heals bind `heal (audit-20)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     MODS/ROWS admits / .gitignore negations at any of the 8 merges
//!     (label-set subtraction vs both parents on all 27 contested-file
//!     instances); every contested resolution a true union
//!     (resolve-to-one-side census zero everywhere); all side-only
//!     resolutions byte-identical; zero surplus lines; zero committed
//!     conflict markers at any merge and at tip -- second consecutive
//!     fully marker-free window. END decls and END rows append
//!     chronologically; the `54bb5e0fd` semantic union keeps the
//!     corr-deep-audit sites AND the w19 reset machinery live, the
//!     `6298e8648` + `6d26ad891` linux_leg unions keep the w18 census
//!     + w17r machinery + W19Walk all live. TRACK-U `| `-rows walk
//!     663 -> 671 across the window (+8 lane rows), 672 with this
//!     lane's row.
//!   * Verdict 0c/0M/3m/3n -- m-AM20-1: union duplicate emission at
//!     `435b32a2d` (a second `pub mod r_w18_syscall_census;` emitted
//!     beside the heal-marked copy; P2's decl deletion un-honored --
//!     E0428 until `6298e8648` adopted the corr lane's dedup).
//!     m-AM20-2: union stray emission at `54bb5e0fd` + resurrection at
//!     `6298e8648` (`pub mod r_rev_w17_userspace_bind;` lane-context
//!     copy re-emitted at the END junction, corr dedup dropped again;
//!     E0428 until integrator heal `e40ae808f`). m-AM20-3:
//!     `50da743d9`'s S13 merge-w19-vm-reset-op record mis-attributes
//!     the `body SYS_IRQ_CONTROL` drift to "the union's VmmError
//!     additions" -- the true delta is the lane's serial_println!
//!     reflow adopted byte-identical; the regenerated manifest data
//!     re-derives honest. n-AM20-1: END-decl template drops recurred
//!     (11 comment/blank lines across 4 merges on 6 decl blocks),
//!     healed in-lane (`heal (audit-20)` x6 marked). n-AM20-2:
//!     integrator-owned census drift (`heal (audit-19)` 7->6 via the
//!     rev lane's re-mark; rows 663->671, users 120->121).
//!     n-AM20-3: self-fusion re-chaining topology, content-preserving.
//!   * `| audit-merge-20 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-20.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-20.md`.
//!   * NOTE -- the serial suite was NOT buildable on part of the
//!     window's integration line: the union's duplicate END-decl
//!     emissions held E0428 on tips `435b32a2d..e40ae808f` (the w18
//!     dup closed at `6298e8648`, the ubind stray at `e40ae808f`).
//!     Own pins authored green at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-20.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-20.md";

    /// The audit's own result table -- every window id (8 merges,
    /// the window bound, the rev lane head, the merge-bake, the
    /// integrator heal, the seven merged lane heads), the findings,
    /// and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent landing order)
            "4c61ded7",
            "435b32a2",
            "54bb5e0f",
            "6298e864",
            "6d26ad89",
            "0a0d381f",
            "26dd4ef9",
            "e1ea4a78",
            // window bound + non-merge first-parent commits
            "013e2f52",
            "e60751a5",
            "50da743d",
            "e40ae808",
            // merged lane heads
            "edf9de92",
            "13b421ac",
            "63482119",
            "61aa6405",
            "fb8716aa",
            "402e921f",
            "eddbd013",
            // findings
            "m-AM20-1",
            "m-AM20-2",
            "m-AM20-3",
            "n-AM20-1",
            "n-AM20-2",
            "n-AM20-3",
            // verdict
            "0c/0M/3m/3n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-20.md missing {needle}");
        }
        // 8 entry rows in the per-merge census table (8-hex sha cells).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| "))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim();
                    c.len() == 8 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 8, "first-parent census-table row count drifted");
    }

    /// Every lane landed in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing. (The rev lanes
    /// admit under the `*-rev` ledger labels.)
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w18-syscall-census-rev", "r_rev_w18_syscall_census"),
            ("audit-merge-19", "r_audit_merge19"),
            ("w19-vm-reset-op", "r_w19_vm_reset_op"),
            ("corr-w18-syscall-census", "r_corr_w18_syscall_census"),
            ("w19-reset-trampoline", "r_w19_reset_trampoline"),
            ("w19-vm-reset-op-rev", "r_rev_w19_vm_reset_op"),
            ("w19-reset-trampoline-rev", "r_rev_w19_reset_trampoline"),
            ("corr-w19-vm-reset-op", "r_corr_w19_vm_reset_op"),
        ] {
            let path = format!("{SRC}/{pin}.rs");
            let _ = read_anchor(&path);
            let decl = format!("pub mod {pin};");
            assert!(lib.contains(&decl), "lib.rs missing {decl}");
            let admit = format!("\"{pin}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let row = format!("\"| {lane} |\"");
            assert!(lib.contains(&row), "ROWS missing {row}");
            let trow = format!("| {lane} |");
            // Line-start match: sibling rows cite the label inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/rev-w18-syscall-census.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-19.cmd.txt",
            "kernel/logs/solo-integration/w19-vm-reset-op.cmd.txt",
            "kernel/logs/solo-integration/corr-w18-syscall-census.cmd.txt",
            "kernel/logs/solo-integration/w19-reset-trampoline.cmd.txt",
            "kernel/logs/solo-integration/rev-w19-vm-reset-op.cmd.txt",
            "kernel/logs/solo-integration/rev-w19-reset-trampoline.cmd.txt",
            "kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt",
        ] {
            // Sidecar header format varies by era (`TIMESTAMP:` keyed,
            // `TIMESTAMP ` aligned, or `#`-comment gates); the universal
            // invariant is an abi-freeze gate record.
            assert!(
                read_anchor(sc).contains("abi-freeze"),
                "{sc} missing abi-freeze gate evidence"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order,
    /// every semantic union keeps all named mechanisms live, the
    /// window's .gitignore negations are singletons, the census arms
    /// stay singleton and live-honest, the TRACK-U row census walks to
    /// tip + this lane's row, the users census counts this lane's pin,
    /// the disjunct and terminator censuses are untouched, and every
    /// junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the
        // window's contested merges all land exactly once (per-lane
        // asserted above).
        for needle in [
            "| w18-syscall-census-rev |",
            "| audit-merge-19 |",
            "| w19-vm-reset-op |",
            "| corr-w18-syscall-census |",
            "| w19-reset-trampoline |",
            "| w19-vm-reset-op-rev |",
            "| w19-reset-trampoline-rev |",
            "| corr-w19-vm-reset-op |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once and in
        // merge order at tip (the window's two duplicate emissions all
        // healed in-window -- singleton census restored).
        let decls = [
            "pub mod r_rev_w18_syscall_census;",
            "pub mod r_audit_merge19;",
            "pub mod r_w19_vm_reset_op;",
            "pub mod r_corr_w18_syscall_census;",
            "pub mod r_w19_reset_trampoline;",
            "pub mod r_rev_w19_vm_reset_op;",
            "pub mod r_rev_w19_reset_trampoline;",
            "pub mod r_corr_w19_vm_reset_op;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(lib.matches(d).count(), 1, "lib.rs {d} decl count != 1");
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // The decl lines the window's unions duplicated are singleton
        // at tip -- the in-window heals hold.
        assert_eq!(
            lib.matches("pub mod r_w18_syscall_census;").count(),
            1,
            "w18 decl dup regressed (m-AM20-1)"
        );
        assert_eq!(
            lib.matches("pub mod r_rev_w17_userspace_bind;").count(),
            1,
            "ubind stray regressed (m-AM20-2)"
        );

        // The 54bb5e0fd semantic union -- the corr-deep-audit sites AND
        // the w19 reset machinery both live at tip: vmxrun rotate /
        // insert-front / drop-census + reset_entry_surface; vm.rs
        // demote-ordinal + reset_delivery_epoch/boot_generation.
        let vmx = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(
            vmx.contains("// rotate; a <32 head keeps class priority"),
            "union lost the rotate block"
        );
        assert_eq!(
            vmx.matches("insert(0,").count(),
            4,
            "vmxrun requeue insert-front census drifted"
        );
        assert_eq!(
            vmx.matches("drop vec=").count(),
            7,
            "vmxrun aggregate drop-census print census drifted"
        );
        assert!(
            vmx.contains("pub(crate) fn reset_entry_surface"),
            "union lost the VMX entry-surface clear"
        );
        let vm = read_anchor("kernel/src/vm.rs");
        assert_eq!(
            vm.matches("insert(0, demoted)").count(),
            2,
            "vm.rs demote-ordinal arm census drifted"
        );
        for n in ["reset_delivery_epoch", "boot_generation", "VmResetCensus"] {
            assert!(vm.contains(n), "union lost vm.rs {n}");
        }

        // linux_leg unions at 54bb5e0fd + 6298e8648 + 6d26ad891: the
        // w18 census (corr-healed), the w17r drain + commit machinery
        // (incl. the corr-w19 defer bound), and the W19Walk trampoline
        // machinery all coexist at tip.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "struct W18Census",
            "fn w18_frame_sample",
            "const W17R_DRAIN_EXITS: u64 = 8",
            "const W17R_MAX_RESETS: u64 = 2",
            "const W17R_MAX_RESET_DEFERS: u64 = 64",
            "let mut w17r_refused",
            "let mut w17r_pending",
            "let mut w17r_commit",
            "w17r_defer < W17R_MAX_RESET_DEFERS",
            "fn w19_walk(",
            "enum W19Walk",
            "fn w19_walk3(",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }

        // The fused dispatch at the merge-bake: the SYS_VM_RESET arm
        // adjoined and the SYS_IRQ_CONTROL serial_println! reflowed
        // single-line -- the true (recorded-data) fused delta.
        let dispatch = read_anchor("kernel/src/syscall/mod.rs");
        assert!(
            dispatch.contains("abi::SYS_VM_RESET =>"),
            "fused dispatch missing the SYS_VM_RESET arm"
        );
        assert!(
            dispatch.contains("crate::serial_println!(\"[SYSCALL] SYS_IRQ_CONTROL: {:?}\", err);"),
            "fused IRQ_CONTROL arm lost the single-line print"
        );

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once (the two lanes claiming none add none).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/rev-w18-syscall-census/**/*.log",
            "!kernel/logs/w19-vm-reset-op/**/*.log",
            "!kernel/logs/corr-w18-syscall-census/**/*.log",
            "!kernel/logs/w19-reset-trampoline/**/*.log",
            "!kernel/logs/rev-w19-vm-reset-op/**/*.log",
            "!kernel/logs/rev-w19-reset-trampoline/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // The loader census arm is live-honest at tip (== wc -l).
        let loader = read_anchor("init/src/loader.rs");
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "expected_count arm diverged from live loader recount"
        );

        // Live recount. TRACK-U `| `-row census: 663 at 013e2f52d ->
        // 671 at window tip (+8 lane rows); this lane's own END row
        // lands +1 -> 672.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 672, /* Re-aim (audit-merge-20): tip 671 + this lane's END row */
            "TRACK-U |-row census drifted"
        );

        // init/src total: live recount over the census file set --
        // unchanged by this lane (zero init bytes).
        let init_files = [
            "init/src/loader.rs",
            "init/src/loader/claim_span.rs",
            "init/src/main.rs",
            "init/src/pm_delegation.rs",
            "init/src/runtime.rs",
            "init/src/tar.rs",
        ];
        let total: usize = init_files
            .iter()
            .map(|f| read_anchor(f).lines().count())
            .sum();
        assert_eq!(total, 7_060, "init/src live LoC recount drifted");

        // Central-table users census: this lane's pin file reads
        // expected_count machinery -> joins the table.
        let src_root = repo_root().join(SRC);
        let mut stack = vec![src_root];
        let mut users = 0usize;
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                let name = p.file_name().unwrap().to_string_lossy();
                if !(name.starts_with("r_") && name.ends_with(".rs")) {
                    continue;
                }
                let text = std::fs::read_to_string(&p).expect("rs unreadable");
                if text.contains("current_value")
                    || text.contains("expected_count")
                    || text.contains("expected_str_len")
                    || text.contains("SUCCESSORS_SIZES")
                {
                    users += 1;
                }
            }
        }
        assert_eq!(
            users,
            122, /* Re-aim (audit-merge-20): tip 121 + this lane's pin joins the table */
            "central-table user census drifted"
        );

        // Disjunct census untouched -- this lane adds no `||` disjuncts.
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 38"), "disjunct census drifted");

        // The fn_body terminator census -- untouched by this lane.
        let ev = read_anchor("kernel/tests/r01a-host/src/r_evid1.rs");
        assert!(
            ev.contains("assert_eq!(files, 59"),
            "terminator census drifted"
        );

        // Every junction marker-free at merged truth and at tip --
        // second consecutive fully clean sweep; no base-marker orphans
        // committed at 6298e8648.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
            "kernel/src/vm.rs",
            "kernel/src/syscall/mod.rs",
            "init/src/loader.rs",
        ] {
            let t = read_anchor(f);
            for marker in ["<<<<<<< ", ">>>>>>> ", "||||||| ", "======="] {
                assert!(
                    !t.lines().any(|l| l.starts_with(marker)),
                    "conflict marker residual in {f}"
                );
            }
        }
        // Re-aim (integrator): the manifest-pinned ABI-FREEZE ledger
        // row survives the audit-30 residual-marker heal as an honest
        // one-cell row (the `||||||| ee1cbf3a` diff3 residue is gone
        // by design -- defect_am30_2); still the sanctioned exception.
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi.contains("| ee1cbf3a |"),
            "ABI-FREEZE pinned marker missing"
        );
    }

    /// n-AM20-1 healed-state pin -- GREEN after this lane's heals:
    /// four END-admit merges (4c61ded75, 54bb5e0fd, 6d26ad891,
    /// e1ea4a785) union-dropped eleven `//`-comment/blank lines across
    /// six decl blocks -- the `Decl at END`/`this lane's END decl */`
    /// template pair on r_corr_deep_audit, r_audit_merge19, and
    /// r_corr_w19_vm_reset_op, the shorter opener on
    /// r_w19_reset_trampoline, the `// sidecar` line on
    /// r_corr_w19_vm_reset_op, and three blank separators. All
    /// restored verbatim at their parent positions; six decl-line
    /// `heal (audit-20)` marks.
    #[test]
    fn heal_n_am20_1_decl_templates_restored() {
        let lib = read_anchor(LIB);
        for needle in [
            // r_corr_deep_audit block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-deep-audit):\n// this lane's END decl */\npub mod r_corr_deep_audit; /* heal (audit-20)",
            // r_audit_merge19 block (pair + mark)
            "// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (audit-merge-19):\n// this lane's END decl */\npub mod r_audit_merge19; /* heal (audit-20)",
            // r_corr_w19_vm_reset_op block (sidecar + pair + mark)
            "// file kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs;\n// sidecar\n// kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt.\n// Decl at END -- every prior END-reaching reader carries the\n// successor_admits hatch. /* Re-aim (corr-w19-vm-reset-op):\n// this lane's END decl */\npub mod r_corr_w19_vm_reset_op; /* heal (audit-20)",
            // r_w19_reset_trampoline block (opener restored)
            "// Decl at END -- the successor_admits hatch. /* Re-aim\n// (w19-reset-trampoline): this lane's END decl */\npub mod r_w19_reset_trampoline; /* heal (audit-20)",
            // blank separators restored
            "pub mod r_w18_syscall_census; /* heal (rev-w19-vm-reset-op): duplicate END decl unioned at 435b32a2d -- comment pair rejoined, surplus decl removed */ /* heal (audit-20): separator union-dropped at 4c61ded75 */\n\n// `r_corr_deep_audit`",
            "pub mod r_rev_w18_syscall_census; /* heal (audit-20): separator union-dropped at 54bb5e0fd */\n\n// `r_audit_merge19`",
            "E0428 broke the host suite at the 6298e8648.. tips. */\n\n// w19-vm-reset-op -- SYS_VM_RESET",
        ] {
            assert!(lib.contains(needle), "n-AM20-1 heal missing: {needle}");
        }
        assert_eq!(
            lib.matches("heal (audit-20)").count(),
            6,
            "heal (audit-20) mark census drifted"
        );
    }

    /// m-AM20-1/m-AM20-2 + heal-honesty pin -- the window's duplicate
    /// decl emissions are closed at tip (singleton census above) and
    /// the integrator heal's claimed death pattern re-derives live:
    /// `e40ae808f`'s pair is a lib.rs-only diff, and the audit-19
    /// heal-mark census sits at 6 (the rev-w19-vm-reset-op re-mark on
    /// the w18 decl re-attributed one -- integrator-owned drift,
    /// classified n-AM20-2).
    #[test]
    fn heals_and_dedup_honest() {
        use std::process::Command;
        let lib = read_anchor(LIB);
        // The re-marked decl carries the rev lane's heal text.
        assert!(
            lib.contains(
                "pub mod r_w18_syscall_census; /* heal (rev-w19-vm-reset-op): duplicate END decl unioned at 435b32a2d"
            ),
            "w18 decl re-mark missing"
        );
        // The stray-removal notes are honest committed history.
        assert!(
            lib.contains(
                "heal (rev-w19-vm-reset-op): duplicate `r_rev_w17_userspace_bind` END decl removed"
            ),
            "ubind stray heal note missing"
        );
        assert!(
            lib.contains("heal (rev-w19-reset-trampoline): duplicate bare decl"),
            "rev-w19-rt dedup note missing"
        );
        // audit-19 mark census: 7 authored -> 6 at tip (one re-marked
        // by the rev lane -- the w18 decl above). Asserted at its
        // live value; integrator-owned drift classified n-AM20-2.
        assert_eq!(
            lib.matches("heal (audit-19)").count(),
            6,
            "heal (audit-19) mark census drifted"
        );
        // The integrator heal e40ae808f is a lib.rs-only pair.
        let root = repo_root();
        let pair = Command::new("git")
            .args(["diff", "--name-only", "e40ae808f^1", "e40ae808f"])
            .current_dir(&root)
            .output()
            .expect("git diff failed");
        let names = String::from_utf8_lossy(&pair.stdout);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(
            files,
            vec!["kernel/tests/r01a-host/src/lib.rs"],
            "e40ae808f pair file census drifted: {names}"
        );
    }

    /// m-AM20-3 merge-bake pin -- the `50da743d9` gated `--amend`
    /// manifest regen is byte-honest (the committed body shas +
    /// census rows re-derive at the fused text and stay live at tip)
    /// while its S13 mechanism prose is the flagged defect. The
    /// record row stays verbatim (committed amendment rows are
    /// immutable under the gate).
    #[test]
    fn merge_bake_record_honest() {
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        for n in [
            "arm SYS_VM_RESET",
            "body SYS_IRQ_CONTROL sha256:14ca72e3151ad241",
            "body SYS_VM_RESET sha256:44fdbcfe1d58597f",
            "arms = 92",
            "members = 94",
            "match-sites = 1",
        ] {
            assert!(manifest.contains(n), "manifest missing {n}");
        }
        let abi = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        assert!(
            abi.contains("merge-w19-vm-reset-op"),
            "S13 merge record row missing"
        );
        // The mis-attributed mechanism claim, verbatim, for the record.
        assert!(
            abi.contains("the union's `VmmError` additions (`VmBusy`, `VmGenerationExhausted`) land inside the extracted IRQ_CONTROL arm-body region"),
            "S13 mechanism prose drifted"
        );
    }

    /// Lane bookkeeping: own mod at lib.rs END, successor_admits MODS
    /// and ROWS members present, ledger row at END, sidecar with gate
    /// tails, own re-aim markers at the three lib.rs edit sites.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge20;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge20 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge20\"", "\"| audit-merge-20 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge19 and
        // r_audit_pmint; ROWS between the audit-merge-19 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge19\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge20\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-19 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-20 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-20 |") || crate::successor_admits(last),
            "audit-merge-20 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-20)").count(),
            3,
            "Re-aim (audit-merge-20) marker census drifted"
        );
    }
}
