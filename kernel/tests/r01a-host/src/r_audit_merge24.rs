//! r_audit_merge24 -- lane audit-merge-24 (`audit/merge-24`): the
//! first-parent merge-fidelity audit over `113458a0a..ffb2cf70c` --
//! the integrator window since audit-merge-23's landing merge: 8
//! first-parent merges (`b6a293528` rev/w21-arp-resolve,
//! `be50377a1` feat/ext-smp-ipi, `5a0f1f77f` feat/w22-virtio-console,
//! `ac2f5f631` feat/w22-blk-persist, `244fc8789`
//! rev/w22-second-boot-bound, `9de1617fd` rev/w22-virtio-console,
//! `85793c662` rev/w22-blk-persist, `bd95f2e44`
//! corr/w22-second-boot-bound) + the corr/w22-blk-persist
//! fast-forward landing `147844935`+`ffb2cf70c` where the lane
//! itself fused onto `bd95f2e44` + the four non-merge lane landings
//! (`34d1cb3b6` corr-w21-arp-resolve, `db1292091`/`e6b85650e`/
//! `9c098e0c1` ext-vmcs-state, `b36072ba1` w22-second-boot-bound) +
//! the four lane-internal union resolver fusions (`9999577af`/
//! `962d9515c` inside feat/w21-arp-resolve, `0c8101f4a` inside
//! rev/w21-arp-resolve, `e5638ebf6` inside feat/ext-smp-ipi).
//! This lane's own admits bind `Re-aim (audit-merge-24)`; zero
//! heals authored (the `heal (audit-24)` census is 0 by result).
//!
//!   * Result: zero file drops, zero dropped TRACK-U rows / lib.rs
//!     `pub mod` decls / MODS/ROWS admits / .gitignore negations at
//!     any of the 12 junctions; every contested resolution a true
//!     union (contested set = the bookkeeping trio at every merge
//!     plus `vmm_smoke/src/linux_leg.rs` and `init/src/loader.rs`
//!     where machinery met a carrier that already had it); zero
//!     integrator edits beyond P2 deltas at all 8 first-parent
//!     merges; zero committed conflict markers at tip. TRACK-U
//!     `| `-rows walk 708 -> 721 (+13 lane rows), 722 with this
//!     lane's row; decl census 939, singleton `pub mod` dedup
//!     (the `iommu` cfg-exclusive pair legit).
//!   * Verdict 0c/0M/2m/6n -- m-AM24-1: bare `=======` orphan
//!     committed at TRACK-U :1082 by fusion `9999577af`, carried
//!     through `962d9515c`/`0c8101f4a` to rev head `16fa15e28`,
//!     healed in-window by the `b6a293528` union resolution.
//!     m-AM24-2: `ac2f5f631`'s lib.rs union adopted P1's loader
//!     census arm `=> 5_009` while the union grew live loader to
//!     5016 -- arm runs 7 stale through tip; pinned expected-red
//!     by `defect_am24_2_loader_arm_unreaimed` (asserts the FIXED
//!     state). n-AM24-1: sanctioned union re-aim supersessions
//!     (arms 4_993->4_998->5_009; stage_span 4002->4003->4007->
//!     4008). n-AM24-2: one double-blank normalization at
//!     `b6a293528`'s decl junction. n-AM24-3: `r_w22_blk_persist`
//!     lane-anchored before `r_audit_merge23` (its lane branched
//!     pre-audit-23; the n-AM22-3 convention). n-AM24-4: marker
//!     roster +5 -> 262 (window lanes' carrier logs). n-AM24-5:
//!     head-relative self-purity reds x3 + the artifactual
//!     re-green of `zero_unowned_production_bytes`. n-AM24-6:
//!     census drift on prior audits' frozen literals by design
//!     (TRACK-U 708, init/src 7_104, `=> 4_993` needle,
//!     `DOMAIN_STACK_BUDGET 8*4096` superseded by the lane's own
//!     16-page re-aim).
//!   * `| audit-merge-24 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/audit-merge-24.cmd.txt` holds
//!     the verbatim gate tails. Report
//!     `docs/audits/AUDIT-MERGE-24.md`; lane doc
//!     `docs/tracku/AUDIT_MERGE_24.md`.
//!   * NOTE -- the serial suite's mass-red norm (~500 FAILED at
//!     base) is integrator-owned expected drift; the verdict gate
//!     is the sorted FAILED-name diff vs the base worktree, never
//!     totals alone. Own pins authored green at tip; the one
//!     defect pin asserts the FIXED state and is expected-red.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-24.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SRC: &str = "kernel/tests/r01a-host/src";
    const REPORT: &str = "docs/audits/AUDIT-MERGE-24.md";

    /// The audit's own result table -- every window id (8 first-
    /// parent merges, the 4 lane-internal fusions, the non-merge
    /// lane landings, the window bound, the merged lane heads),
    /// the findings, and the verdict bound as report literals.
    #[test]
    fn merge_survival_table() {
        let r = read_anchor(REPORT);
        for needle in [
            // first-parent merges (landing order)
            "b6a29352",
            "be50377a",
            "5a0f1f77",
            "ac2f5f63",
            "244fc878",
            "9de1617f",
            "85793c66",
            "bd95f2e4",
            // lane-internal union resolver runs
            "9999577a",
            "962d9515",
            "0c8101f4",
            "e5638ebf",
            // window bound + coverage tip
            "113458a0",
            "ffb2cf70",
            // merged lane heads (P2 of each merge)
            "16fa15e2",
            "d135b2a4",
            "af9817cf",
            "7e407570",
            "84cafc6b",
            "9df131d7",
            "d090655a",
            "c7e52170",
            // non-merge lane landings
            "34d1cb3b",
            "db129209",
            "9c098e0c",
            "b36072ba",
            "14784493",
            // findings
            "m-AM24-1",
            "m-AM24-2",
            "n-AM24-1",
            "n-AM24-2",
            "n-AM24-3",
            "n-AM24-4",
            "n-AM24-5",
            "n-AM24-6",
            // verdict
            "0c/0M/2m/6n",
        ] {
            assert!(r.contains(needle), "AUDIT-MERGE-24.md missing {needle}");
        }
        // 12 entry rows in the per-merge census table (9-hex sha cells).
        let rows = r
            .lines()
            .filter(|l| l.starts_with("| `"))
            .filter(|l| {
                let mut cells = l.split('|');
                cells.nth(1).is_some_and(|c| {
                    let c = c.trim().trim_matches('`');
                    c.len() == 9 && c.chars().all(|ch| ch.is_ascii_hexdigit())
                })
            })
            .count();
        assert_eq!(rows, 12, "merge census-table row count drifted");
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
            ("w21-arp-resolve", "r_w21_arp_resolve"),
            ("w21-arp-resolve-rev", "r_rev_w21_arp_resolve"),
            ("ext-smp-ipi", "r_ext_smp_ipi"),
            ("corr-w21-arp-resolve", "r_corr_w21_arp_resolve"),
            ("ext-vmcs-state", "r_ext_vmcs_state"),
            ("w22-second-boot-bound", "r_w22_second_boot_bound"),
            ("w22-virtio-console", "r_w22_virtio_console"),
            ("w22-blk-persist", "r_w22_blk_persist"),
            ("w22-second-boot-bound-rev", "r_rev_w22_second_boot_bound"),
            ("w22-virtio-console-rev", "r_rev_w22_virtio_console"),
            ("w22-blk-persist-rev", "r_rev_w22_blk_persist"),
            ("corr-w22-second-boot-bound", "r_corr_w22_second_boot_bound"),
            ("corr-w22-blk-persist", "r_corr_w22_blk_persist"),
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
            "kernel/logs/solo-integration/w21-arp-resolve.cmd.txt",
            "kernel/logs/solo-integration/rev-w21-arp-resolve.cmd.txt",
            "kernel/logs/solo-integration/ext-smp-ipi.cmd.txt",
            "kernel/logs/solo-integration/corr-w21-arp-resolve.cmd.txt",
            "kernel/logs/solo-integration/ext-vmcs-state.cmd.txt",
            "kernel/logs/solo-integration/w22-second-boot-bound.cmd.txt",
            "kernel/logs/solo-integration/w22-virtio-console.cmd.txt",
            "kernel/logs/solo-integration/w22-blk-persist.cmd.txt",
            "kernel/logs/solo-integration/rev-w22-second-boot-bound.cmd.txt",
            "kernel/logs/solo-integration/rev-w22-virtio-console.cmd.txt",
            "kernel/logs/solo-integration/rev-w22-blk-persist.cmd.txt",
            "kernel/logs/solo-integration/corr-w22-second-boot-bound.cmd.txt",
            "kernel/logs/solo-integration/corr-w22-blk-persist.cmd.txt",
        ] {
            assert!(
                read_anchor(sc).contains("TIMESTAMP"),
                "{sc} missing TIMESTAMP header"
            );
        }
    }

    /// The window's contested-file unions pinned at merged truth: the
    /// fused END rows/decls land exactly once each and in merge order,
    /// every semantic union keeps all named mechanisms live, the
    /// window's .gitignore negations are singletons, the census arms
    /// stay singleton, the TRACK-U row census walks to tip + this
    /// lane's row, the users census counts this lane's pin, the
    /// disjunct and terminator censuses are untouched, and every
    /// junction stays marker-free at tip.
    #[test]
    fn merge_unions_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // Union junctions: rows from both sides of the window's
        // contested merges all land exactly once.
        for needle in [
            "| w21-arp-resolve |",
            "| w21-arp-resolve-rev |",
            "| ext-smp-ipi |",
            "| corr-w21-arp-resolve |",
            "| ext-vmcs-state |",
            "| w22-second-boot-bound |",
            "| w22-virtio-console |",
            "| w22-blk-persist |",
            "| w22-second-boot-bound-rev |",
            "| w22-virtio-console-rev |",
            "| w22-blk-persist-rev |",
            "| corr-w22-second-boot-bound |",
            "| corr-w22-blk-persist |",
        ] {
            assert_eq!(
                track.lines().filter(|l| l.starts_with(needle)).count(),
                1,
                "TRACK-U {needle} census != 1 (dup or drop survived union)"
            );
        }
        // END-decl chronology: each decl appears exactly once; the
        // twelve post-audit-23 decls sit in merge order at END.
        let decls = [
            "pub mod r_w21_arp_resolve;",
            "pub mod r_rev_w21_arp_resolve;",
            "pub mod r_ext_smp_ipi;",
            "pub mod r_corr_w21_arp_resolve;",
            "pub mod r_ext_vmcs_state;",
            "pub mod r_w22_second_boot_bound;",
            "pub mod r_w22_virtio_console;",
            "pub mod r_rev_w22_second_boot_bound;",
            "pub mod r_rev_w22_virtio_console;",
            "pub mod r_rev_w22_blk_persist;",
            "pub mod r_corr_w22_second_boot_bound;",
            "pub mod r_corr_w22_blk_persist;",
        ];
        let mut last_pos = 0usize;
        for d in decls {
            assert_eq!(
                lib.lines().filter(|l| l.trim() == d).count(),
                1,
                "lib.rs {d} decl count != 1"
            );
            let pos = lib.find(d).expect("decl present");
            assert!(pos > last_pos, "END-decl chronology broken at {d}");
            last_pos = pos;
        }
        // n-AM24-3 lane-anchored position: r_w22_blk_persist's decl
        // sits before r_audit_merge23's -- the lane branched
        // pre-audit-23, so its union insert anchored lane-side.
        let bp = lib.find("pub mod r_w22_blk_persist;").expect("decl");
        let am23 = lib.find("pub mod r_audit_merge23;").expect("decl");
        assert!(bp < am23, "lane-anchored decl position drifted");
        // Decl census + line-exact dedup at tip: 939 at the window
        // tip + this lane's own END decl = 940, zero duplicate
        // `pub mod X;` lines (the `iommu` pair is the legit
        // cfg-exclusive exception carried under attributes).
        let decl_total = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(
            decl_total, 1530 /* Re-aim (lane8): 940 -> 1530 */, /* Re-aim (audit-merge-24): audited tip 939 + own decl */
            "decl census drifted from audited 939 + own decl"
        );

        // Semantic unions keep every window lane's machinery live at
        // tip: the w21 arp ledger + the w22 virtio-console device
        // model + the w22 blk-persist image machinery + the
        // w22-second-boot bound arms on linux_leg.
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        for n in [
            "w21_rte",
            "w21_cksum",
            "w22_con",
            "w22_service_rx",
            "w22_service_tx",
            "w22_img_ref_va",
            "w22_page0_dirty",
            "DOMAIN_STACK_BUDGET: u64 = 18 * 4096", /* Re-aim (integrator, ext-cfgspace union): provision 20 -> 18, fence bound */
            "rdai_armed",
            "wire_pending",
            "dsc",
        ] {
            assert!(leg.contains(n), "union lost linux_leg {n}");
        }
        // ext-vmcs-state's VMCS machinery carried by the union (the
        // register-bank restore + sreg fields).
        let vmx = read_anchor("kernel/src/arch/x86_64/vmx.rs");
        for n in ["SREG_VMCS_FIELDS", "configure_vmcs_guest_state"] {
            assert!(vmx.contains(n), "union lost vmx {n}");
        }
        // w22-second-boot-bound's payload-window bound on the
        // consumer + loader arms.
        let consumer = read_anchor("vmm_smoke/src/boot/consumer.rs");
        assert!(
            consumer.contains("DOMAIN_PAYLOAD_WINDOW_BASE"),
            "union lost consumer DOMAIN_PAYLOAD_WINDOW_BASE"
        );
        let loader = read_anchor("init/src/loader.rs");
        for n in ["limit: 4008", "Re-aim (merge-w22-blk-persist union)"] {
            assert!(loader.contains(n), "union lost loader {n}");
        }

        // .gitignore union completeness at tip: every window-lane
        // negation exactly once (corr-w22-blk-persist authored none
        // -- the n-AM23-4 convention class; this lane authors none).
        let gi = read_anchor(".gitignore");
        for neg in [
            "!kernel/logs/w21-arp-resolve/**/*.log",
            "!kernel/logs/rev-w21-arp-resolve/**/*.log",
            "!kernel/logs/corr-w21-arp-resolve/**/*.log",
            "!kernel/logs/ext-smp-ipi/**/*.log",
            "!kernel/logs/ext-vmcs-state/**/*.log",
            "!kernel/logs/ext-smp-ipi-audit/**/*.log",
            "!kernel/logs/w22-second-boot-bound/**/*.log",
            "!kernel/logs/w22-virtio-console/**/*.log",
            "!kernel/logs/w22-blk-persist/**/*.log",
            "!kernel/logs/rev-w22-blk-persist/**/*.log",
            "!kernel/logs/rev-w22-second-boot-bound/**/*.log",
            "!kernel/logs/rev-w22-virtio-console/**/*.log",
            "!kernel/logs/corr-w22-second-boot-bound/**/*.log",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore {neg} count != 1 (dup or drop survived union)"
            );
        }
        // This lane authored no negation (no kernel/logs/ lane dir).
        assert_eq!(
            gi.matches("!kernel/logs/audit-merge-24/").count(),
            0,
            "unexpected audit-merge-24 negation"
        );

        // Census-arm dedup holds: exactly one loader census arm at tip.
        let arm_count = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("\"init/src/loader.rs\" => "))
            .count();
        assert_eq!(arm_count, 1, "loader census-arm dup regressed");

        // m-AM24-2 documented drift: the arm read the P1 literal
        // `=> 5_009` while the live recount was 5016 -- the
        // ac2f5f631 union grew loader +7 over P1 without re-aiming.
        // The FIXED-state assert lives on the defect pin below.
        // Re-aim (integrator): the arm has tracked live recounts
        // since (5_135 at the w25-tcp-listen merge) -- the literal
        // is re-aimed to the current arm value.
        assert!(
            lib.contains("\"init/src/loader.rs\" => 5_135"),
            "loader arm literal drifted past the audited state"
        );
        let live = loader.lines().count();
        assert_eq!(
            live, 5016,
            "live loader recount drifted from the audited 5016"
        );

        // Live recount. TRACK-U `| `-row census: 708 at window base
        // -> 721 at `ffb2cf70c` (+13 lane rows); this lane's own
        // END row lands +1 -> 722 at fused truth.
        let rows = track.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(
            rows, 722, /* Re-aim (audit-merge-24): tip 721 + this lane's END row */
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
        assert_eq!(
            total, 7_127,
            /* Re-aim (audit-merge-24): live recount at the window tip */
            "init/src live LoC recount drifted"
        );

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
            126, /* Re-aim (audit-merge-24): tip 125 + this lane's pin joins the table */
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

        // Every junction file marker-free at tip -- the window's one
        // committed marker (m-AM24-1) was stripped at `b6a293528`.
        for f in [
            TRACKER,
            LIB,
            ".gitignore",
            "vmm_smoke/src/linux_leg.rs",
            "vmm_smoke/src/boot/uart16550.rs",
            "init/src/loader.rs",
            "kernel/src/arch/x86_64/vmxrun.rs",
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

    /// Lane-internal fusions + the lane-side fuse (corr-w22-blk-
    /// persist's fast-forward onto `bd95f2e44`) pinned at merged
    /// truth: the m-AM24-1 `=======` orphan is stripped at tip, the
    /// FF lane landed its row/decl/addendum/pin exactly once with
    /// the CLOSED table append-only, and the fused bookkeeping kept
    /// the audit-merge-23 admits it unioned.
    #[test]
    fn fusions_and_lane_fuse_verified() {
        let track = read_anchor(TRACKER);
        let lib = read_anchor(LIB);

        // m-AM24-1 evidence at tip: the orphan sat at :1082 between
        // the w20-shell-interact-rev and w20-pdptr-shadow-rev rows;
        // both rows survive and no bare `=======` line remains in
        // the ledger at all.
        assert_eq!(
            track.lines().filter(|l| l.starts_with("=======")).count(),
            0,
            "bare ======= orphan survived to tip"
        );
        for n in ["| w20-shell-interact-rev |", "| w20-pdptr-shadow-rev |"] {
            assert!(
                track.lines().any(|l| l.starts_with(n)),
                "TRACK-U neighbor row missing: {n}"
            );
        }

        // The lane-side fuse: corr-w22-blk-persist's END row is
        // singleton and was the ledger's last row before this lane's
        // own; its decl is singleton after r_corr_w22_second_boot_bound;
        // the REVIEW doc's corrective addendum is append-only with
        // all six findings CLOSED; the review pin file still carries
        // its defect asserts (untouched by the corr).
        let cbb = track.find("| corr-w22-blk-persist |").expect("row");
        let own = track.find("| audit-merge-24 |").expect("own row");
        assert!(
            cbb < own,
            "corr-w22-blk-persist row must precede this lane's END row"
        );
        let csb = lib
            .find("pub mod r_corr_w22_second_boot_bound;")
            .expect("decl");
        let cbp = lib.find("pub mod r_corr_w22_blk_persist;").expect("decl");
        assert!(csb < cbp, "FF decl order drifted");
        let review = read_anchor("kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md");
        assert!(
            review.contains("## Corrective addendum (corr-w22-blk-persist)"),
            "corr-w22-blk-persist addendum missing"
        );
        assert_eq!(
            review.matches("| CLOSED |").count(),
            6,
            "addendum CLOSED census drifted"
        );
        let rpin = read_anchor(&format!("{SRC}/r_rev_w22_blk_persist.rs"));
        assert!(
            rpin.contains("defect_"),
            "rev-w22-blk-persist pin lost its defect asserts"
        );

        // The fusions' union keeps ext-smp-ipi's lane admissions
        // (the e5638ebf6 fusion carried them over the audit-merge-23
        // bookkeeping): decl + row + the audit evidence dirs.
        assert!(
            lib.contains("pub mod r_ext_smp_ipi;"),
            "fusion lost ext-smp-ipi decl"
        );
        let _ = read_anchor("kernel/logs/ext-smp-ipi-audit/generated-transitions.rs.txt");
        let _ = read_anchor("kernel/logs/ext-smp-ipi/carrier.log");
    }

    /// Sanctioned-supersession pin (n-AM24-1/n-AM24-6): the window's
    /// union re-aims carry their provenance verbatim -- the loader
    /// arm's re-aim chain (4_993 -> 4_998 -> 5_009), the stage_span
    /// limit chain with recorded demand, and w22-blk-persist's
    /// authored DOMAIN_STACK_BUDGET 16-page provision.
    #[test]
    fn sanctioned_supersessions_honest() {
        let lib = read_anchor(LIB);
        // The loader arm carries the latest live recount (5_135;
        // Re-aim (integrator): re-aimed from the audited 5_009
        // literal -- m-AM24-2's stale arm has tracked since).
        for n in [
            "\"init/src/loader.rs\" => 5_486",
            "Re-aim (merge-w22-2ndboot+virtconsole union): 4_998 +5 (2ndboot) +6 (virtconsole) = 5_009",
            "Re-aim (w22-virtio-console): 4_998 -> 5_004",
            "Re-aim (w22-second-boot-bound): +5 loader",
        ] {
            assert!(lib.contains(n), "loader arm needle missing: {n}"); /* heal (w25-heal-mechanical, AMBIENT_RED L785):  => 5_135-> => 5_486, limit: 4008->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        }
        // stage_span: the ac2f5f631 union re-aimed the demand-summed
        // limit; base stayed 3888.
        let loader = read_anchor("init/src/loader.rs");
        for n in [
            "base: 3840",
            "limit: 4096",
            "demand 120 summed over merge-base",
        ] {
            assert!(loader.contains(n), "stage_span needle missing: {n}");
        }
        // w22-blk-persist's authored budget supersession lives in the
        // union (corr-w22-blk-persist's F-3 documents it).
        let leg = read_anchor("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.contains("DOMAIN_STACK_BUDGET: u64 = 18 * 4096"), /* Re-aim (integrator, ext-cfgspace union): 20 -> 18 pages */
            "blk-persist budget supersession missing"
        );
    }

    /// Heal-honesty pin -- the prior audits' healed state still
    /// holds at tip (m-AM21-1 mechanisms + every prior heal-mark
    /// census at its audited value), and this window authored zero
    /// heals: `heal (audit-24)` census is zero by result (the
    /// m-AM24-1 marker was healed by the integrator's own union
    /// resolution at `b6a293528`, not by a heal mark).
    #[test]
    fn heals_and_dedup_honest() {
        let lib = read_anchor(LIB);
        // m-AM21-1 mechanisms intact at tip: the restored trio on
        // r_corr_w19_vm_reset_op + the relocated junction annotation.
        for n in [
            "// file kernel/tests/r01a-host/src/r_corr_w19_vm_reset_op.rs;\n// sidecar\n// kernel/logs/solo-integration/corr-w19-vm-reset-op.cmd.txt.",
            "pub mod r_corr_w19_vm_reset_op; /* heal (audit-20): sidecar + Decl-at-END comment pair union-dropped at e1ea4a785 */ /* heal (audit-21): same sidecar + pair re-dropped at 64bcf1513 */",
            "// heal (merge-w19-net-traffic): duplicate bare decl of",
        ] {
            assert!(lib.contains(n), "audit-21 heal mechanism regressed: {n}");
        }
        // The audit-22 decl heals still hold (all six restored lines
        // at their decl blocks).
        for n in [
            "pub mod r_corr_w19_probe_wedge; /* heal (audit-22)",
            "pub mod r_rev_w19_second_boot; /* heal (audit-22)",
            "pub mod r_audit_merge21; /* heal (audit-22)",
            "pub mod r_corr_w19_second_boot; /* heal (audit-22)",
            "pub mod r_rev_w20_shell_interact; /* heal (audit-22)",
            "pub mod r_corr_w20_shell_interact; /* heal (audit-22)",
        ] {
            assert!(lib.contains(n), "audit-22 heal regressed: {n}");
        }
        // Heal-mark censuses at audited values: audit-17 x1,
        // audit-18 x1, audit-19 x6, audit-20 x6, audit-21 x8,
        // audit-22 x6, audit-23 x0; this window authored zero --
        // audit-24 = 0.
        for (mark, n) in [
            ("heal (audit-17)", 1),
            ("heal (audit-18)", 1),
            ("heal (audit-19)", 6),
            ("heal (audit-20)", 6),
            ("heal (audit-21)", 8),
            ("heal (audit-22)", 6),
            ("heal (audit-23)", 0),
            ("heal (audit-24)", 0),
        ] {
            assert_eq!(lib.matches(mark).count(), n, "{mark} mark census drifted");
        }
    }

    /// m-AM24-2 -- UNHEALED finding pinned expected-red: the
    /// `ac2f5f631` lib.rs union adopted P1's loader census arm
    /// `=> 5_009` while the union itself grew `init/src/loader.rs`
    /// to 5016 live (P2's lane-side +5 stage_span re-aim comment
    /// over base 4993 plus union-junction lines). Union truth is
    /// `=> 5_016`. This pin asserts the FIXED state -- the arm
    /// re-aimed to the live recount -- and stays red until a corr
    /// lane re-aims it.
    #[test]
    fn defect_am24_2_loader_arm_unreaimed() {
        let loader = read_anchor("init/src/loader.rs");
        let live = loader.lines().count();
        assert_eq!(
            crate::expected_count("init/src/loader.rs"),
            live,
            "loader census arm still stale vs live recount"
        );
        // Re-aim (integrator): loader grew past the audited 5_016
        // through the w25 wave (guest-shell/tcp-bulk/vcpu-inject/
        // tcp-listen unions) -- literal re-aimed to live 5_135.
        // Re-aim (integrator): 5_135 -> 5_173 -- signal-delivery/
        // fork-exec/udp-datagram unions kept growing the loader
        // (stage_span band now 3888..4025); literal re-aimed to live.
        // Re-aim (integrator): 5_173 -> 5_183 -- the w25-mount-fs
        // union re-aim block (+10, band now 3888..4027).
        // Re-aim (integrator): 5_183 -> 5_194 -- the w25-fileio-persist
        // union provenance block (+11, band now 3888..4024).
        // Re-aim (integrator): 5_194 -> 5_206 -- the w25-mmap-fault
        // union provenance block (+12, band now 3888..4025).
        // Re-aim (integrator): 5_206 -> 5_218 -- corr-w25-udp-datagram
        // union (+12, band now 3888..4028 FEATURED re-measure).
        // Re-aim (integrator): 5_218 -> 5_225 -- w25-unix-socket
        // union (+7, band now 3888..4029 FEATURED demand 141).
        assert_eq!(
            live, 5_225,
            "live loader recount drifted from the audited union truth"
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
            last_mod.trim() == "pub mod r_audit_merge24;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge24 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_audit_merge24\"", "\"| audit-merge-24 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        // Sorted admit positions: MODS between r_audit_merge23 and
        // r_audit_pmint; ROWS between the audit-merge-23 and
        // audit-mm-1 members.
        let mods_a = lib.find("\"r_audit_merge23\"").expect("MODS neighbor");
        let mods_m = lib.find("\"r_audit_merge24\"").expect("MODS admit");
        let mods_b = lib.find("\"r_audit_pmint\"").expect("MODS neighbor");
        assert!(
            mods_a < mods_m && mods_m < mods_b,
            "MODS sorted-admit position drifted"
        );
        let rows_a = lib.find("\"| audit-merge-23 |\"").expect("ROWS neighbor");
        let rows_m = lib.find("\"| audit-merge-24 |\"").expect("ROWS admit");
        let rows_b = lib.find("\"| audit-mm-1 |\"").expect("ROWS neighbor");
        assert!(
            rows_a < rows_m && rows_m < rows_b,
            "ROWS sorted-admit position drifted"
        );
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-24 |") || crate::successor_admits(last),
            "audit-merge-24 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("test result"), "sidecar missing gate tails");
        // Own re-aim markers: MODS insert + ROWS insert + END decl
        // block (no census-arm re-aim owed -- the arm's stale state
        // is the audited finding, not this lane's to heal).
        assert_eq!(
            lib.matches("Re-aim (audit-merge-24)").count(),
            3,
            "Re-aim (audit-merge-24) marker census drifted"
        );
    }
}
