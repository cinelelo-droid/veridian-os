//! Phase 42.5 (p42/5-direction) — the post-1.0 direction note
//! structural pins (doc): the roadmap's verbatim list lands with every
//! item named + its prerequisite + candidate venue; the frozen-reserved
//! ABI set is cited verbatim; every `carried-into-1.x` audit row lands
//! in the venue table (name-diff empty); the Track-G continuation and
//! the Track-U residual set ride at branch state; the roadmap's
//! "deliberately does not do" list is carried verbatim as 1.x's
//! refusals-until-amended; the in-flight lanes are recorded, never
//! pre-staged; sidecar fields; ledger row at END.
//!
//! BOUND (P42-R7): pins assert the *documented* direction — items,
//! prerequisites, venues — never a schedule or a promise. The honesty
//! bar is pinned as phrasing: rows name prerequisites and candidate
//! venues, never promises.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const DOC: &str = "docs/ring0/R0_14_DIRECTION_1.X.md";
    const PLAN: &str = "PLAN-PHASE42.md";
    const AUDIT: &str = "docs/ring0/R0_14_GATE_AUDIT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-5-direction.cmd.txt";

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

    /// The direction doc exists and carries its authority block + the
    /// honesty bar phrasing — prerequisite/venue words, never promises.
    #[test]
    fn direction_doc_present() {
        let doc = read_anchor(DOC);
        for s in [
            "PUBLISHED — Phase 42.5",
            "p42/5-direction",
            "P42-R1",
            "P42-R3",
            "DQ-42-4",
            "DQ-42-5",
            "bb45b734",
            "never promises",
            "first 1.x amendment candidate",
            "when a phase consumes it",
            "refusals-until-amended",
            "never pre-staged",
        ] {
            assert!(doc.contains(s), "direction doc missing: {s}");
        }
    }

    /// §2 is exactly the roadmap's four verbatim-list items D-1..D-4 in
    /// order — each row's prerequisite and candidate-venue cells are
    /// non-empty (the row's own commitment-free shape).
    #[test]
    fn verbatim_list_items_with_prerequisites() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 2. The roadmap", "## 3. The carried-into-1.x");
        let rows = table_rows(sec);
        let ids: Vec<String> = rows
            .iter()
            .filter_map(|r| r.first().map(|c| c.trim_matches('*').to_string()))
            .filter(|id| id.starts_with("D-"))
            .collect();
        assert_eq!(
            ids,
            vec!["D-1", "D-2", "D-3", "D-4"],
            "§2 is not exactly D-1..D-4"
        );
        // The roadmap's verbatim names, each in its own row.
        for s in [
            "SharedFrame (GPA-scoped model access)",
            "Multi-vCPU guests",
            "Audio",
            "Second LDD instance",
        ] {
            assert!(sec.contains(s), "§2 missing verbatim-list item: {s}");
        }
        // Every D-row: prerequisite (col 2) + venue (col 3) non-empty.
        for row in &rows {
            if row.len() < 4 || !row[0].starts_with("**D-") {
                continue;
            }
            let (id, prereq, venue) = (row[0].trim(), row[2].trim(), row[3].trim());
            assert!(prereq.len() > 20, "{id}: prerequisite cell empty/thin");
            assert!(venue.len() > 10, "{id}: venue cell empty/thin");
        }
    }

    /// The frozen-reserved set is cited verbatim — cap type 12 and rows
    /// 67–69/72/78–79 stay frozen-reserved in 1.0; A-30-1/A-37-1
    /// named-not-consumed; the DQ-31-3 trigger recorded unmet.
    #[test]
    fn frozen_reserved_set_verbatim() {
        let doc = read_anchor(DOC);
        for s in [
            "cap type `12`",
            "67–69/72/78–79",
            "frozen-reserved",
            "A-30-1 `SYS_VCPU_SREGS` @72",
            "A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67",
            "named-not-consumed",
            "DQ-31-3",
            "first K-capable phase",
            "keep-reserved verbatim",
            "Amendment gate",
        ] {
            assert!(doc.contains(s), "frozen-reserved record missing: {s}");
        }
    }

    /// Every `carried-into-1.x` row in the gate audit lands in §3 —
    /// the name-diff is empty in both directions: the audit's carried
    /// names are exactly §3's first-column names.
    #[test]
    fn carried_1x_rows_landed_name_diff_empty() {
        let audit = read_anchor(AUDIT);
        // Collect every audit table row whose any cell carries the
        // `carried-into-1.x` verdict; the row's first cell is the name.
        let mut carried: Vec<String> = Vec::new();
        for row in table_rows(&audit) {
            if row.iter().any(|c| c.contains("carried-into-1.x")) {
                let name = row[0].trim_matches('*').to_string();
                if !carried.contains(&name) {
                    carried.push(name);
                }
            }
        }
        carried.sort();
        assert_eq!(
            carried.len(),
            6,
            "audit carried-into-1.x set is not six rows: {carried:?}"
        );
        let doc = read_anchor(DOC);
        let sec3 = section(&doc, "## 3. The carried-into-1.x", "## 4. The Track-G");
        let mut landed: Vec<String> = table_rows(sec3)
            .iter()
            .filter_map(|r| r.first().map(|c| c.trim_matches('*').to_string()))
            .filter(|id| id.starts_with("R0."))
            .collect();
        landed.sort();
        assert_eq!(
            landed, carried,
            "name-diff non-empty — §3 rows {landed:?} vs audit carried {carried:?}"
        );
        // Each landed row names its venue cell (col 2) non-empty.
        for row in &table_rows(sec3) {
            if row.len() < 3 || !row[0].starts_with("**R0.") {
                continue;
            }
            assert!(
                row[2].trim().len() > 5,
                "{}: venue cell empty",
                row[0].trim()
            );
        }
    }

    /// The Track-G continuation at branch state — the REVISE owners
    /// (G-corr / G-corr-2 landed, G-corr-3 in flight), the SmolLM2 bound,
    /// MAX_CDT_NODES kept, the namespace bound, the v2 window, the
    /// tool-use v1 alphabet + its honest bound.
    #[test]
    fn track_g_continuation_at_branch_state() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 4. The Track-G", "## 5. The Track-U");
        for s in [
            "G-corr",
            "G-corr-2",
            "G-corr-3",
            "in flight",
            "M-G3-1",
            "m-G3-5",
            "ASCR",
            "M-G2-1",
            "~110-min",
            "timeout_s=3600",
            "EVIDENCE_PASS-RESET",
            "MAX_CDT_NODES=2048",
            "assist_history_<sid>",
            "ASSIST_VERSION = 2",
            "[1, 2]",
            "ls, cat, lookup, ps, status",
            "TOOL_BUDGET=4",
            "TOOL_LIVE tag=prose",
            "260k-class",
            "K-parked",
        ] {
            assert!(sec.contains(s), "Track-G row missing at branch state: {s}");
        }
        // The G-corr-3 in-flight record — named owner, never claimed done.
        assert!(
            sec.contains("no `ai/g-corr-3`") || sec.contains("never pre-staged"),
            "G-corr-3's branch state is not recorded verbatim"
        );
    }

    /// The Track-U residual set — every post-U10 carry with owner/venue.
    #[test]
    fn track_u_residual_set() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 5. The Track-U", "## 6. The refusals");
        for s in [
            "R-U-4",
            "R-U-7",
            "in-init",
            "n-U-2",
            "generation/epoch tag",
            "bounded-stale",
            "MAX_CDT_NODES=2048",
            "IPC_TIMEOUT_ARMED",
            "bulk-read",
        ] {
            assert!(sec.contains(s), "Track-U residual missing: {s}");
        }
    }

    /// The roadmap's "deliberately does not do" list carried verbatim —
    /// 1.x's refusals-until-amended, six bullets + DQ-RM-6 verbatim.
    #[test]
    fn refusal_list_carried_verbatim() {
        let doc = read_anchor(DOC);
        let sec = section(&doc, "## 6. The refusals", "## 7. Findings");
        for s in [
            "Write any new native device driver (R-RM-1)",
            "Write Linux kernel code; only `vbridge` in userland (R-31-2)",
            "Put device models, virtqueues or PCI knowledge into Ring 0 beyond",
            "Claim hardware support from TCG or KVM runs",
            "Rewrite ratified contracts in place",
            "Replace the per-phase `PLAN-PHASE<N>.md` discipline",
            "the roadmap parks, never skips",
        ] {
            assert!(sec.contains(s), "refusal not carried verbatim: {s}");
        }
    }

    /// Every `path :: needle` cite in the document resolves at lane HEAD.
    #[test]
    fn all_cites_resolve() {
        let doc = read_anchor(DOC);
        assert_cites_resolve(&doc, "direction-doc");
    }

    /// The in-flight set is recorded verbatim at branch state — G-corr-3
    /// and 42.3 named with their file sets, never marked done.
    #[test]
    fn in_flight_recorded_never_done() {
        let doc = read_anchor(DOC);
        for s in [
            "in flight",
            "G-corr-3",
            "42.3",
            "tools/release.sh",
            "RELEASE-1.0",
            "MANIFEST.sha256",
            "never pre-staged",
            "never claimed done",
        ] {
            assert!(doc.contains(s), "in-flight record missing: {s}");
        }
    }

    /// The sidecar's run-record exists at the convention path and
    /// carries the lane's field set verbatim.
    #[test]
    fn sidecar_fields_present() {
        let path = anchor_path(SIDECAR);
        assert!(path.exists(), "missing sidecar {SIDECAR}");
        let text = std::fs::read_to_string(path).expect("sidecar unreadable");
        for s in [
            "r42-5-direction",
            "p42/5-direction",
            "timestamp=",
            "runner=",
            "base=",
            "branch=",
            "commits=",
            "scope_walked",
            "lists_counts",
            "name_diff",
            "flags",
            "never_touched",
            "bb45b734",
        ] {
            assert!(text.contains(s), "sidecar missing `{s}`");
        }
    }

    /// The 42.5 ledger row lands at the ledger's END — only the phase's
    /// later rows (42.6, 42-rev) may ever follow it, never another
    /// phase's.
    #[test]
    fn ledger_row_42_5_at_end() {
        let ledger = ledger();
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.5 |") )
            .expect("ledger missing the 42.5 row");
        for s in ["done", "phase42 42.5:", "R0_14_DIRECTION_1.X.md"] {
            assert!(row.contains(s), "the 42.5 ledger row missing: {s}");
        }
        let tail_after = ledger.split("| 42.5 |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    row_id.trim(),
                    "42.6" | "42-rev" | "42-corr" | "ARCHITECT" | "Architect"
                ) || row_id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.5's: {row_id}"
            );
        }
    }
}
