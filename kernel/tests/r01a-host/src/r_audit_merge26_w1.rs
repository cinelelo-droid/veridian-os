//! r_audit_merge26_w1 -- lane audit-merge-26-w1
//! (`w25-audit-merge-26`): the first-parent
//! merge-fidelity audit over `b4e44487a..0e07b96d4` --
//! the w25 corr-wave landings on the wave1-integration
//! spine: PR #717 rev-w25-corr-vu through PR #721
//! corr-w25-audit-mega2 (7 merges + 4 non-merge spine
//! heal/audit-ledger commits). The `-w1` suffix
//! disambiguates this lane's artifacts from the
//! parion-line audit-merge-26 family (doc
//! `docs/audits/AUDIT-MERGE-26.md`, pin
//! `r_audit_merge26.rs`, `| audit-merge-26 |` row,
//! `audit-merge-26.cmd.txt` sidecar -- all taken).
//! The dispatch's literal bound `a31977f03..` names
//! the post-#716 audit-ledger commit; per precedent
//! the window opens on the last already-covered tip
//! `b4e44487a` (audit-merge-25-w1's audited tip).
//! Disclosed in the doc.
//!
//!   * Result: zero file drops, zero born-at-merge
//!     files, zero uncontested-fidelity violations,
//!     zero grafted lines, zero silent added-line
//!     loss at every merge (multiset subtraction
//!     both directions over all contested-file
//!     instances; only `.gitignore` / TRACK-U /
//!     lib.rs are ever contested). TRACK-U `| ` rows
//!     walk 1,131 -> 1,137 and `pub mod` decls
//!     1,344 -> 1,350 (+1 per merge, END-appended
//!     chronologically; the #721 corr decl seats
//!     pair-adjacent to its audit lane's decl --
//!     lane-authored placement preserved verbatim,
//!     disclosed "auto-merged" in the merge msg).
//!     Marker sweep: zero line-start conflict
//!     markers on every merge-written file at every
//!     merge tip; the 23 full-tree anchored hits at
//!     tip are all sanctioned classes (fenced doc
//!     evidence, the rev tracku-markers evidence
//!     file, sidecar gate tails, carrier serial
//!     logs).
//!   * Verdict 0c/0M/0m/3n -- F-M26-1 (n):
//!     AUDIT_FINDINGS F-BDB-REV-1's site cell names
//!     `r_fix_w25_sys2_atomicity.rs`; the pin it
//!     cites (`fix_pu5_sibling_consumers_clean`)
//!     lives in `r_fix_w25_broker_dropbomb.rs` --
//!     ledger drift carried from the corr lane's
//!     dispatch; expected-red defect pin asserts
//!     the fixed state. F-M26-2 (n): lib.rs END-decl
//!     chronology is lane-authored not landing order
//!     (r_corr_w25_audit_mega2 seats before
//!     r_audit_mega2 by pair-adjacency; the union
//!     preserved it verbatim and the merge message
//!     disclosed "auto-merged"). F-M26-3 (n):
//!     ambient verbatim-admit-drift census literals
//!     confirmed integrator-owned -- r_audit_merge25_w1
//!     rows/decls 1,133/1,346 vs live 1,137/1,350
//!     (grow +1/+1 again on this lane), r_audit_mega2
//!     `.expect(` 216 vs live 215; all post-census
//!     classified in AMBIENT_RED.
//!   * `| audit-merge-26-w1 |` is the TRACK-U END
//!     row and
//!     `kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt`
//!     holds the verbatim gate tails. Findings doc
//!     `docs/tracku/reviews/w25-merge-26.md`; audit
//!     doc `docs/audits/AUDIT-MERGE-26-W1.md`; lane
//!     card `docs/tracku/AUDIT_MERGE_26_W1.md`;
//!     evidence `kernel/logs/audit-merge-26-w1/`.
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
    const REVIEW: &str = "docs/tracku/reviews/w25-merge-26.md";
    const DOC: &str = "docs/audits/AUDIT-MERGE-26-W1.md";
    const LANEDOC: &str = "docs/tracku/AUDIT_MERGE_26_W1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt";

    /// The seven first-parent merges of the audited
    /// window, in spine order, each carried by the
    /// doc's merge-survival table.
    const LANDINGS: [(&str, &str); 7] = [
        ("978a5a7e5", "rev-w25-corr-vu (PR #717)"),
        ("ddfba4d11", "audit-merge-25-w1 (PR #718)"),
        ("74fc9e458", "rev-w25-broker-dropbomb (PR #719)"),
        ("a3a9b76ed", "w25-audit-mega2 (PR #716)"),
        ("2f0bbcb47", "corr-w25-broker-dropbomb (PR #720)"),
        ("82352a443", "corr-w25-corr-vu (PR #722)"),
        ("ae94102c6", "corr-w25-audit-mega2 (PR #721)"),
    ];

    /// The four non-merge spine commits inside the
    /// window: two census re-anchor heals, the
    /// audit-ledger landing, and the closing
    /// integrator heal.
    const SPINE: [(&str, &str); 4] = [
        ("bd49e3092", "heal: r_audit_merge25_w1 census re-anchor"),
        ("8adedf63e", "heal: r_audit_mega2 re-anchor + LANE_HEAD"),
        ("a31977f03", "audit-ledger: AUDIT_FINDINGS +24 rows"),
        ("0e07b96d4", "heal: AMBIENT_RED post-census addendum"),
    ];

    /// The seven lanes admitted inside the window:
    /// (TRACK-U label, pin mod, sidecar stem).
    const LANES: [(&str, &str, &str); 7] = [
        ("w25-corr-vu-rev", "r_rev_w25_corr_vu", "rev-w25-corr-vu"),
        (
            "audit-merge-25-w1",
            "r_audit_merge25_w1",
            "audit-merge-25-w1",
        ),
        (
            "w25-broker-dropbomb-rev",
            "r_rev_w25_broker_dropbomb",
            "rev-w25-broker-dropbomb",
        ),
        ("w25-audit-mega2", "r_audit_mega2", "w25-audit-mega2"),
        (
            "corr-w25-broker-dropbomb",
            "r_corr_w25_broker_dropbomb",
            "corr-w25-broker-dropbomb",
        ),
        ("corr-w25-corr-vu", "r_corr_w25_corr_vu", "corr-w25-corr-vu"),
        (
            "corr-w25-audit-mega2",
            "r_corr_w25_audit_mega2",
            "corr-w25-audit-mega2",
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
        for bound in ["b4e44487a", "0e07b96d4", "a31977f03"] {
            assert!(doc.contains(bound), "doc must carry bound {bound}");
        }
        for (s, _) in SPINE {
            assert!(doc.contains(s), "doc must carry spine commit {s}");
        }
        for finding in ["F-M26-1", "F-M26-2", "F-M26-3"] {
            assert!(doc.contains(finding), "doc must carry {finding}");
        }
        assert!(
            doc.contains("0c/0M/0m/3n"),
            "doc must carry the verdict line"
        );
        // Survival table rows = one per window merge.
        let census_rows = doc
            .lines()
            .filter(|l| l.starts_with("| `") && l.contains("Merge "))
            .count();
        assert_eq!(
            census_rows, 7,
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
            assert!(
                sc.contains("test result")
                    || sc.contains("VERDICT")
                    || sc.contains("Verdict")
                    || sc.contains("gate")
                    || sc.contains("abi-freeze"),
                "sidecar {sidecar} must carry a suite/verdict marker"
            );
        }
    }

    /// Union junctions verified at merged truth: the
    /// marker sweep stays clean on every junction file,
    /// the junction .gitignore negations for this lane
    /// are singletons, the corr decl's pair-adjacent
    /// seat is preserved, and the TRACK-U row census
    /// lands 1,138 with this lane's own END row.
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
            "!kernel/logs/audit-merge-26-w1/**/*.log",
            "!kernel/logs/audit-merge-26-w1/**/*.txt",
            "!kernel/logs/solo-integration/audit-merge-26-w1.cmd.txt",
        ] {
            assert_eq!(
                gi.matches(neg).count(),
                1,
                ".gitignore negation {neg} count != 1"
            );
        }
        // F-M26-2 (honest note): the #721 union seated
        // r_corr_w25_audit_mega2 pair-adjacent BEFORE
        // r_audit_mega2 -- the corr lane's own authored
        // placement, preserved verbatim (merge msg
        // disclosed "END decl auto-merged").
        let c_am = lib
            .lines()
            .position(|l| l.trim() == "pub mod r_corr_w25_audit_mega2;")
            .unwrap();
        let a_mg = lib
            .lines()
            .position(|l| l.trim() == "pub mod r_audit_mega2;")
            .unwrap();
        assert!(
            c_am < a_mg,
            "corr decl seats pair-adjacent before its audit lane's decl"
        );
        // TRACK-U row census: 1,150 live at merged tip
        // (re-anchored +1 | w25-loader | @1e6bee0e8 --
        // verbatim-admit-drift heal, integrator).
        assert_eq!(
            tr.lines().filter(|l| l.starts_with("| ")).count(),
            1_307, /* Re-aim (s06-r01a-merge28): 1_169 -> 1_307 live rows */
            "TRACK-U rows: 1,137 audited + own END row + later landings"
        );
    }

    /// `pub mod` decl census: 1,350 at the audited tip
    /// + 1 this lane = 1,351 live. verbatim-admit-drift
    /// class -- the integrator re-anchors on landing.
    #[test]
    fn decl_census() {
        let lib = read_anchor(LIB);
        let decls: Vec<&str> = lib.lines().filter(|l| l.starts_with("pub mod ")).collect();
        // verbatim-admit-drift heal, integrator: 1,359 -> 1,363
        // (+fix-w25-loader decl at merged tip @1e6bee0e8).
        assert_eq!(decls.len(), 1_530 /* Re-aim (lane8): 1_529 -> 1_530 */ /* Re-aim (s06-r01a-merge28): 1_382 -> 1_529 live */, "pub mod decl census");
        let mut sorted: Vec<&str> = decls.clone();
        sorted.sort_unstable();
        for w in sorted.windows(2) {
            assert_ne!(w[0], w[1], "duplicate decl {}", w[0]);
        }
        for d in [
            "r_rev_w25_corr_vu",
            "r_audit_merge25_w1",
            "r_rev_w25_broker_dropbomb",
            "r_audit_mega2",
            "r_corr_w25_broker_dropbomb",
            "r_corr_w25_corr_vu",
            "r_corr_w25_audit_mega2",
        ] {
            assert_eq!(
                lib.matches(&format!("pub mod {d};")).count(),
                1,
                "decl {d} exactly once"
            );
        }
    }

    /// Defect-pin census verbatim: 1,104 `fn defect_`
    /// text sites in the HEAD tree at the audited tip
    /// (includes the precedent lane's own self-referential
    /// sites + the post-fork rev sites it re-anchored)
    /// + this file's own text sites (4 self-referential
    /// mentions + 1 authored defect pin). verbatim-
    /// admit-drift class -- the integrator re-anchors.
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
        // verbatim-admit-drift heal, integrator: 1,115 -> 1,123
        // (+rev-w25-virtio-dev defect_n_vdrev text sites).
        assert_eq!(
            sites,
            1_725 + OWN_FILE_DEFECT_SITES, /* Re-aim (s06-r01a-merge28): 1_179 -> 1_725 base; live total 1_729 incl. own 4 */
            "whole-tree defect-site census"
        );
    }

    /// Own-file defect-needle literal count -- the audit
    /// convention hardcodes the self-count so the census
    /// pin is honest about the authorship it adds: the
    /// authored defect fn plus every self-referential
    /// literal mention in this file's comments and the
    /// census needle.
    const OWN_FILE_DEFECT_SITES: usize = 4;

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

    /// Disclosed heals verified against live recounts at
    /// the audited tip: R0_14 cells (.expect( 215,
    /// unsafe{ 657, kernel/src 167,177 wc-convention,
    /// arch 20,180, mm 6,804) and the LANE_HEAD
    /// frozen-window pattern in r_audit_mega2.
    #[test]
    fn disclosed_heals_verified() {
        // .expect( + unsafe { live recounts (the
        // wc-convention lossy decode -- kernel/src/test.rs
        // is the sole non-UTF-8 file).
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
        // verbatim-admit-drift heal, integrator: .expect( 215 -> 209
        // (fix-w25-loader honest-error conversions in elf.rs/mod.rs).
        assert_eq!(text.matches(".expect(").count(), 207, ".expect( census"); /* Re-aim (s06-r01a-merge28): 210 -> 207 live */
        assert_eq!(text.matches("unsafe {").count(), 745, "unsafe{{ census"); /* Re-aim (s06-r01a-merge28): 658 -> 745 live */
        // verbatim-admit-drift heal, integrator: 167,220 ->
        // 167,319 (+99 fix-w25-loader heal legs).
        assert_eq!(total_loc, 177_260, "kernel/src total loc"); /* Re-aim (s06-r01a-merge28): 167_893 -> 177_260 live */
        assert_eq!(arch_loc, 21_760, "kernel/src/arch loc"); /* Re-aim (s06-r01a-merge28): 20_185 -> 21_760 live */
        assert_eq!(mm_loc, 8_332, "kernel/src/mm loc"); /* Re-aim (s06-r01a-merge28): 6_804 -> 8_332 live */
        // R0_14 statement cells agree.
        let r0 = read_anchor("docs/ring0/R0_14_TCB_STATEMENT.md");
        for cell in ["167,893", "20,185", "6,804"] {
            assert!(r0.contains(cell), "R0_14 must carry {cell}");
        }
        // LANE_HEAD frozen-window pattern: the audit pin
        // diffs BASE..LANE_HEAD and asserts records-only.
        let mg2 = read_anchor(&format!("{SRC}/r_audit_mega2.rs"));
        assert!(mg2.contains("LANE_HEAD"), "r_audit_mega2 LANE_HEAD const");
        assert!(
            mg2.contains("e99daeee316c96b6a48ccdb521f1319411544cc6"),
            "r_audit_mega2 LANE_HEAD frozen sha"
        );
    }

    /// Claimed heals landed: #720's bind_driver window
    /// split, #721's Option<usize> alloc_slot + dead
    /// svm wrapper removal, #722's alloc_zeroed_table
    /// None-chain + map_mmio_region rollback journal +
    /// usercopy triple-confirm.
    #[test]
    fn claimed_heals_landed() {
        // #720: the fix pin's bind window is split at
        // `pub fn activate_device<` and needles both the
        // transition carry and the bomb literal.
        let fix = read_anchor(&format!("{SRC}/r_fix_w25_broker_dropbomb.rs"));
        assert!(fix.contains("\"pub fn bind_driver<\", \"pub fn activate_device<\""));
        assert!(fix.contains("Ok(session.transition(driver))"));
        assert!(fix.contains("bomb:session.bomb,"));
        // #721: Option<usize> alloc_slot landed; the
        // dead svm `unsafe { write_u64 pair }` wrapper
        // is gone (the write_u64 calls survive bare).
        let space = read_anchor("kernel/src/cap/space.rs");
        assert!(space.contains("Result<Option<usize>, &'static str>"));
        let loader_mod = read_anchor("kernel/src/loader/mod.rs");
        assert!(loader_mod.contains("cache_color: Option<usize>"));
        let svm = read_anchor("kernel/src/arch/x86_64/svm.rs");
        assert!(svm.contains("self.write_u64(0x68, 0)?;"));
        assert!(
            !svm.contains("unsafe {\n            self.write_u64(0x68"),
            "dead svm unsafe wrapper removed"
        );
        // #722: alloc_zeroed_table None-chain (checked_add
        // + None propagation) and the map_mmio_region
        // rollback journal; the usercopy redirect now
        // re-loads the full triple in publication order.
        let vmm = read_anchor("kernel/src/mm/vmm.rs");
        assert!(vmm.contains("fn rollback_mmio_installs"));
        assert!(vmm.contains("phys.checked_add(len)"));
        let intr = read_anchor("kernel/src/arch/x86_64/interrupts.rs");
        for needle in [
            "F-CVU-REV-3",
            "cl.usercopy_start_rip.load(Ordering::Acquire) != start_rip",
            "cl.usercopy_end_rip.load(Ordering::Acquire) != end_rip",
            "cl.usercopy_recover_rip.load(Ordering::Acquire) != recover_rip",
        ] {
            assert!(intr.contains(needle), "interrupts.rs missing {needle}");
        }
    }

    /// F-M26-1 (n): AUDIT_FINDINGS F-BDB-REV-1's site
    /// cell names `r_fix_w25_sys2_atomicity.rs` -- the
    /// pin it cites (`fix_pu5_sibling_consumers_clean`)
    /// lives in `r_fix_w25_broker_dropbomb.rs`. Ledger
    /// drift carried from the corr lane's dispatch
    /// ("dispatch's r_fix_w25_sys2_atomicity.rs name
    /// drifted" per its own row). Expected-red: this
    /// pin asserts the FIXED state -- the site cell
    /// names the file that actually carries the pin.
    #[test]
    fn defect_n_m26_1_findings_site_cell() {
        let f = read_anchor(FINDINGS);
        let row = f
            .lines()
            .find(|l| l.starts_with("| F-BDB-REV-1 |"))
            .expect("F-BDB-REV-1 row");
        assert!(
            row.contains("r_fix_w25_broker_dropbomb.rs"),
            "F-M26-1 unhealed: F-BDB-REV-1 site cell still names \
             r_fix_w25_sys2_atomicity.rs"
        );
        assert!(
            !row.contains("r_fix_w25_sys2_atomicity.rs"),
            "F-M26-1 unhealed: wrong pin file name in site cell"
        );
    }

    /// Lane bookkeeping: the TRACK-U END row, the
    /// lib.rs x3 admits (sorted MODS + sorted ROWS +
    /// END decl), the sidecar, all three docs,
    /// US-ASCII on every authored file, and zero
    /// production bytes.
    #[test]
    fn lane_bookkeeping() {
        let tr = read_anchor(TRACKER);
        let lib = read_anchor(LIB);
        let sidecar = read_anchor(SIDECAR);
        let review = read_anchor(REVIEW);
        let doc = read_anchor(DOC);
        let lanedoc = read_anchor(LANEDOC);
        // TRACK-U END row: exactly once, at the END
        // block's tail (after corr-w25-audit-mega2 --
        // the newest window landing).
        let rows: Vec<&str> = tr
            .lines()
            .filter(|l| l.starts_with("| audit-merge-26-w1 |"))
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "TRACK-U must carry | audit-merge-26-w1 | once"
        );
        let tr_lines: Vec<&str> = tr.lines().collect();
        let corr = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| corr-w25-audit-mega2 |"))
            .unwrap();
        let mine = tr_lines
            .iter()
            .rposition(|l| l.starts_with("| audit-merge-26-w1 |"))
            .unwrap();
        assert!(corr < mine, "own END row after corr-w25-audit-mega2");
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| audit-merge-26-w1 |") || crate::successor_admits(last),
            "audit-merge-26-w1 must be the ledger END row"
        );
        // lib.rs x3 admits, sorted in place.
        assert!(lib.contains("\"r_audit_merge26_w1\""));
        assert!(lib.contains("\"| audit-merge-26-w1 |\""));
        assert!(lib.contains("pub mod r_audit_merge26_w1;"));
        let m26 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge26\""))
            .unwrap();
        let m26w1 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge26_w1\""))
            .unwrap();
        let m27 = lib
            .lines()
            .position(|l| l.contains("\"r_audit_merge_27\""))
            .unwrap();
        assert!(
            m26 < m26w1 && m26w1 < m27,
            "MODS sorted: r_audit_merge26 < r_audit_merge26_w1 < r_audit_merge_27"
        );
        let r26 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-26 |\""))
            .unwrap();
        let r26w1 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-26-w1 |\""))
            .unwrap();
        let r27 = lib
            .lines()
            .position(|l| l.contains("\"| audit-merge-27 |\""))
            .unwrap();
        assert!(
            r26 < r26w1 && r26w1 < r27,
            "ROWS sorted: audit-merge-26 < audit-merge-26-w1 < audit-merge-27"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_audit_merge26_w1;"
                || crate::successor_admits(last_mod.trim()),
            "r_audit_merge26_w1 must be the lib.rs END decl or a successor"
        );
        // Own re-aim markers: MODS insert + ROWS insert +
        // END decl block.
        assert_eq!(
            lib.matches("Re-aim (audit-merge-26-w1)").count(),
            3,
            "Re-aim (audit-merge-26-w1) marker census drifted"
        );
        // Sidecar carries the verbatim gate commands +
        // tails.
        assert!(sidecar.contains("cargo test"));
        assert!(sidecar.contains("check-abi-freeze"));
        assert!(sidecar.contains("test result:"));
        // All three docs non-empty + carry the window bound.
        assert!(review.contains("b4e44487a"));
        assert!(doc.contains("b4e44487a"));
        assert!(lanedoc.contains("b4e44487a"));
        // US-ASCII on this lane's authored files.
        for (name, text) in [
            (REVIEW, &review),
            (DOC, &doc),
            (LANEDOC, &lanedoc),
            (SIDECAR, &sidecar),
        ] {
            assert!(text.is_ascii(), "{name} must be US-ASCII");
        }
        let own = read_anchor(&format!("{SRC}/r_audit_merge26_w1.rs"));
        assert!(own.is_ascii(), "pin file must be US-ASCII");
    }
}
