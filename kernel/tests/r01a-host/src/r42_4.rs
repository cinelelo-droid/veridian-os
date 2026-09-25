//! Phase 42.4 (p42/4-boundary) — the 1.0 boundary statement structural
//! pins (doc): the published three lists hold their discipline — every
//! supported cell's `path :: needle` cite resolves (the pin greps the
//! cited log/pin/doc file); every gated cell names class + park; the
//! gate audit's §5 live-carried set lands verbatim inside the gated
//! list (§4.3's verification table maps every row to a G-cell or a
//! discharged record); the refused cites resolve to normative text; the
//! in-flight set is recorded, never done; sidecar fields; ledger row
//! at END.
//!
//! BOUND (P42-R7): pins assert the *documented* boundary — cells, cites,
//! dispositions — never a runtime posture. A resolved cite is evidence
//! presence, never a support upgrade (P42-R3/P42-R6 verbatim).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const DOC: &str = "docs/ring0/R0_14_BOUNDARY_1.0.md";
    const PLAN: &str = "PLAN-PHASE42.md";
    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-4-boundary.cmd.txt";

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

    /// Parse a markdown table into data rows: `|`-prefixed lines split on
    /// `|`; header/separator rows dropped.
    fn table_rows(sec: &str) -> Vec<Vec<String>> {
        sec.lines()
            .map(str::trim)
            .filter(|l| l.starts_with('|'))
            .filter(|l| !l.contains("---"))
            .map(|l| {
                l.trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect::<Vec<String>>()
            })
            .collect()
    }

    /// Parse `path :: needle · needle` cite chains: a backticked span
    /// followed by a ` :: ` gap starts a chain — the span before `::` is
    /// the path, the span after is its first needle; `·`-joined spans
    /// extend the current chain; any other gap breaks it.
    fn cites(text: &str) -> Vec<(String, String)> {
        let mut spans: Vec<String> = Vec::new();
        let mut gaps: Vec<String> = Vec::new();
        let mut rest = text;
        loop {
            match rest.find('`') {
                None => break,
                Some(i) => {
                    gaps.push(rest[..i].to_string());
                    let after = &rest[i + 1..];
                    match after.find('`') {
                        None => break,
                        Some(j) => {
                            spans.push(after[..j].to_string());
                            rest = &after[j + 1..];
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        let mut cur: Option<String> = None;
        for (i, sp) in spans.iter().enumerate() {
            let gap = gaps[i].trim();
            if i > 0 && gap.contains("::") {
                cur = Some(spans[i - 1].clone());
                out.push((spans[i - 1].clone(), sp.clone()));
            } else if gap.contains('·') {
                if let Some(p) = &cur {
                    out.push((p.clone(), sp.clone()));
                }
            } else {
                cur = None;
            }
        }
        out
    }

    /// A cite resolves: the path exists on this tree and its text
    /// contains the needle.
    fn assert_cites_resolve(sec: &str, where_: &str) {
        let pairs = cites(sec);
        assert!(!pairs.is_empty(), "{where_}: no cites parsed");
        for (path, needle) in &pairs {
            let p = anchor_path(path);
            assert!(p.exists(), "{where_}: cite path missing: {path}");
            assert!(p.is_file(), "{where_}: cite path is a dir: {path}");
            let text =
                std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{where_}: {path}: {e}"));
            assert!(
                text.contains(needle.as_str()),
                "{where_}: {path} missing needle `{needle}`"
            );
        }
    }

    fn ledger() -> String {
        let plan = read_anchor(PLAN);
        plan.split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("\n## ")
            .next()
            .expect("ledger body empty")
            .to_string()
    }

    /// The boundary doc exists and carries its authority block.
    #[test]
    fn boundary_doc_present() {
        let doc = read_anchor(DOC);
        for s in [
            "PUBLISHED — Phase 42.4",
            "p42/4-boundary",
            "P42-R6",
            "P42-R3",
            "P42-R1",
            "supported-under-emulation",
            "TRACK-U-NATIVE-USERLAND.md",
            "e0173081",
            "0da5006",
            "never silently upgrades",
        ] {
            assert!(doc.contains(s), "boundary doc header missing: {s}");
        }
    }

    /// §3 is exactly the six supported cells S-1..S-6 in order — the
    /// plan row's six claimed classes, nothing more.
    #[test]
    fn supported_cells_count_and_ids() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 3. SUPPORTED", "## 4. GATED");
        let ids: Vec<String> = table_rows(sec)
            .iter()
            .filter_map(|r| r.first().map(|c| c.trim_matches('*').to_string()))
            .filter(|id| id.starts_with("S-"))
            .collect();
        assert_eq!(
            ids,
            vec!["S-1", "S-2", "S-3", "S-4", "S-5", "S-6"],
            "supported list is not exactly S-1..S-6"
        );
    }

    /// Every supported cell's cite resolves — `path :: needle` grep.
    #[test]
    fn every_supported_cite_resolves() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 3. SUPPORTED", "## 4. GATED");
        assert_cites_resolve(sec, "S3");
    }

    /// Every gated cell names class + park — the §4.1 rows are exactly
    /// G-1..G-15 in order, each with a non-empty class column and a park
    /// column carrying at least one resolvable backticked path or an
    /// owner/venue phrase.
    #[test]
    fn gated_cells_name_class_and_park() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "### 4.1 The gated cells", "### 4.2");
        let rows = table_rows(sec);
        let ids: Vec<String> = rows
            .iter()
            .filter_map(|r| r.first().map(|c| c.trim_matches('*').to_string()))
            .filter(|id| id.starts_with("G-"))
            .collect();
        let expect: Vec<String> = (1..=15).map(|i| format!("G-{i}")).collect();
        assert_eq!(ids, expect, "gated list is not exactly G-1..G-15");
        for row in &rows {
            if row.len() < 4 || !row[0].starts_with("**G-") {
                continue;
            }
            let (id, class, park) = (row[0].trim(), row[2].trim(), row[3].trim());
            assert!(!class.is_empty(), "{id}: empty class column");
            let mut backticked = Vec::new();
            let mut rest = park;
            while let Some(i) = rest.find('`') {
                let after = &rest[i + 1..];
                match after.find('`') {
                    None => break,
                    Some(j) => {
                        backticked.push(after[..j].to_string());
                        rest = &after[j + 1..];
                    }
                }
            }
            let resolves = backticked.iter().any(|t| anchor_path(t).exists());
            let owner_named = park.contains("Owner:")
                || park.contains("owner")
                || park.contains("42.5")
                || park.contains("42.6")
                || park.contains("iommu-program")
                || park.contains("the architect");
            assert!(
                resolves || owner_named,
                "{id}: park names neither a resolvable path nor an owner: {park}"
            );
        }
    }

    /// Disjointness direction one — the gate audit's §5 live-carried set
    /// lands verbatim inside the gated list, and §4.3's verification
    /// table maps every row to a G-cell or a discharged record.
    #[test]
    fn carried_set_subset_of_gated() {
        let audit = read_anchor(AUDIT);
        assert!(audit.contains("## 5."), "gate audit missing §5");
        let doc = read_anchor(DOC);
        let sec4 = section(&doc, "## 4. GATED", "## 5. REFUSED");
        // The audit §5 live-carry needle set — every open / in-flight /
        // named-bound row verbatim.
        const CARRIED: &[&str] = &[
            "m-38-2",
            "vbridge",
            "G-19-1",
            "G-19-2b",
            "A-18-a/c",
            "F-8",
            "s5.1-ir",
            "36-K2",
            "F-15",
            "XCPU-7",
            "L-IRQ-1",
            "LAST_SWITCHED_OUT",
            "37-HW",
            "38-HW",
            "67–69",
            "72/78–79",
            "cap type 12",
            "F-39-2-A",
            "F-39-2-B",
            "MissingInvariantTsc",
            "G-corr-3",
            "Track-U residual",
            "Track-G REVISE",
            "tools/release.sh",
            "OwningRoot",
            "DQ-27-8",
            "F-13",
            "28.6",
            "F-30-05-3",
            "31.2",
            "31.3",
            "n-31-6",
            "forced-exit",
            "I.3B",
            "25.12",
            "24.7",
            "n-32",
            "n-34",
            "claim-window",
            "LDD-bridge oracle",
            "A-30-1",
            "A-37-1",
            "virtio_dma_unmap",
            "PI default-profile",
            "R0.2B",
            "SmolLM2",
            "EVIDENCE_PASS-RESET",
        ];
        for needle in CARRIED {
            assert!(
                sec4.contains(needle),
                "audit live-carry `{needle}` absent from the gated list"
            );
        }
        // §4.3's verification table — every row maps to a G-cell that
        // exists in §4.1, or a discharged record.
        let sec43 = section(&doc, "### 4.3", "## 5. REFUSED");
        for row in &table_rows(sec43) {
            if row.len() < 3 || row[0].contains("§5") {
                continue;
            }
            let cell = row[2].trim();
            assert!(
                cell.contains("G-") || cell.contains("discharged") || cell.contains("record"),
                "§4.3 row maps to neither a gated cell nor a record: {cell}"
            );
            for tok in cell.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                if tok.starts_with("G-") && tok.len() <= 4 {
                    assert!(
                        sec4.contains(&format!("**{tok}**")),
                        "§4.3 maps to {tok} but §4.1 has no such cell"
                    );
                }
            }
        }
    }

    /// Disjointness direction two — the three lists never bleed into
    /// each other: no S-subject reappears gated, no G/R row id appears
    /// in §3, no S/G row id in §5.
    #[test]
    fn lists_are_disjoint() {
        let doc = read_anchor(DOC);
        let sec3 = section(&doc, "## 3. SUPPORTED", "## 4. GATED");
        let sec4 = section(&doc, "## 4. GATED", "## 5. REFUSED");
        let sec5 = section(&doc, "## 5. REFUSED", "## 6. The disjointness");
        for row in &table_rows(sec3) {
            if let Some(id) = row.first() {
                assert!(
                    !id.contains("**G-") && !id.contains("**R-"),
                    "gated/refused id inside §3: {id}"
                );
            }
        }
        for row in &table_rows(sec4) {
            if let Some(id) = row.first() {
                assert!(
                    !id.contains("**S-") && !id.contains("**R-"),
                    "supported/refused id inside §4: {id}"
                );
            }
        }
        for row in &table_rows(sec5) {
            if let Some(id) = row.first() {
                assert!(
                    !id.contains("**S-") && !id.contains("**G-"),
                    "supported/gated id inside §5: {id}"
                );
            }
        }
        // The discipline's sentences carried verbatim.
        for s in [
            "supported cell never appears in the gated list",
            "flagged for the architect",
            "No such item was found this lane",
        ] {
            assert!(doc.contains(s), "disjointness sentence missing: {s}");
        }
    }

    /// Every refused cite resolves to its normative text.
    #[test]
    fn refused_cites_resolve_to_normative_text() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 5. REFUSED", "## 6. The disjointness");
        // §5 is exactly R-1..R-6.
        let ids: Vec<String> = table_rows(sec)
            .iter()
            .filter_map(|r| r.first().map(|c| c.trim_matches('*').to_string()))
            .filter(|id| id.starts_with("R-"))
            .collect();
        assert_eq!(
            ids,
            vec!["R-1", "R-2", "R-3", "R-4", "R-5", "R-6"],
            "refused list is not exactly R-1..R-6"
        );
        assert_cites_resolve(sec, "S5");
    }

    /// §2 carries the matrix's evidence classes verbatim — the seven
    /// class tokens the whole doc's grammar depends on.
    #[test]
    fn evidence_classes_verbatim() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 2. The cell grammar", "## 3. SUPPORTED");
        for s in [
            "**T**",
            "**H**",
            "**K**",
            "**HW**",
            "**HV**",
            "**named**",
            "**no vendor twin**",
        ] {
            assert!(sec.contains(s), "evidence class missing verbatim: {s}");
        }
        // Dispositions named.
        for s in ["open", "in flight", "named bound", "record-only"] {
            assert!(sec.contains(s), "disposition missing: {s}");
        }
    }

    /// The 39.2 cycle's findings record LANDED — F-39-2-A + F-39-2-B
    /// named with their merge commit inside the gated section.
    #[test]
    fn f39_findings_record_landed() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 4. GATED", "## 5. REFUSED");
        for s in ["F-39-2-A", "F-39-2-B", "b6dfa430", "LANDED"] {
            assert!(sec.contains(s), "39.2-corr record missing: {s}");
        }
    }

    /// The in-flight set is recorded verbatim, never resolved: G-corr-3
    /// and 42.3 appear in §4 as in-flight cells and never in §3.
    #[test]
    fn in_flight_recorded_verbatim() {
        let doc = read_anchor(DOC);
        let sec3 = section(&doc, "## 3. SUPPORTED", "## 4. GATED");
        assert!(
            !sec3.contains("G-corr-3") && !sec3.contains("release.sh"),
            "an in-flight lane leaked into the supported list"
        );
        let sec4 = section(&doc, "## 4. GATED", "## 5. REFUSED");
        for s in [
            "in flight",
            "G-corr-3",
            "42.3",
            "tools/release.sh",
            "RELEASE-1.0",
            "MANIFEST.sha256",
            "never pre-staged",
            "m-G3-5",
            "M-G3-1",
        ] {
            assert!(sec4.contains(s), "in-flight record missing: {s}");
        }
        // §4.1's last cell is the in-flight row.
        assert!(sec4.contains("**G-15**"), "the in-flight cell absent");
    }

    /// The sidecar's run-record exists at the convention path and
    /// carries the lane's field set verbatim.
    #[test]
    fn sidecar_fields_present() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r42-4-boundary",
            "p42/4-boundary",
            "timestamp=",
            "runner=",
            "base=",
            "branch=",
            "commits=",
            "scope_walked",
            "lists_counts",
            "carried_set_subset",
            "flags",
            "never_touched",
            "e0173081",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }

    /// The 42.4 ledger row lands at the ledger's END — only the phase's
    /// later rows (42.5..42.6, 42-rev) may ever follow it, never another
    /// phase's.
    #[test]
    fn ledger_row_42_4_at_end() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.4 |") )
            .expect("ledger missing the 42.4 row");
        for s in ["done", "phase42 42.4:", "R0_14_BOUNDARY_1.0.md"] {
            assert!(row.contains(s), "the 42.4 ledger row missing: {s}");
        }
        let tail_after = ledger.split("| 42.4 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id.trim(),
                    "42.5" | "42.6" | "42-rev" | "42-corr" | "ARCHITECT" | "Architect"
                ) || row_id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.4's: {row_id}"
            );
        }
    }
}
