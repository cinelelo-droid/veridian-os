//! Phase 32.7 (p32/7-sweep): the carries + doc-tails sweep — the 31.9
//! analog, doc-only plus structural pins. `r32-k/NOTES.md` final form
//! verified (all parked legs present and labeled, the 31-rev n-31-1(i)
//! absorb appended), the PLAN-PHASE32 carries sweep (every open
//! finding re-dispositioned — incl. the previously unmarked
//! `containment_confirmed` row and the missing 31-rev findings row),
//! the `docs/ring0` status tails (Phase-31 closure + Phase-32
//! direction; the passthrough paragraph with SVM rows "host-gated (K)"
//! verbatim), the AD-3 R-LDD-5 status line ("vmm-enforced since Phase
//! 32" + the binding-order clarification), the committed config-write
//! histogram artifact, and the 31-rev hygiene absorbs. Read files,
//! assert structure — no behaviour execution (the r31_9 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    /// The K record is complete at 32.7 — every parked leg id present
    /// with its own section carrying the K-pending label, the runner
    /// delta and the two open items, and the sweep's absorb landed.
    #[test]
    fn r32_k_final_form_complete_and_absorb_landed() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        for leg in [
            "### K-1", "### K-2", "### K-3", "### K-4", "### K-5", "### 31-K1",
            "### 31-K2", "### 31-K3", "### 31-K4", "### 31-K5", "### 31-K6",
            "### 32-K1", "### 32-K2", "### 32-K3", "### 32-K4", "### 32-K5",
        ] {
            let at = notes
                .find(leg)
                .unwrap_or_else(|| panic!("r32-k/NOTES.md missing leg `{leg}`"));
            let section = notes[at..]
                .split("\n### ")
                .next()
                .unwrap_or_else(|| panic!("leg `{leg}` section truncated"));
            assert!(
                section.contains("K-pending"),
                "leg `{leg}` lost the K-pending label"
            );
        }
        for needle in [
            "this file is evidence",
            "verified final at **32.7**",
            // runner delta + the two open items (final-form surfaces)
            "-machine q35",
            "intel-iommu,intremap",
            "IOAPIC access-shape",
            "R-LDD-5",
            // the 32.7 absorb — 31-rev n-31-1(i) recorded in the K-leg
            // notes: doorbells not status-gated, dispatcher owns gating
            "32.7 absorb",
            "n-31-1(i)",
            "not\n  status-gated",
            "dispatcher owns",
            "NEEDS_RESET",
        ] {
            assert!(notes.contains(needle), "r32-k/NOTES.md missing `{needle}`");
        }
    }

    /// The carries sweep: every finding row carries a current,
    /// non-empty marked disposition — no open finding without one.
    #[test]
    fn carries_sweep_leaves_no_row_without_a_marked_disposition() {
        let plan = read_anchor("PLAN-PHASE32.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE32.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");
        let mut rows = 0usize;
        for line in carries.lines() {
            if !line.starts_with("| ") || line.starts_with("| G")
                || line.starts_with("| Deferral") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-") || line.starts_with("| G")
                || line.starts_with("|---")
            {
                continue;
            }
            rows += 1;
            let cells: Vec<&str> = line.split('|').collect();
            assert!(
                cells.len() >= 5,
                "carries row has no disposition cell: {line}"
            );
            let disposition = cells[3].trim();
            assert!(
                disposition.starts_with("**") && disposition.len() > 4,
                "carries row lacks a marked disposition: {line}"
            );
        }
        // the 13 plan rows + the 31-rev findings row added at 32.7
        assert_eq!(rows, 14, "carries table row count drifted: {rows}");
    }

    /// The named 32.7 dispositions landed: every open row re-marked
    /// "(confirmed at 32.7)", the previously unmarked
    /// `containment_confirmed` row now carries `**Left open**`, and the
    /// 31-rev findings row exists with its closes/absorbs named.
    #[test]
    fn carries_sweep_records_the_32_7_dispositions() {
        let plan = read_anchor("PLAN-PHASE32.md");
        for needle in [
            "**Done at 32.5** — carried verbatim into `kernel/logs/r32-k/NOTES.md`",
            "final form re-verified at 32.7",
            "confirmed at 32.7",
            "**Left open** — stays `false`",
            "**Parked** — trigger unmet (no K-capable phase yet",
            "**Phase-33 residuals**",
            "**Phase 36/39**",
            "| 31-rev findings",
            "**Closed at 31.10 / absorbed at 32.7**",
            "n-31-1(i)'s dispatcher-side expectation",
            "STORE_CHUNK",
            "kernel/logs/r32-{4,6}/",
        ] {
            assert!(
                plan.contains(needle),
                "PLAN-PHASE32.md carries missing `{needle}`"
            );
        }
    }

    /// The doc tails: the roadmap's Phase-31 closure row + Phase-32
    /// direction paragraph, and HYPERVISOR_STATE's passthrough
    /// paragraph — appends only, normative text untouched (the earlier
    /// tails still present).
    #[test]
    fn status_tails_record_phase_31_closure_and_phase_32_direction() {
        let roadmap = read_anchor("docs/ring0/RING0_ROADMAP.md");
        for needle in [
            "Phase-31 close-out and Phase-32 direction",
            "Phase 31 — the paravirtual-transport phase: CLOSED",
            "Phase 32 — the passthrough-mechanism phase",
            "vmm_smoke/src/pt/",
            "SYS_GMEM_MAP_IOMEM",
            "SYS_DEVICE_CFG",
            "kernel/logs/r32-k/NOTES.md",
            // the prior tail survives — appends only
            "Phase-30 close-out and Phase-31 direction",
        ] {
            assert!(
                roadmap.contains(needle),
                "RING0_ROADMAP.md missing `{needle}`"
            );
        }

        let state = read_anchor("docs/ring0/HYPERVISOR_STATE.md");
        for needle in [
            "Phase-32 status note",
            "passthrough-mechanism",
            "vmm_smoke/src/pt/",
            // evidence classes honest: H/T landed, K pending verbatim
            "evidence\nclass H",
            "T-evidenced under\nthe `pt` TCG profile",
            "host-gated (K)",
            "32-K1..32-K5",
            "kernel/logs/r32-k/NOTES.md",
            "VMX rows unchanged",
            // the prior tails survive
            "Phase-31 status note",
            "Phase-30 status note",
        ] {
            assert!(
                state.contains(needle),
                "HYPERVISOR_STATE.md missing `{needle}`"
            );
        }
    }

    /// AD-3 R-LDD-5's status line landed as bookkeeping — normative
    /// text untouched (the obligation sentence survives verbatim).
    #[test]
    fn ad3_rldd5_status_line_appended_normative_untouched() {
        let ad3 = read_anchor("kernel/docs/ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md");
        for needle in [
            // normative text preserved verbatim
            "**VMM obligation** recorded here, not a kernel gate",
            // the appended bookkeeping
            "vmm-enforced since Phase 32",
            "vmm_smoke/src/pt/bookkeep.rs",
            "P32-R5's",
            "DMA_UNMAP",
            "GMEM_UNMAP",
            "descriptive",
            "bookkeeping",
        ] {
            assert!(ad3.contains(needle), "ARCH-DECISION-3 missing `{needle}`");
        }
    }

    /// The config-write histogram artifact is committed, declares its
    /// location, enumerates every `DropClass`, and marks which counts
    /// are host-observed vs the honest T zero.
    #[test]
    fn config_write_histogram_artifact_committed_and_enumerable() {
        let artifact = read_anchor("kernel/logs/r32-7/config-write-histogram.md");
        for needle in [
            "BadSize",
            "Misaligned",
            "OutOfRange",
            "BarPartial",
            "AbsentBar",
            "ReadOnly",
            "DoorRefused",
            "DROP_CLASSES = 7",
            "DropHistogram",
            "cfgshadow",
            // host-observed marks + the honest T column
            "**H**",
            "hostile_writes_counted_by_class",
            "T-observed",
            "no guest ran",
            "door-level",
        ] {
            assert!(
                artifact.contains(needle),
                "config-write-histogram.md missing `{needle}`"
            );
        }
    }

    /// Hygiene: the 31-rev items naming Phase-32 surfaces are absorbed
    /// and the stale text stays gone — m-31-7's diff3 marker never
    /// returned to PLAN-PHASE31's ledger.
    #[test]
    fn hygiene_absorbs_landed_and_stale_text_gone() {
        let notes = read_anchor("kernel/logs/r32-k/NOTES.md");
        assert!(
            notes.contains("the VMM dispatcher owns\n  gating"),
            "r32-k lost the n-31-1(i) dispatcher-side expectation"
        );

        let plan31 = read_anchor("PLAN-PHASE31.md");
        assert!(
            !plan31.contains("|||||||"),
            "PLAN-PHASE31.md regained the m-31-7 diff3 base marker"
        );
    }

    /// The ledger row landed at the plan-table END (P32-R10) — after
    /// 32.6, before Sign-off — and names the sweep's surfaces.
    #[test]
    fn plan_ledger_row_32_7_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE32.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE32.md missing the ledger section");
        let i6 = ledger.find("| 32.6 |").expect("missing the 32.6 row");
        let i7 = ledger.find("| 32.7 |").expect("missing the 32.7 row");
        assert!(i7 > i6, "32.7 must land after 32.6 — append at END");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i7 < sign, "32.7 row must precede Sign-off");
        for needle in [
            "kernel/logs/r32-7/config-write-histogram.md",
            "r32_7",
            "doc + H",
            "`phase32 32.7:`",
        ] {
            assert!(ledger.contains(needle), "32.7 ledger row missing `{needle}`");
        }
    }
}
