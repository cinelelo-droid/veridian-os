//! Phase 41.5 (p41/5-matrix) — the published matrix + dispositions +
//! doc tails (doc+H): structural pins over
//! `docs/ring0/R0_13_PLATFORM_MATRIX.md`, the Tier rows in
//! `HARDWARE_SUPPORT_POLICY.md`, the `HYPERVISOR_STATE`/`IOMMU_STATE`
//! status tails, the re-dispositioned carries table, and the ledger
//! row + sidecar.
//!
//! BOUND (P41-R1/R3/R4): the pins assert the *documented* matrix —
//! every cell evidenced (log/pin cited) or named
//! `not run — gated on X` verbatim — never that a gated leg ran.
//! The Tier rows read the matrix only; no Tier 1 row exists.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const MATRIX: &str = "docs/ring0/R0_13_PLATFORM_MATRIX.md";
    const POLICY: &str = "docs/ring0/HARDWARE_SUPPORT_POLICY.md";
    const HYP: &str = "docs/ring0/HYPERVISOR_STATE.md";
    const IOMMU: &str = "docs/ring0/IOMMU_STATE.md";
    const PLAN: &str = "PLAN-PHASE41.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-5-matrix.cmd.txt";

    /// Slice the section between two markers.
    fn section<'a>(hay: &'a str, start_mark: &str, end_mark: &str) -> &'a str {
        let start = hay
            .find(start_mark)
            .unwrap_or_else(|| panic!("missing section {start_mark}"));
        let tail = &hay[start..];
        let end = tail
            .find(end_mark)
            .unwrap_or_else(|| panic!("missing section {end_mark}"));
        &tail[..end]
    }

    /// Slice from a marker to end of file.
    fn tail_from<'a>(hay: &'a str, start_mark: &str) -> &'a str {
        let start = hay
            .find(start_mark)
            .unwrap_or_else(|| panic!("missing section {start_mark}"));
        &hay[start..]
    }

    /// Parse a markdown table section into its data rows: each row is a
    /// Vec of cells with `|` delimiters (split on the space-padded
    /// delimiter — cells legitimately carry literal `|` inside
    /// backticks). Header/separator/label rows are dropped.
    fn table_rows(sec: &str) -> Vec<Vec<String>> {
        sec.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .map(|l| {
                l.trim_start_matches('|')
                    .trim_end_matches('|')
                    .trim()
                    .to_string()
            })
            .filter(|l| !l.is_empty() && !l.contains("---"))
            .map(|l| l.split(" | ").map(|c| c.trim().to_string()).collect())
            .filter(|cells: &Vec<String>| {
                !(cells[0].starts_with("Row")
                    || cells[0] == "Measure"
                    || cells[0] == "PG row"
                    || cells[0] == "Subject"
                    || cells[0] == "Deferral / finding")
            })
            .collect()
    }

    /// First-token classification: a cell counts under its leading
    /// token (a cell carrying a pin cite AND a gate counts under the
    /// leading token only).
    fn class(cell: &str) -> &'static str {
        let c = cell.trim().trim_start_matches('`').trim();
        if c.starts_with("H-verified contract parity") {
            "HV"
        } else if c.starts_with("T —") {
            "T"
        } else if c.starts_with("H —") {
            "H"
        } else if c.starts_with("not run") {
            "gated"
        } else if c.starts_with("no vendor twin") {
            "nvt"
        } else if c.starts_with("named") {
            "named"
        } else {
            "UNPARSED"
        }
    }

    fn matrix_rows() -> Vec<Vec<String>> {
        let m = read_anchor(MATRIX);
        let sec = section(
            &m,
            "## 4. The mechanism-fidelity matrix",
            "## 5. The parity-gap register",
        );
        table_rows(sec)
    }

    #[test]
    fn matrix_doc_exists_header_verbatim() {
        let meta = std::fs::metadata(anchor_path(MATRIX));
        assert!(meta.is_ok(), "docs/ring0/R0_13_PLATFORM_MATRIX.md is absent");
        let m = read_anchor(MATRIX);
        // The roadmap's exit text is quoted in the header, verbatim.
        for s in [
            "PUBLISHED — Phase 41.5",
            "\"matrix published; every cell either evidenced or named 'not run — gated on X'. No Tier 1 claim without both vendors on HW.\"",
            "TCG-SVM",
            "KVM-AMD",
            "KVM-Intel",
            "HW-AMD",
            "HW-Intel",
            "DQ-41-6(a)",
        ] {
            assert!(m.contains(s), "matrix header missing: {s}");
        }
    }

    #[test]
    fn matrix_sections_present() {
        let m = read_anchor(MATRIX);
        for s in [
            "### (a)", "### (b)", "### (c)", "### (d)", "### (e)", "### (f)",
            "### (g)", "### (h)", "### (i)", "### (j)", "### (k)", "### (l)",
            "### (m)",
            "## 5. The parity-gap register",
            "## 6. The roadmap",
            "## 7. Count summary",
            "## 8. What the matrix supports",
            "## 9. The honesty register",
        ] {
            assert!(m.contains(s), "matrix missing section {s}");
        }
    }

    #[test]
    fn matrix_cell_grammar() {
        // Every §4 row is label + exactly 5 column cells; every cell
        // starts with an allowed grammar token — no free text, no
        // empty cell, no silent claim.
        let rows = matrix_rows();
        assert!(!rows.is_empty(), "no §4 rows parsed");
        for row in &rows {
            assert_eq!(
                row.len(),
                6,
                "row has {} cells, expected 6: {}",
                row.len(),
                row[0]
            );
            for cell in &row[1..] {
                assert_ne!(
                    class(cell),
                    "UNPARSED",
                    "cell violates the cell grammar: {cell}"
                );
            }
        }
    }

    #[test]
    fn matrix_count_summary_matches() {
        let rows = matrix_rows();
        assert_eq!(rows.len(), 79, "the §4 row set is not the 79-row census set");
        let mut t = 0usize;
        let mut h = 0usize;
        let mut hv = 0usize;
        let mut gated = 0usize;
        let mut named = 0usize;
        let mut nvt = 0usize;
        for row in &rows {
            for cell in &row[1..] {
                match class(cell) {
                    "T" => t += 1,
                    "H" => h += 1,
                    "HV" => hv += 1,
                    "gated" => gated += 1,
                    "named" => named += 1,
                    "nvt" => nvt += 1,
                    other => panic!("unparsed class {other}"),
                }
            }
        }
        assert_eq!((t, h, hv, gated, named, nvt), (38, 10, 15, 267, 63, 2),
            "count drift: T{t} H{h} HV{hv} gated{gated} named{named} nvt{nvt}");
        // §7 records the same numbers (a stale summary fails here).
        let m = read_anchor(MATRIX);
        let s7 = section(&m, "## 7. Count summary", "## 8. What the matrix supports");
        for s in [
            "**79**", "**395**", "**63**", "267 (+ the 15 HV cells = **282 gated total**)",
            "38 T / 10 H / 17 gated / 14 named",
            "73 gated / 6 named",
            "27 gated / 15 HV / 35 named / 2 nvt",
            "75 gated / 4 named",
        ] {
            assert!(s7.contains(s), "§7 count summary missing: {s}");
        }
    }

    #[test]
    fn matrix_tcg_column_is_the_only_evidence() {
        // P41-R3: today TCG-SVM is the only evidenced column — no
        // other column may carry a T — or H — cell.
        for row in matrix_rows() {
            for cell in &row[2..] {
                assert!(
                    !matches!(class(cell), "T" | "H"),
                    "non-TCG column carries an evidenced cell: {cell}"
                );
            }
        }
    }

    #[test]
    fn matrix_column_gate_texts_verbatim() {
        for row in matrix_rows() {
            let (tcg, kamd, kint, hwa, hwi) =
                (&row[1], &row[2], &row[3], &row[4], &row[5]);
            if class(kamd) == "gated" {
                assert!(
                    kamd.contains("not run — gated on the K-AMD box"),
                    "K-AMD cell missing its gate text: {kamd}"
                );
            }
            if class(kint) == "gated" || class(kint) == "HV" {
                assert!(
                    kint.contains("not run — gated on Intel silicon"),
                    "K-Intel cell missing its gate text: {kint}"
                );
            }
            if class(hwa) == "gated" {
                assert!(
                    hwa.contains("not run — gated on the RX-7600 campaign box"),
                    "HW-AMD cell missing its gate text: {hwa}"
                );
            }
            if class(hwi) == "gated" {
                assert!(
                    hwi.contains("not run — gated on Intel silicon"),
                    "HW-Intel cell missing its gate text: {hwi}"
                );
            }
            if class(tcg) == "gated" {
                assert!(
                    tcg.contains("not run — gated on nrip-save"),
                    "TCG cell gated on an un-named gate: {tcg}"
                );
            }
        }
    }

    #[test]
    fn matrix_gated_cells_name_gates() {
        // Every gated cell anywhere names its gate (the cell grammar
        // is `not run — gated on X` — never a bare refusal).
        for row in matrix_rows() {
            for cell in &row[1..] {
                if class(cell) == "gated" {
                    assert!(
                        cell.contains("not run — gated on"),
                        "gated cell without its gate: {cell}"
                    );
                }
            }
        }
    }

    #[test]
    fn matrix_pg_register_18_rows() {
        let m = read_anchor(MATRIX);
        let s5 = section(&m, "## 5. The parity-gap register", "## 6. The roadmap");
        let rows = table_rows(s5);
        assert_eq!(rows.len(), 18, "§5 register is not 18 PG rows");
        for i in 1..=18usize {
            let code = format!("PG-41-1-{i}");
            assert!(s5.contains(&code), "register missing {code}");
        }
        // The no-vendor-twin records are register-named, not invented.
        assert!(s5.contains("no vendor twin") || s5.contains("PG-41-1-10"));
    }

    #[test]
    fn matrix_roadmap_grid_is_5x5() {
        let m = read_anchor(MATRIX);
        let s6 = section(&m, "## 6. The roadmap", "## 7. Count summary");
        let rows = table_rows(s6);
        assert_eq!(rows.len(), 5, "§6 roadmap grid is not 5 rows");
        let mut t = 0usize;
        let mut gated = 0usize;
        for row in &rows {
            assert_eq!(row.len(), 6, "§6 row not 5 columns: {}", row[0]);
            for cell in &row[1..] {
                match class(cell) {
                    "T" => t += 1,
                    "gated" => gated += 1,
                    other => panic!("§6 cell must be T or gated, got {other}: {cell}"),
                }
            }
        }
        assert_eq!(t, 2, "§6 TCG-SVM cells must be the two T cells");
        assert_eq!(gated, 23, "§6 gated count drifted");
    }

    #[test]
    fn matrix_no_vendor_twin_records() {
        // P41-R5: the roster's three no-vendor-twin legs record as
        // cells, never invented twins.
        let rows = matrix_rows();
        let nvt: Vec<&String> = rows
            .iter()
            .flat_map(|r| r[1..].iter())
            .filter(|c| class(c) == "nvt")
            .collect();
        assert_eq!(nvt.len(), 2, "§4 nvt cell count drifted");
        for c in &nvt {
            assert!(c.contains("PG-41-1-10") || c.contains("PG-41-1-15"),
                "nvt cell missing its PG record: {c}");
        }
    }

    #[test]
    fn matrix_honesty_register() {
        let m = read_anchor(MATRIX);
        let s9 = tail_from(&m, "## 9. The honesty register");
        for s in [
            "DQ-29-1's bound, verbatim",
            "MissingCapability(\"nrips\")",
            "no guest executes",
            "no VMX TCG leg exists",
            "r39-6-corr",
            "KI-5's floor, verbatim",
            "typed refusal observed",
            "never evidence",
            "closed-as-moot",
            "Zero Tier 1 rows anywhere",
            "Amendments consumed:** zero",
        ] {
            assert!(s9.contains(s), "honesty register missing: {s}");
        }
    }

    #[test]
    fn tier_rows_written_from_the_matrix_only() {
        let p = read_anchor(POLICY);
        let tail = tail_from(&p, "## Phase 41 — the platform matrix publishes");
        for s in [
            "from the matrix only",
            "No Tier 1 claim without both vendors on HW",
            "R0_13_PLATFORM_MATRIX.md",
            "not run — gated",
            "esperado compatível (bounded)",
            "experimental",
            "A Tier row never outlives its matrix",
        ] {
            assert!(tail.contains(s), "policy tail missing: {s}");
        }
        // No Tier 1 row: the tail never mints `**1 —` (Tier-1 tier cell).
        assert!(
            !tail.contains("**1 — implementado"),
            "a Tier-1 claim appeared in the Phase-41 section"
        );
        // The named Tiers are exactly the matrix-supported set.
        for s in [
            "AMD SVM/NPT mechanism | **2 — esperado compatível (bounded)**",
            "Intel VMX/EPT mechanism | **3 — experimental**",
            "Intel VT-d (emulated backend) | **2 — esperado compatível (bounded)**",
            "AMD-Vi | **3 — experimental**",
            "SMP / multi-AP | **3 — experimental**",
            "x2APIC | **3 / não suportado**",
        ] {
            assert!(tail.contains(s), "Tier row missing/mis-tiered: {s}");
        }
    }

    #[test]
    fn hypervisor_state_tail_landed() {
        let h = read_anchor(HYP);
        let tail = tail_from(&h, "## Phase-41 status note");
        for s in [
            "PLAN-PHASE41 41.5 — status text only",
            "R0_13_PLATFORM_MATRIX.md",
            "Matriz de paridade",
            "not run — gated on Intel silicon",
            "no silicon claim",
            "Historical evidence only",
            "ever_entered=false",
        ] {
            assert!(tail.contains(s), "HYPERVISOR_STATE tail missing: {s}");
        }
    }

    #[test]
    fn iommu_state_tail_landed() {
        let i = read_anchor(IOMMU);
        let tail = tail_from(&i, "## Atualização da Phase 41");
        for s in [
            "a matriz multiplataforma publicada (status; sem nova norma)",
            "R0_13_PLATFORM_MATRIX.md",
            "not run — gated",
            "HOLD permanece HOLD",
            "nenhum suporte de hardware",
            "PG-41-1-11",
            "QEMU/TCG",
        ] {
            assert!(tail.contains(s), "IOMMU_STATE tail missing: {s}");
        }
    }

    #[test]
    fn carries_table_all_marked() {
        let plan = read_anchor(PLAN);
        let table = section(&plan, "## Carries", "## Design questions");
        let rows = table_rows(table);
        assert!(rows.len() >= 19, "carries table shrank: {} rows", rows.len());
        for row in &rows {
            let last = row.last().expect("empty carries row");
            assert!(
                last.contains("Re-dispositioned at 41.5")
                    || last.contains("**Landed**")
                    || last.contains("Carried-to-owner")
                    || last.contains("Disposition per DQ-41-3 — landed")
                    // 41-ev re-aim: the lane's two appended rows carry
                    // its own discharge marker (the e5206a64
                    // convention — the next lane extends the set).
                    || last.contains("Discharged at 41-ev"),
                "carries row not re-dispositioned at 41.5: {}",
                row[0]
            );
        }
    }

    #[test]
    fn f40_1_5_owner_named_41_6() {
        let plan = read_anchor(PLAN);
        let table = section(&plan, "## Carries", "## Design questions");
        let row = table_rows(table)
            .into_iter()
            .find(|r| r[0].contains("F-40-1-5"))
            .expect("F-40-1-5 carry row absent");
        let last = row.last().unwrap();
        for s in [
            "Carried-to-owner: 41.6",
            "P42-R4(b) resolved",
            "0131c321",
            "post-freeze",
        ] {
            assert!(last.contains(s), "F-40-1-5 disposition missing: {s}");
        }
    }

    #[test]
    fn dq41_3_verdict_verbatim() {
        let plan = read_anchor(PLAN);
        let table = section(&plan, "## Carries", "## Design questions");
        let row = table_rows(table)
            .into_iter()
            .find(|r| r[0].contains("m-38-2"))
            .expect("m-38-2 carry row absent");
        let last = row.last().unwrap();
        // DQ-41-3(a) landed verbatim: the boundary recorded — mint
        // side (space.rs dma_scope && dma_covered) + corroborate side
        // (ddenv.rs/inventory.rs has_dma_scope-only reads) + the
        // amendment-class gate + the re-offer.
        for s in [
            "Disposition per DQ-41-3 — landed",
            "carried verbatim with the boundary recorded",
            "space.rs",
            "dma_scope().is_some() && dma_covered",
            "ddenv.rs",
            "inventory.rs",
            "has_dma_scope",
            "amendment-class",
            "re-offered",
        ] {
            assert!(last.contains(s), "DQ-41-3 verdict missing: {s}");
        }
    }

    #[test]
    fn ledger_row_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r41-5-matrix.cmd.txt sidecar is absent");
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 41.5 |") )
            .expect("ledger missing the 41.5 row");
        assert!(
            row.contains("done") && row.contains("phase41 41.5:"),
            "the 41.5 ledger row is incomplete: {row}"
        );
        // The row lands at the ledger's END — rows after it may only
        // be the phase's remaining content rows.
        let tail_after = ledger.split("| 41.5 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(row_id, "41.6" | "41-inv" | "41-corr" | "41-rev" | "41-ev"),
                "unexpected ledger row after 41.5's: {row_id}"
            );
        }
    }
}
