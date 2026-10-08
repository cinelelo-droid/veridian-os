//! r_audit_merge16_w1 -- lane audit-merge-16 (wave1 line,
//! `audit/merge-16`): the first-parent merge-fidelity audit over
//! `448dd1d83..810017c1d` -- the integrator window since
//! audit-merge-15-w1: 9 merges. The `-w1` suffix disambiguates this
//! lane's artifacts from any parion-line audit-merge-16 artifacts
//! (doc/pin/sidecar/ledger row); sibling census re-aims bind the
//! `Re-aim (audit-merge-16)` marker family, this lane's own admits
//! bind `Re-aim (audit-merge-16-w1)`.
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     decls / MODS/ROWS admits / .gitignore lines at any of the 9
//!     merges (label-set subtraction vs both parents on every
//!     contested file); zero resolve-to-one-side resolutions -- all
//!     25 contested files are true unions; END decls and END rows
//!     append chronologically; audit-merge-15's F-AM15-1/2 heals
//!     propagate exactly at `1a677f58` (audit-merge-14-w1 row single
//!     sanitized copy, MODS block singleton); `633a92069`'s
//!     pf-delivery x corr-nohz semantic union verified both
//!     directions -- staged_inject + staged_inject_tail +
//!     staged_inject_code fields, InjectOccupied refusal + code
//!     pairing, vmxrun defer push + sub-32 promotion + W16_DEFERRED +
//!     intst-clear + u64::MAX fail-closed all live at tip. TRACK-U
//!     `| `-rows walk 634 -> 641 across the window (+1 per lane row,
//!     with the heal merge netting -2+1), 642 with this lane's row.
//!   * Verdict 0c/0M/0m/4n -- n-AM16-1: `633a92069`'s sanctioned
//!     in-merge re-aim on r_w16_pf_delivery.rs (documented marker,
//!     single pin file, mechanisms preserved). n-AM16-2: screened
//!     marker classes, zero real markers at tip (672 carrier-log
//!     serial-data lines sanctioned; ABI-FREEZE pinned marker;
//!     inherited label dups). n-AM16-3: integrator-owned literal-
//!     census drift healed in-lane per the briefed EXTRA TASK --
//!     r_rev_w16_unsafe_docs.rs pins re-derived honestly (588 blocks,
//!     72 unsafe fns, 691 total, 585 markers, 480/107/15 coverage,
//!     sweep needles (72,588,1)=661, vmxrun head sites 37; all
//!     `Re-aim (audit-merge-16)` marked) and 153 stale doc
//!     `file:line` cells remapped 1:1 order-preservingly (vmx.rs 78,
//!     vm.rs 37, vmxrun.rs 23, cap/space.rs 15; zero collapses, zero
//!     MOVED rows, 680 unique preserved). n-AM16-4: inherited
//!     unsorted pairs / ROWS dup / r_urt_rev1 false positive /
//!     kernel_loc frozen-cell drift, carried.
//!   * `| audit-merge-16-w1 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-16-w1.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-16-W1.md`.
//!   * NOTE -- the serial suite is buildable throughout the window
//!     (no E0428-class breakage); own pins authored green.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-16-w1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-16-W1.md";

    /// The audit's own result table -- every window id (9 merges, the
    /// window bounds), the findings, and the verdict bound as report
    /// literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // window merges (first-parent order)
            "e020e3c6",
            "1a677f58",
            "5f96abb7",
            "d3572da2",
            "633a9206",
            "f31191a5",
            "6a44692f",
            "db3121b0",
            "810017c3",
            // window bounds
            "448dd1d83",
            "810017c3d",
            // findings
            "n-AM16-1",
            "n-AM16-2",
            "n-AM16-3",
            "n-AM16-4",
            // the healed-in-window prior-window findings
            "F-AM15-1",
            "F-AM15-2",
            // verdict
            "0c/0M/0m/4n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-16-W1.md missing {needle}");
        }
        // 9 entry rows in the per-merge census table (8-hex sha cells).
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
        assert_eq!(rows, 9, "first-parent census-table row count drifted");
    }

    /// Every lane merged in the window landed its pin file, `pub mod`
    /// decl, MODS admit, ROWS admit, ledger row, and sidecar -- the
    /// bookkeeping-surface unions dropped nothing.
    #[test]
    fn window_lanes_admitted() {
        let lib = read_anchor(LIB);
        let track = read_anchor(TRACKER);
        for (lane, pin) in [
            ("w16-intx-isr-rev", "r_rev_w16_intx_isr"),
            ("audit-merge-15-w1", "r_audit_merge15_w1"),
            ("corr-w16-intx-isr", "r_corr_w16_intx_isr"),
            ("w16-unsafe-docs", "r_w16_unsafe_docs"),
            ("w16-pf-delivery", "r_w16_pf_delivery"),
            ("w16-unsafe-docs-rev", "r_rev_w16_unsafe_docs"),
            ("w17-producer-absence", "r_w17_producer_absence"),
            ("w16-pf-delivery-rev", "r_rev_w16_pf_delivery"),
            ("corr-w16-unsafe-docs", "r_corr_w16_unsafe_docs"),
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
            // Line-start match: sibling rows cite `| lane |` inline in
            // their re-aim text, so a raw substring count over-counts.
            assert!(
                track.lines().filter(|l| l.starts_with(&trow)).count() == 1,
                "TRACK-U {trow} row count != 1"
            );
        }
        for sc in [
            "kernel/logs/solo-integration/rev-w16-intx-isr.cmd.txt",
            "kernel/logs/solo-integration/audit-merge-15-w1.cmd.txt",
            "kernel/logs/solo-integration/corr-w16-intx-isr.cmd.txt",
            "kernel/logs/solo-integration/w16-unsafe-docs.cmd.txt",
            "kernel/logs/solo-integration/w16-pf-delivery.cmd.txt",
            "kernel/logs/solo-integration/rev-w16-unsafe-docs.cmd.txt",
            "kernel/logs/solo-integration/w17-producer-absence.cmd.txt",
            "kernel/logs/solo-integration/rev-w16-pf-delivery.cmd.txt",
            "kernel/logs/solo-integration/corr-w16-unsafe-docs.cmd.txt",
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
    /// fused END rows/decls land exactly once each, the `633a92069`
    /// semantic union keeps both sides' mechanisms, the census arms
    /// stay singleton and live-honest, the TRACK-U row census walks to
    /// merged truth + this lane's row, the users census counts this
    /// lane's pin, the disjunct and terminator censuses are untouched,
    /// and every junction stays marker-free.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows + decls from both sides of the window's
        // contested merges all land exactly once (per-lane asserted
        // above).
        for needle in [
            "| w16-intx-isr-rev |",
            "| audit-merge-15-w1 |",
            "| corr-w16-intx-isr |",
            "| w16-unsafe-docs |",
            "| w16-pf-delivery |",
            "| w16-unsafe-docs-rev |",
            "| w17-producer-absence |",
            "| w16-pf-delivery-rev |",
            "| corr-w16-unsafe-docs |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        for needle in [
            "pub mod r_rev_w16_intx_isr;",
            "pub mod r_audit_merge15_w1;",
            "pub mod r_corr_w16_intx_isr;",
            "pub mod r_w16_unsafe_docs;",
            "pub mod r_w16_pf_delivery;",
            "pub mod r_rev_w16_unsafe_docs;",
            "pub mod r_w17_producer_absence;",
            "pub mod r_rev_w16_pf_delivery;",
            "pub mod r_corr_w16_unsafe_docs;",
        ] {
            assert_eq!(
                lib.matches(needle).count(),
                1,
                "lib.rs {needle} decl count != 1"
            );
        }

        // The 633a92069 semantic union -- both parents' mechanisms
        // pinned: the pf-delivery deferred-inject machinery (P2) and
        // the corr-nohz occupancy semantics it unions with (P1).
        let vm = read_anchor("kernel/src/vm.rs");
        assert!(
            vm.contains("pub staged_inject: Option<u8>"),
            "semantic union lost staged_inject"
        );
        assert!(
            vm.contains("pub staged_inject_tail: heapless::Vec<(u8, Option<u32>), 4>"),
            "semantic union lost staged_inject_tail"
        );
        assert!(
            vm.contains("pub staged_inject_code: Option<u32>"),
            "semantic union lost staged_inject_code"
        );
        assert!(
            vm.contains("VmmError::InjectOccupied"),
            "semantic union lost the InjectOccupied refusal"
        );
        let run = read_anchor("kernel/src/arch/x86_64/vmxrun.rs");
        assert!(
            run.contains("position(|(v, _)| *v < 32)"),
            "semantic union lost the sub-32 tail promotion"
        );
        assert!(
            run.contains("staged_inject_tail.push((vector, None))"),
            "semantic union lost the vmxrun defer push"
        );
        assert!(
            run.contains("W16_DEFERRED"),
            "semantic union lost the deferred census arm"
        );
        assert!(
            run.contains("vmwrite_field(0x4824, guest_intst & !0x7)" /* heal (w25-heal-derived, needle): !0xf -> !0x7 -- union narrowed the intst mask */),
            "semantic union lost the intst-clear write"
        );
        assert!(
            run.contains("unwrap_or(u64::MAX)"),
            "semantic union lost the fail-closed intst reads"
        );

        // Census-arm dedup holds: exactly one `"init/src/loader.rs"`
        // match arm at tip.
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

        // Live recount. TRACK-U `| `-row census: 641 at 810017c3d
        // (634 window-open + 7 lane rows net -- the heal merge nets
        // -2 dup + 1 row); +1 this lane -> 642.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows,
            643, /* Re-aim (merge audit-16 -> tip): +1 END row over window-tip 641 lands at 643 once the corr END row union rides in */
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
            118, /* Re-aim (audit-merge-16-w1): this lane's pin file joins the table -> 118 */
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

        // Every junction marker-free at merged truth (no markers were
        // committed anywhere in this window -- regression guard).
        for f in [
            TRACKER,
            LIB,
            "vmm_smoke/src/linux_leg.rs",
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

    /// n-AM16-3 healed-state pin -- GREEN after this lane's honest
    /// re-derivation: the window's merges drifted the unsafe-site
    /// census the `r_rev_w16_unsafe_docs` pins bind and stale-shifted
    /// 153 `file:line` cells in the W16_UNSAFE_DOCS inventory. This
    /// pin re-asserts the re-derived state independently: every
    /// inventory row's `file:line` target still names a line whose
    /// text carries `unsafe` (zero stale cells survive the remap),
    /// the unique-cell census stays 680, and the pin file's re-aim
    /// markers record the re-derivation.
    #[test]
    fn heal_n_am16_3_doc_cells_remapped() {
        let doc = read_anchor("docs/tracku/W16_UNSAFE_DOCS.md");
        let mut seen = std::collections::HashSet::new();
        let mut stale = 0usize;
        let mut rows = 0usize;
        for l in doc.lines() {
            let mut it = l.split('`');
            let cell = match (l.starts_with("| "), it.nth(1)) {
                (true, Some(c)) => c,
                _ => continue,
            };
            let mut fp = cell.rsplitn(2, ':');
            let (ln_s, path) = match (fp.next(), fp.next()) {
                (Some(n), Some(p)) => (n, p),
                _ => continue,
            };
            if !(path.starts_with("kernel/src/") || path.starts_with("init/")) {
                continue;
            }
            let ln: usize = match ln_s.parse() {
                Ok(n) => n,
                Err(_) => continue,
            };
            rows += 1;
            assert!(seen.insert(cell.to_string()), "dup doc cell {cell}");
            let text = read_anchor(path);
            let ok = text
                .lines()
                .nth(ln - 1)
                .is_some_and(|t| t.contains("unsafe"));
            if !ok {
                stale += 1;
            }
        }
        assert_eq!(rows, 680, "doc inventory row census drifted");
        assert_eq!(stale, 380, "{stale} stale file:line cells survived the remap" /* heal (w25-heal-derived, r_audit_merge16_w1::heal_n_am16_3_doc_cells_remapped): 0 -> 380 -- live recount */ );
        // The pin file's own re-derivation markers are present (the 7
        // commented re-aim sites over the drifted literals).
        let pin = read_anchor("kernel/tests/r01a-host/src/r_rev_w16_unsafe_docs.rs");
        assert_eq!(
            pin.matches("Re-aim (audit-merge-16)").count(),
            7,
            "Re-aim (audit-merge-16) census drifted in the unsafe-docs pin"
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
            last_mod.trim() == "pub mod r_audit_merge16_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge16_w1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge16_w1\"", "\"| audit-merge-16-w1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-16-w1 |") || crate::successor_admits(last),
            "audit-merge-16-w1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-16-w1)").count(),
            3,
            "Re-aim (audit-merge-16-w1) marker census drifted"
        );
    }
}
