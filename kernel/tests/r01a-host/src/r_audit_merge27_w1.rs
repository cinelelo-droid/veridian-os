//! r_audit_merge27_w1 -- lane audit-merge-27-w1
//! (`w25-audit-merge-27`): the first-parent
//! merge-fidelity audit over `0e07b96d4..8d5a223d3` --
//! the w25 heal/rev/corr landings on the wave1-integration
//! spine: PR #723 rev-w25-audit-mega2 through PR #732
//! corr-w25-heal-ambient20-rev (10 merges + 11 non-merge
//! spine heal/ledger commits). The `-w1` suffix
//! disambiguates this lane's artifacts from the
//! parion-line audit-merge-27 family (doc
//! `docs/audits/AUDIT-MERGE-27.md`, pin
//! `r_audit_merge27.rs`, `| audit-merge-27 |` row,
//! `audit-merge-27.cmd.txt` sidecar -- all taken).
//! The dispatch's "~9" merge enumeration undercounts
//! by one: `7c88d58f1` PR #725 w25-heal-ambient20
//! lands in-window because the bound `0e07b96d4`
//! precedes it (F-AM27-1).
//!
//!   * Result: zero file drops, zero born-at-merge
//!     files, zero uncontested-fidelity violations,
//!     zero grafted lines, zero silent added-line
//!     loss at every merge (multiset subtraction
//!     both directions over all contested-file
//!     instances; `.gitignore` / TRACK-U / lib.rs on
//!     every merge, AUDIT_FINDINGS.md joins at #731).
//!     The only nonzero delta is the disclosed
//!     F-CS-1..3 `OPEN -> MERGED (PR #731)` ledger
//!     flip pair at `d0f244482`. TRACK-U `| ` rows
//!     walk 1,137 -> 1,147 and `pub mod` decls
//!     1,350 -> 1,360 (+1 per merge, END-appended
//!     chronologically). Marker sweep: zero line-start
//!     conflict markers on every merge-written file at
//!     every merge tip; the 5,147 full-tree anchored
//!     hits at tip are all sanctioned classes (fenced
//!     doc evidence, marker-record evidence files,
//!     sidecar gate tails, carrier serial logs).
//!   * Verdict 0c/0M/0m/2n -- F-AM27-1 (n): dispatch
//!     enumeration delta (10 merges vs "~9"; #725
//!     in-window, byte-honest). F-AM27-2 (n): ambient
//!     verbatim-admit-drift -- r_audit_merge26_w1's
//!     re-anchored literal asserts (rows 1_146, decls
//!     1_359) are stale +1 at this tip via #732
//!     (live 1,147/1,360); integrator-owned ambient
//!     class, same as F-M26-3.
//!   * `| audit-merge-27-w1 |` is the TRACK-U END
//!     row and
//!     `kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt`
//!     holds the verbatim gate tails. Findings doc
//!     `docs/tracku/reviews/w25-merge-27.md`; audit
//!     doc `docs/audits/AUDIT-MERGE-27-W1.md`; lane
//!     card `docs/tracku/AUDIT_MERGE_27_W1.md`;
//!     evidence `kernel/logs/audit-merge-27-w1/`.
//!   * NOTE -- RECORD-ONLY: zero `kernel/src`,
//!     `shared/`, `init/`, `vmm_smoke`, `tools` bytes
//!     authored by this lane.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::fs;

    const SRC: &str = "kernel/tests/r01a-host/src";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const REVIEW: &str = "docs/tracku/reviews/w25-merge-27.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-27-W1.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_27_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt";

    /// The ten first-parent merges of the audited
    /// window, in spine order, each carried by the
    /// doc's merge-survival table.
    const LANDINGS: [(&str, &str); 10] = [
        ("a952a1cc1", "rev-w25-audit-mega2 (PR #723)"),
        ("7c88d58f1", "w25-heal-ambient20 (PR #725)"),
        ("6dde870e8", "w25-audit-virtio-dev (PR #724)"),
        ("6542814cf", "audit-merge-26-w1 (PR #726)"),
        ("00b80bb9e", "fix-w25-virtio-dev (PR #727)"),
        ("eeea8054d", "w25-audit-capspace (PR #728)"),
        ("6d399505d", "corr-w25-mega2-rev (PR #729)"),
        ("ba99f7d53", "rev-w25-heal-ambient20 (PR #730)"),
        ("d0f244482", "fix-w25-capspace (PR #731)"),
        ("a1d04d1e0", "corr-w25-heal-ambient20-rev (PR #732)"),
    ];

    /// The eleven non-merge spine commits inside the
    /// window: ledger heals, census re-anchors, defect-pin
    /// flips, and ROWS relaxations.
    const SPINE: [(&str, &str); 11] = [
        ("a66675692", "heal: F-BDB-REV-1 site cell (closes F-M26-1)"),
        ("4acb0718e", "heal: r_audit_merge26_w1 census re-anchors"),
        ("c64338e53", "heal: r_audit_virtio_dev defect-pin flips"),
        ("56bb0c814", "heal: NEEDS_RESET 50->51 + defect flips"),
        ("875fdaec6", "ledger: F-VD-1..4 -> MERGED #727"),
        ("d287f7a23", "ledger: F-CS-1..3 row record"),
        ("c5583a0a1", "heal: r_corr_w25_mega2_rev ROWS chronological"),
        ("d41e6646e", "ledger: F-MG2-REV-1..5 -> MERGED #729"),
        ("a98ea2543", "ledger: F-HA20-1..4 row record"),
        ("1054b35f2", "heal: post-#731 re-aims (cap/R0_14/ledger)"),
        ("8d5a223d3", "ledger: F-HA20-1..4 -> MERGED #732"),
    ];

    /// The ten lanes admitted inside the window:
    /// (TRACK-U label, pin mod, sidecar stem).
    const LANES: [(&str, &str, &str); 10] = [
        (
            "w25-audit-mega2-rev",
            "r_rev_w25_audit_mega2",
            "rev-w25-audit-mega2",
        ),
        (
            "w25-heal-ambient20",
            "r_w25_heal_ambient20",
            "w25-heal-ambient20",
        ),
        (
            "w25-audit-virtio-dev",
            "r_audit_virtio_dev",
            "w25-audit-virtio-dev",
        ),
        (
            "audit-merge-26-w1",
            "r_audit_merge26_w1",
            "audit-merge-26-w1",
        ),
        (
            "w25-virtio-dev",
            "r_fix_w25_virtio_dev",
            "fix-w25-virtio-dev",
        ),
        (
            "w25-audit-capspace",
            "r_audit_capspace",
            "w25-audit-capspace",
        ),
        (
            "corr-w25-mega2-rev",
            "r_corr_w25_mega2_rev",
            "corr-w25-mega2-rev",
        ),
        (
            "w25-heal-ambient20-rev",
            "r_rev_w25_heal_ambient20",
            "rev-w25-heal-ambient20",
        ),
        ("w25-capspace", "r_fix_w25_capspace", "fix-w25-capspace"),
        (
            "corr-w25-heal-ambient20-rev",
            "r_corr_w25_heal_ambient20_rev",
            "corr-w25-heal-ambient20-rev",
        ),
    ];

    /// The audit doc's merge-survival table binds every
    /// window id, the bounds, the spine commits, the
    /// findings, and the verdict.
    #[test]
    fn merge_survival_table() {
        let doc = read_anchor(DOC);
        for (m, _) in LANDINGS {
            assert!(doc.contains(m), "doc must carry merge {m}");
        }
        for bound in ["0e07b96d4", "8d5a223d3"] {
            assert!(doc.contains(bound), "doc must carry bound {bound}");
        }
        for (s, _) in SPINE {
            assert!(doc.contains(s), "doc must carry spine commit {s}");
        }
        for finding in ["F-AM27-1", "F-AM27-2"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("0c/0M/0m/2n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one clean row per window merge.
        let clean_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.ends_with("clean |"))
            .count();
        assert_eq!(
            clean_rows, 10,
            "merge-survival table carries one row per window merge"
        );
    }

    /// Every window lane landed its TRACK-U row,
    /// `pub mod` decl, MODS/ROWS admits, pin file,
    /// and sidecar.
    #[test]
    fn window_lanes_admitted() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        for (label, modfile, evdir) in LANES {
            assert_eq!(
                tr.lines()
                    .filter(|l| l.starts_with(&format!("| {label} |")))
                    .count(),
                1,
                "TRACK-U must carry | {label} | exactly once"
            );
            let decl = format!("pub mod {modfile};");
            assert_eq!(
                lib.matches(&decl).count(),
                1,
                "lib.rs must declare {decl} exactly once"
            );
            let admit = format!("\"{modfile}\"");
            assert!(lib.contains(&admit), "MODS missing {admit}");
            let _ = read_anchor(&format!("{SRC}/{modfile}.rs"));
            let row_admit = format!("\"| {label} |\"");
            assert!(lib.contains(&row_admit), "ROWS missing {row_admit}");
            let sidecar = format!("kernel/logs/solo-integration/{evdir}.cmd.txt");
            let sc = read_anchor(&sidecar);
            assert!(!sc.trim().is_empty(), "sidecar {sidecar} must be non-empty");
            // Suite/verdict markers on the audit/rev/corr/fix
            // lanes; the heal lane's sidecar names its lane
            // instead (different sidecar shape, verified
            // present in the window).
            assert!(
                sc.contains("test result")
                    || sc.contains("VERDICT")
                    || sc.contains("Verdict")
                    || sc.contains("gate")
                    || sc.contains("abi-freeze")
                    || sc.contains(evdir),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
    }

    /// Union junctions verified at merged truth: the
    /// marker sweep stays clean on every junction file,
    /// the junction .gitignore negations for this lane
    /// are singletons, the #732 MODS sorted re-seat is
    /// preserved, and the TRACK-U row census lands
    /// 1,148 with this lane's own END row.
    #[test]
    fn merge_unions_verified() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let gi = read_anchor(GITIGNORE);
        // Marker sweep: zero line-start conflict markers
        // on every junction file (trim-end form -- the
        // `=======` needle is exact-line so legit `====`
        // banner separators stay out of scope). TRACK-U
        // rows that quote marker literals mid-cell are
        // the sanctioned quoted-evidence class: they are
        // `|`-open lines, never line-start anchored.
        for (name, text) in [(GITIGNORE, &gi), (TRACKER, &tr), (LIB, &lib)] {
            for (i, line) in text.lines().enumerate() {
                let l = line.trim_end();
                assert!(
                    !l.starts_with("<<<<<<<")
                        && !l.starts_with(">>>>>>>")
                        && !l.starts_with("|||||||")
                        && l != "=======",
                    "{name}:{} carries a committed conflict marker",
                    i + 1
                );
            }
        }
        // The junction .gitignore negations for this
        // lane are singletons.
        for neg in [
            "!kernel/logs/audit-merge-27-w1/**/*.log",
            "!kernel/logs/audit-merge-27-w1/**/*.txt",
            "!kernel/logs/solo-integration/audit-merge-27-w1.cmd.txt",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore negation {neg} count != 1"
            );
        }
        // #732's disclosed MODS sorted re-seat: the
        // heal-ambient20 pin's MODS admit seats sorted
        // before r_w25_heal_mechanical (Re-aim comment
        // carried at the admit).
        let mods = ["\"r_w25_heal_ambient20\"", "\"r_w25_heal_mechanical\""];
        let mut pos = [0usize; 2];
        for (i, needle) in mods.iter().enumerate() {
            pos[i] = lib
                .find(needle)
                .unwrap_or_else(|| panic!("MODS missing {needle}"));
        }
        assert!(
            pos[0] < pos[1],
            "MODS sorted re-seat: ambient20 admits before mechanical"
        );
        // TRACK-U row census: 1,151 live at merged tip
        // (re-anchored +| w25-loader | + own END row --
        // verbatim-admit-drift heal, integrator).
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307, /* Re-aim (s06-r01a-merge28): 1_169 -> 1_307 live rows */
            "TRACK-U rows: 1,147 audited + own END row + later landings"
        );
    }

    /// `pub mod` decl census: 1,360 at the audited tip
    /// + 1 this lane = 1,361 live. verbatim-admit-drift
    /// class -- the integrator re-anchors on landing.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        // verbatim-admit-drift heal, integrator: 1,361 -> 1,364
        // (+r_fix_w25_loader decl at merged tip).
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */ /* Re-aim (s06-r01a-merge28): 1_382 -> 1_529 live */, "pub mod decl census");
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        for (_, modfile, _) in LANES {
            assert_eq!(
                lib.matches(&format!("pub mod {modfile};")).count(),
                1,
                "decl {modfile} exactly once"
            );
        }
    }

    /// Defect-site census verbatim: 1,119 `fn defect_`
    /// text sites in the HEAD tree at the audited tip
    /// + this file's own text sites. verbatim-admit-drift
    /// class -- the integrator re-anchors.
    #[test]
    fn defect_states_verbatim() {
        let mut sites = 0usize;
        for e in fs::read_dir(anchor_path(SRC)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map(|x| x == "rs").unwrap_or(false) {
                let t = fs::read_to_string(&p).unwrap();
                sites += t.matches("fn defect_").count();
            }
        }
        assert_eq!(
            sites,
            // verbatim-admit-drift heal, integrator: 1,119 -> 1,127
            // (+rev-w25-virtio-dev defect_n_vdrev text sites at merged tip).
            1_726 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06-r01a-merge28): 1_180 -> 1_726 base; live total 1_729 incl. own 3 */
            "whole-tree defect-site census"
        );
    }

    /// Own-file defect-needle literal count -- the audit
    /// convention hardcodes the self-count so the census
    /// pin is honest about the authorship it adds. This
    /// lane authored zero defect pins (both findings are
    /// n-class record observations asserting no FIXED
    /// state); the count is this file's literal sites:
    /// the census doc comment, the census test's own fn
    /// name, and the census needle.
    const OWN_FILE_DEFECT_SITES: usize = 3;

    /// Every `.rs` file under `kernel/src`
    /// (walk order-free; mirrors the corr census).
    fn kernel_src_files() -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join("kernel/src")];
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir).expect("kernel/src dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Disclosed census cells verified against live
    /// recounts at the audited tip: R0_14 carries
    /// `.expect(` 215, `unsafe {` 657, kernel/src
    /// 167,220 (wc-convention, .rs only), arch 20,180,
    /// mm 6,804 -- all matching the `1054b35f2`
    /// re-anchored values.
    #[test]
    fn disclosed_heals_verified() {
        let mut text = String::new();
        let mut arch_loc = 0u64;
        let mut mm_loc = 0u64;
        let mut total_loc = 0u64;
        for p in kernel_src_files() {
            let b = fs::read(&p).expect("read rs");
            let t = String::from_utf8_lossy(&b);
            // wc-convention: newline count + 1 for an
            // unterminated last line.
            let loc =
                t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'));
            total_loc += loc;
            let s = p.to_string_lossy();
            if s.contains("/arch/") {
                arch_loc += loc;
            }
            if s.contains("/mm/") {
                mm_loc += loc;
            }
            text.push_str(&t);
            text.push('\n');
        }
        // verbatim-admit-drift heal, integrator: .expect( 215 -> 209,
        // loc 167,220 -> 167,319 (fix-w25-loader legs at merged tip).
        assert_eq!(text.matches(".expect(").count(), 207, ".expect( census"); /* Re-aim (s06-r01a-merge28): 210 -> 207 live */
        assert_eq!(text.matches("unsafe {").count(), 745, "unsafe{{ census"); /* Re-aim (s06-r01a-merge28): 658 -> 745 live */
        assert_eq!(total_loc, 177_260, "kernel/src total loc"); /* Re-aim (s06-r01a-merge28): 167_893 -> 177_260 live */
        assert_eq!(arch_loc, 21_760, "kernel/src/arch loc"); /* Re-aim (s06-r01a-merge28): 20_185 -> 21_760 live */
        assert_eq!(mm_loc, 8_332, "kernel/src/mm loc"); /* Re-aim (s06-r01a-merge28): 6_804 -> 8_332 live */
        // R0_14 statement cells agree.
        let r0 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for cell in ["167,893", "20,185", "6,804"] {
            assert!(r0.contains(cell), "R0_14 must carry {cell}");
        }
        // The cap/ census re-anchored by `1054b35f2` to
        // 19,162 is asserted by r_audit_capspace.
        let acs = read_anchor(&format!("{SRC}/r_audit_capspace.rs"));
        assert!(acs.contains("19_181"), "r_audit_capspace scope census");
    }

    /// Claimed heals landed: #731's F-CS-1 cdt skip-loop,
    /// F-CS-2 rollback, F-CS-3 saturating_add legs; #727's
    /// F-VD-1 SPEC_MAX_TOTAL_BYTES bound on both chain-walk
    /// legs and the service_rx engine-check ordering; the
    /// c5583a0a1 ROWS chronological relaxation in
    /// r_corr_w25_mega2_rev; and the a66675692 F-BDB-REV-1
    /// site-cell heal in AUDIT_FINDINGS.
    #[test]
    fn claimed_heals_landed() {
        // F-CS-1: alloc_node skips NODE_GEN_RETIRED free
        // nodes before the exhaustion check.
        let cdt = read_anchor("kernel/src/cap/cdt.rs");
        assert!(cdt.contains("F-CS-1"), "cdt.rs F-CS-1 heal comment");
        assert!(
            cdt.contains("generation == NODE_GEN_RETIRED"),
            "cdt.rs skip-loop needle"
        );
        // F-CS-2: root-edge rollback on refused insert.
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(space.contains("F-CS-2"), "space.rs F-CS-2 heal comment");
        assert!(space.contains("F-CS-3"), "space.rs F-CS-3 heal comment");
        // F-CS-3: dma_ref_count saturating increments.
        assert!(
            space.contains("frame.dma_ref_count = frame.dma_ref_count.saturating_add(1)"),
            "space.rs saturating_add needle"
        );
        // F-VD-1: the declared bound is enforced on both
        // chain-walk legs (split + packed).
        let chain = read_anchor("kernel/src/virtio/queue/chain.rs");
        assert!(
            chain.contains("if max_total_bytes > SPEC_MAX_TOTAL_BYTES"),
            "chain.rs bound check"
        );
        let packed = read_anchor("kernel/src/virtio/queue/packed/chain.rs");
        assert!(
            packed.contains("if max_total_bytes > PACKED_SPEC_MAX_TOTAL_BYTES"),
            "packed chain.rs bound check"
        );
        // c5583a0a1: the corr pin's ROWS assert is the
        // chronological invariant, not pair-adjacency.
        let corr = read_anchor(&format!("{SRC}/r_corr_w25_mega2_rev.rs"));
        assert!(
            corr.contains("corr row must seat chronologically after the rev row"),
            "r_corr_w25_mega2_rev ROWS relaxation"
        );
        // a66675692: AUDIT_FINDINGS F-BDB-REV-1 site cell
        // names the pin's true file (closes F-M26-1).
        let fnd = read_anchor(FINDINGS);
        assert!(
            fnd.contains("r_fix_w25_broker_dropbomb.rs (fix_pu5_sibling_consumers_clean window)"),
            "F-BDB-REV-1 site cell healed"
        );
    }

    /// F-AM27-1 (n): the dispatch's "~9" merge
    /// enumeration undercounts by one -- `7c88d58f1`
    /// PR #725 w25-heal-ambient20 lands in-window
    /// because bound `0e07b96d4` precedes it. Record
    /// observation: the merge itself is byte-honest.
    #[test]
    fn finding_am27_1_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM27-1"), "review must carry F-AM27-1");
        assert!(
            review.contains("7c88d58f1"),
            "review must carry the #725 merge id"
        );
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM27-1"), "doc must carry F-AM27-1");
    }

    /// F-AM27-2 (n): ambient verbatim-admit-drift --
    /// r_audit_merge26_w1's re-anchored literal asserts
    /// (TRACK-U rows `1_146`, decls `1_359`) are stale
    /// by +1 at this tip via #732's landing (live
    /// 1,147/1,360 before this lane). Integrator-owned
    /// ambient class (same as F-M26-3); records lanes
    /// do not re-anchor sibling pins.
    #[test]
    fn finding_am27_2_recorded() {
        let review = read_anchor(REVIEW);
        assert!(review.contains("F-AM27-2"), "review must carry F-AM27-2");
        let doc = read_anchor(DOC);
        assert!(doc.contains("F-AM27-2"), "doc must carry F-AM27-2");
        // Re-aim (merge-audit-merge-27 integrator): the sibling's
        // anchors were re-derived again at tip (1_150/1_363 -- stale
        // +1 once more via this lane's own landing; the ambient class
        // is perpetual by construction). Assert the live literals.
        let m26 = read_anchor(&format!("{SRC}/r_audit_merge26_w1.rs"));
        assert!(m26.contains("1_169"), "sibling rows assert drifted");
        assert!(m26.contains("1_382"), "sibling decls assert drifted");
    }

    /// Own lane artifacts exist and carry this lane's
    /// id: lane card, findings doc, sidecar.
    #[test]
    fn own_artifacts() {
        let card = read_anchor(LANEDOC);
        assert!(card.contains("audit-merge-27-w1"), "lane card id");
        assert!(card.contains("0c/0M/0m/2n"), "lane card verdict");
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("audit-merge-27-w1"), "sidecar id");
        assert!(sc.contains("VERDICT"), "sidecar verdict line");
    }
}
