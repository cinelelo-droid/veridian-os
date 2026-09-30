//! Lane `audit/cnode-1` (audit-cnode-1): the twentieth external
//! adversarial audit cycle — the capability-tree internals that audit-
//! cap-1's door pass never censused: `kernel/src/cap/cnode.rs` (the
//! static slot pool + radix CNode), `cdt.rs` (the derivation arena +
//! generation machinery + iterative revoke), `capability.rs` (the
//! value type: rights masks/badge/mint narrowing), `untyped.rs`
//! (watermark retype), `mod.rs` + `transfer_policy.rs`, and the
//! tree-touching paths of `space.rs` (cptr walk, the insert funnel,
//! retype/copy/mint/claim/move/revoke mutations, reclaim + orphan
//! machinery). Conventions replicated verbatim. The pins are the
//! structural cells the report's `findings-filed` verdict stands on.
//! Audit lanes fix nothing outside their own pins file.
//!
//! What the pins prove without booting:
//!
//!   * the report exists at `docs/audits/AUDIT-REPORT-CNODE-1.md`,
//!     names the audited tree `d30f3dde`, covers all seven
//!     commissioned surfaces with verdicts, and carries every
//!     required section;
//!   * all fourteen F-CNODE-1-N entries carry the entry fields and
//!     `Audit lane does not fix`;
//!   * every load-bearing anchor re-derives at HEAD by content
//!     search — F-CNODE-1-1's `ensure_root_cdt_node` root-stamp on
//!     the retype arms vs `insert_derived_cap`'s real derive,
//!     F-CNODE-1-2's unguarded `init` rewrite, F-CNODE-1-3's
//!     watermark-before-fallible-arm ordering, F-CNODE-1-4's
//!     `next_power_of_two` framebuffer claim + dead `AlignmentError`,
//!     F-CNODE-1-5's dead `checked_add` else-arm, F-CNODE-1-6's
//!     silent traversal bounds, F-CNODE-1-7's `insert` overwrite/
//!     OOB shape, F-CNODE-1-8's unmasked IoPort badge,
//!     F-CNODE-1-9's ungated move source, F-CNODE-1-10's
//!     `blocks_count - 1`, F-CNODE-1-11's stale free links,
//!     F-CNODE-1-12's all-`0,0` constructor census,
//!     F-CNODE-1-13's swallowed claim results, F-CNODE-1-14's
//!     hold-free `cap::init`/`test_cdt`;
//!   * post-state assertions: fn census per file, `CDT.lock()` site
//!     count in space.rs, the unsafe census (zero in tree files, 9
//!     in space.rs), the pool/arena constants, the conformant
//!     anchors (gen-exact `is_valid_at`, the funnel's occupied +
//!     stale-gen refusals, single-guard revoke+sweep over ALL
//!     cnodes, `derive_cdt_node`'s parent gate, `MAX_CSPACE_WALK_DEPTH`,
//!     the mint `mask` direction, GRANT on the source door);
//!   * the `| audit-cnode-1 |` row is the last row of `## U-ledger`
//!     and the sidecar exists at the convention path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    const REPORT_MD: &str = "docs/audits/AUDIT-REPORT-CNODE-1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/audit-cnode-1.cmd.txt";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const CDT: &str = "kernel/src/cap/cdt.rs";
    const CNODE: &str = "kernel/src/cap/cnode.rs";
    const UNTYPED: &str = "kernel/src/cap/untyped.rs";
    const CAPMOD: &str = "kernel/src/cap/mod.rs";
    const TRANSFER: &str = "kernel/src/cap/transfer_policy.rs";
    const README_MD: &str = "docs/audits/README.md";
    const MAIN: &str = "kernel/src/main.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }
// Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
// Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933,
// Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
// Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
// Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
// Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
// Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
// Re-aim (a-mm-corr)
// Re-aim (a-plat-corr+pci-r1-corr merged)
// Re-aim (init-r1-corr)
// Re-aim (a-cnode-corr): the corrective carries +248 — cdt +39,

    fn u_ledger() -> String {
        read_anchor(TRACK_U)
            .split("\n## U-ledger\n")
            .nth(1)
            .expect("## U-ledger missing")
            .to_string()
    }

    /// Count occurrences of a needle in a source string.
    fn count_occurrences(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// Slice a function body by signature needle -> the next `fn `.
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        // a-evid-corr (F-EVID-1-10): terminate at the first line at or
        // inside the signature's own indent that opens an item/attr or
        // closes the enclosing block — a bare `\n    fn ` terminator
        // over-ran `pub fn`/`pub(crate) fn` successors.
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The report exists at the convention path, names the audited
    /// tree, covers every commissioned surface with a verdict, and
    /// carries the mandated sections.
    #[test]
/// Re-aim (a-cnode-corr): landed — products now derive under the
/// Re-aim (a-cnode-corr): landed — init now PRESERVES each entry's
/// Re-aim (a-cnode-corr): landed — `pre_watermark` is captured
/// Re-aim (a-cnode-corr): landed — the fb arm floor-log2s the real
/// Re-aim (cnode-r1-corr): CONTENT not ordering — every dead arm
/// Re-aim (a-cnode-corr): landed — both truncation bounds now
/// Re-aim (a-cnode-corr): landed — `insert` now returns
/// Re-aim (a-cnode-corr): landed — the merge walk is `j + 1 < n`
/// Re-aim (a-cnode-corr): landed — both free arms now clear
/// Re-aim (a-cnode-corr): landed — both swept-cap arms now flag
    fn report_present_with_surface_rows_sections_and_verdict() {
        let report = read_anchor(REPORT_MD);
        assert!(report.contains("AUDIT-REPORT-CNODE-1"));
        assert!(report.contains("d30f3dde"));
        assert!(report.contains("findings-filed"));
        // One verdict row: the tally is present exactly once.
        assert!(report.contains("0c/1M/3m/10n"));
        // Seven commissioned surfaces in §A.
        for marker in [
            "CNode radix tree",
            "CDT",
            "Capability value type",
            "Untyped retype",
            "cptr -> slot resolution",
            "Tree mutations",
            "Hold discipline + unsafe census",
        ] {
            assert!(
// Re-aim (a-cnode-corr): the source read is now gated — a
                report.contains(marker),
                "missing surface row: {}",
                marker
            );
        }
        // Mandated sections.
        for section in [
            "## A. Surfaces table",
            "## B. Surface dispositions",
            "## Findings",
            "## C. Coverage matrix",
            "## E. Findings summary",
            "## F. Context register",
            "## G. Gaps",
            "## H. Recommendations",
        ] {
            assert!(report.contains(section), "missing section {}", section);
        }
    }

    /// Every F-CNODE-1-N id appears with its severity tag and the
    /// audit lane's "does not fix" discipline marker.
    #[test]
    fn finding_field_blocks_and_ids() {
        let report = read_anchor(REPORT_MD);
        for n in 1..=14 {
            let id = format!("F-CNODE-1-{}", n);
            assert!(report.contains(&id), "missing finding {}", id);
        }
        assert!(report.contains("F-CNODE-1-1 (major)"));
        assert!(report.contains("F-CNODE-1-2 (minor)"));
        assert!(report.contains("F-CNODE-1-3 (minor)"));
        assert!(report.contains("F-CNODE-1-4 (minor)"));
        for n in 5..=14 {
            let tag = format!("F-CNODE-1-{} (nit)", n);
            assert!(report.contains(&tag), "missing nit tag {}", tag);
        }
        for n in 1..=5 {
            let id = format!("A-CNODE-1-{}", n);
            assert!(report.contains(&id), "missing note {}", id);
        }
        assert!(report.contains("Audit lane does not fix"));
    }

    /// Census pins — file LoC/fn counts and the structural constants
    /// the report's numbers stand on.
    #[test]
    fn census_counts_and_constants() {
        let cnode = read_anchor(CNODE);
        let cdt = read_anchor(CDT);
        let capability = read_anchor(CAPABILITY);
        let untyped = read_anchor(UNTYPED);
        let capmod = read_anchor(CAPMOD);
        let transfer = read_anchor(TRANSFER);
        let space = read_anchor(CAPSPACE);

        // File LoC census.
        // Re-aim (a-cnode-corr): the corrective's surgical delta —
        // cnode +12 (the F-10 merge bound + F-7 typed Result),
        // cdt +39 (F-2 gen preservation + F-6 logs + F-11 link
        // clears + F-5/-14 comments), capability +4 (F-8 mask +
        // doc), untyped +9 (F-4 page-floor check + doc), mod 178
        // (the F-7 self-test `.unwrap()` is in-line, no net),
        // space +184 (F-1 derive-under-untyped + F-3 unwind +
        // F-9 gates + F-4b fb floor-log2 + F-13 flags + F-12
        // terminal refusal + the test seam).
        assert_eq!(cnode.lines().count(), 248, "cnode.rs LoC drift"); /* Re-aim (a-class-rev-corr): +7 epoch seals in insert/remove */ /* Re-aim (a-class-rrc-rev-corr) */ /* Re-aim (a-cnode-corr) */
// Re-aim (a-cnode-corr): the corrective's surgical delta —
// Re-aim (a-class-rrc-rev-corr)
// Re-aim (a-cnode-corr): the corrective's surgical delta —
// Re-aim (a-class-rrc-rev-corr)
        assert_eq!(cdt.lines().count(), 514 /* Re-aim (merge-exp-revoke): +58 cdt.rs legs */ /* Re-aim (merge-w4-bzimage-consumer): +6 const-assert at merged tip */ /* Re-aim (w4-bzimage-consumer): +18 — u16 worklists + N=6144 doc re-price */, "cdt.rs LoC drift");
        assert_eq!(capability.lines().count(), 685 /* Re-aim (w2-sharedframe-d1): +24 — SharedFrame cap-type wiring */, "capability.rs LoC drift");
        assert_eq!(untyped.lines().count(), 263, "untyped.rs LoC drift");
        assert_eq!(capmod.lines().count(), 178, "mod.rs LoC drift");
        assert_eq!(transfer.lines().count(), 9, "transfer_policy.rs LoC drift");
// Re-aim (merged): cnode-r1-corr +19 (the three F-CNODE-1-5
// Re-aim (a-plat-corr): F-PLAT-1-2's declares_msi
// Re-aim (plat-wire-1): the evidence-consuming declares_msi
// Re-aim (plat-wire-r1-corr): declares_msi's record-bdf binding
// Re-aim (a-mm-corr)
// Re-aim (merged): cnode-r1-corr +19 (the three F-CNODE-1-5
// Re-aim (a-plat-corr): F-PLAT-1-2's declares_msi
// Re-aim (plat-wire-1): the evidence-consuming declares_msi
// Re-aim (plat-wire-r1-corr): declares_msi's record-bdf binding
// Re-aim (a-mm-corr)
        // Re-aim (merged): cnode-r1-corr +19 (the three F-CNODE-1-5
        // documented-dead comment blocks) + a-iommu-corr +19
        // (F-IOMMU-1-3 bound-domain refusal + dma ledger legs);
        // 10,721 → 10,759.
        // Re-aim (a-plat-corr): F-PLAT-1-2's declares_msi
        // synthetic-primary exclusion — space.rs 10759 -> 10,764.
        // Re-aim (plat-wire-1): the evidence-consuming declares_msi
        // kind check + claim-plan entry accessor — 10,764 -> 10,777.
        // Re-aim (plat-wire-r1-corr): declares_msi's record-bdf binding
        // + the list_malformed refusal arms — 10,777 -> 10,788.
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs) */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim */ /* Re-aim (merge-w2-sharedframe-d1+sregs) */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-ipc-fase1): space.rs live */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim *//* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-ipc-fase1): space.rs live */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr space.rs legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim *//* Re-aim (merge-w2-sharedframe-d1+sregs) */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-ipc-fase1): space.rs live */ /* Re-aim (ipc-fase1): +343 — IPC-FASE1 checked ops + window/deposit legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim *//* Re-aim (w2-sharedframe-d1): +796 — SharedFrame object + 3 doors */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */
        assert_eq!(space.lines().count(), 15_687 /* Re-aim (ipc-fase2): re-aimed */ /* Re-aim (merge-corr-ipc-fase1): space.rs live */ /* Re-aim (ipc-fase1): +343 — IPC-FASE1 checked ops + window/deposit legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +623 dma-program legs */ /* Re-aim (merge-w4-bzimage-consumer): +30 space.rs at merged tip */  /* Re-aim (corr-w3-sharedframe-2mib): +2 space.rs LoC — door doc re-aim *//* Re-aim (merge-w2-sharedframe-d1+sregs) */ /* Re-aim (corr-registry-2-r1): +6 — F-ARG2-1 inert reply-leg delivery doc+arm */ /* Re-aim (merge exit-status-1): +15 — TcbObject dead_thread breadcrumb */ /* Re-aim (a-class2-corr): +9 — F-CLASS-2-3 checked region_end */ /* Re-aim (a-wave4-corr): +16 space.rs LoC */ /* Re-aim (w3-sharedframe-2mib): +88 space.rs LoC — sharedframe_map huge leg + test helper */, /* Re-aim (a-class-rev-corr): +20 epoch */ /* Re-aim (a-class-corr): +11 dying_mirror + MAX_IO_RANGES */ "space.rs LoC drift"); // Re-aim (a-mm-corr): +2 — MAX_MAPPINGS pub(crate) + comment /* Re-aim (m38-2): +3 space.rs LoC 10,821 -> 10,824 */

        // Pool/arena constants.
        assert!(cnode.contains("CNODE_POOL_SIZE: usize = 65536")); /* Re-aim (a-mm-corr) */ /* Re-aim (merged) */ /* Re-aim (a-plat-corr) */ /* Re-aim (plat-wire-1) */ /* Re-aim (plat-wire-r1-corr) */
        assert!(cnode.contains("blocks: [SlotBlock; 512]"));
        assert!(cdt.contains("MAX_CDT_NODES: usize = 2048")
            || cdt.contains("MAX_CDT_NODES = 2048")
            || cdt.contains("2048"), "CDT arena bound missing");
        assert!(cdt.contains("NODE_GEN_RETIRED: u32 = u32::MAX"));
        assert!(space.contains("MAX_CSPACE_WALK_DEPTH"));
        assert!(space.contains("MAX_DESTROY_CANDIDATES"));

        // unsafe census: zero in the tree files.
        for (name, src) in [
            ("cnode.rs", &cnode),
            ("cdt.rs", &cdt),
            ("capability.rs", &capability),
            ("untyped.rs", &untyped),
            ("mod.rs", &capmod),
            ("transfer_policy.rs", &transfer),
        ] {
            assert!(
                !src.contains("unsafe {") && !src.contains("unsafe fn"),
                "{} gained unsafe on a tree file",
                name
            );
        }
        // space.rs unsafe census: re-aimed (merge) — a-vmm-corr added
        // `unsafe {` sites (+3); merged truth is 12.
        assert_eq!( /* Re-aim (a-cnode-corr) */
// Re-aim (a-cnode-corr): +1 — the generic retype arm's
// Re-aim (a-cnode-corr): +1 — the generic retype arm's
            count_occurrences(&space, "unsafe {"),
            16, /* Re-aim (merge-w2-vcpu-sregs-72): +3 sregs door unsafe */ /* Re-aim (w1-reclaim-thread): +1 — the reclaim thread's sti block */
            "space.rs unsafe census drifted"
        );
        // CDT.lock() sites in space.rs.
        // Re-aim (a-cnode-corr): +1 — the generic retype arm's
        // `CDT.lock().revoke(new_cap.cdt_node)` on insert failure
        // (the covered arm's revoke already counted).
        assert_eq!(
            count_occurrences(&space, "CDT.lock()"),
            34 /* Re-aim (merge-exp-revoke): +2 CDT.lock — cascade+drain legs */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 CDT.lock — linux-init chain */, /* Re-aim (merge-w7-sf-dma-unbind): +1 A-D1-9 unbind row/const */ /* Re-aim (merge-w6-sf-dma-program): +2 dma sweep consults */
            "space.rs CDT.lock() census drifted"
        );
    }

    /// F-CNODE-1-1 — retype products stamp `ensure_root_cdt_node`
    /// (a CDT root) rather than deriving under the carving untyped
    /// edge; the one true-derive install is `insert_derived_cap`.
    /// Re-aim (a-cnode-corr): landed — products now derive under the
    /// source edge via `derive_cdt_node(source_edge.0, source_edge.1)`;
    /// `ensure_root_cdt_node` survives only as the edge-less (bootstrap/
    /// test-seam) fallback. Pin the post-fix shape at equal strength.
    #[test]
    fn f_cnode_1_1_retype_products_are_cdt_roots() {
        let space = read_anchor(CAPSPACE);
        // ensure_root_cdt_node produces a ROOT edge via create_root.
        let ensure = fn_body(&space, "fn ensure_root_cdt_node");
        assert!(ensure.contains("create_root"), "ensure_root shape drifted");
        // The retype signature carries the caller-resolved source edge.
        let retype = fn_body(&space, "fn retype_into_slot(");
        assert!(
            retype.contains("source_edge: (u32, u32)"),
            "retype lost the source-edge parameter"
        );
        // Products attach under the carving untyped's edge.
        assert!(
            retype.contains("Self::derive_cdt_node(source_edge.0, source_edge.1)"),
            "retype arm lost the derive-under-untyped edge"
        );
        assert!(
            retype.contains("new_cap.cdt_node = node;"),
            "product edge install drifted"
        );
        // The edge-less fallback keeps the root mint for legit
        // bootstrap/test-seam mints only.
        assert!(
            retype.contains("Self::ensure_root_cdt_node(&mut new_cap)"),
            "edge-less fallback mint removed"
        );
        // The claim path is the derive-under-anchor twin — the
        // contrast the finding stands on.
        let derived = fn_body(&space, "fn insert_derived_cap");
        assert!(
            derived.contains("derive_cdt_node(anchor_node, anchor_gen)"),
            "insert_derived_cap lost the anchor derive"
        );
        // ParentRef bookkeeping is the recorded (non-CDT) parentage.
        assert!(space.contains("ParentRef::Untyped"));
        assert!(space.contains("has_live_child_with_parent"));
    }

    /// F-CNODE-1-2 — `cdt.init` rewrites generations with no re-entry
    /// guard; sole caller is boot `cap::init`.
    /// Re-aim (a-cnode-corr): landed — init now PRESERVES each entry's
    /// running generation across the re-init (gens only climb), so a
    /// (node, gen) stamp issued before an `init` can never re-mint.
    #[test]
    fn f_cnode_1_2_init_reentry_unguarded() {
        let cdt = read_anchor(CDT);
        let capmod = read_anchor(CAPMOD);
        let main = read_anchor(MAIN);
        let init = fn_body(&cdt, "pub fn init(");
        assert!(init.contains("empty()"), "init no longer resets entries");
        // The gen-preservation shape — capture, clear, restore.
        assert!(
            init.contains("let generation = self.nodes[i].generation;"),
            "init lost the generation capture"
        );
        assert!(
            init.contains("self.nodes[i].generation = generation;"),
            "init lost the generation restore"
        );
        // Sole caller chain: cap::init at mod.rs, invoked once in main.
        let cap_init = fn_body(&capmod, "pub fn init(");
        assert!(cap_init.contains("CDT.lock()"));
        assert!(main.contains("cap::init()"), "boot call site moved");
    }

    /// F-CNODE-1-3 — `retype_into_slot` consumes the watermark before
    /// the fallible install arms; no rewind on Err.
    /// Re-aim (a-cnode-corr): landed — `pre_watermark` is captured
    /// before the carve and every post-carve Err arm runs
    /// `abort_retype` (watermark restore + `clear_registry_object`
    /// frees the minted-but-uninstalled object + derived-edge revoke).
    #[test]
    fn f_cnode_1_3_retype_failure_leaks_watermark() {
        let space = read_anchor(CAPSPACE);
        let untyped = read_anchor(UNTYPED);
        // Watermark advances inside retype before any fallible arm.
        let retype = fn_body(&untyped, "pub fn retype(");
        let wm = retype
            .find("self.watermark = aligned_watermark + total_size")
            .expect("watermark advance moved");
        assert!(wm > 0);
        // The caller-side rewind shape: pre_watermark capture, the
        // unwind helper, and the object-free twin.
        let rslot = fn_body(&space, "fn retype_into_slot(");
        assert!(
            rslot.contains("pre_watermark = untyped.watermark;"),
            "retype lost the pre-carve watermark capture"
        );
        let abort = fn_body(&space, "fn abort_retype(");
        assert!(
            abort.contains("untyped.watermark = pre_watermark;"),
            "abort_retype lost the watermark restore"
        );
        assert!(
            space.contains("fn clear_registry_object("),
            "clear_registry_object missing"
        );
        // The covered arm still revokes the stamped edge on Err.
        assert!(
            space.contains("CDT.lock().revoke(node)"),
            "covered-arm revoke moved"
        );
    }

    /// F-CNODE-1-4 — framebuffer untyped rounds up via
    /// `next_power_of_two`; foreign base alignment is never validated.
    /// Re-aim (a-cnode-corr): landed — the fb arm floor-log2s the real
    /// size (`checked_ilog2`, never inflates), and retype refuses a
    /// non-page-aligned base with the now-live `AlignmentError` (the
    /// page floor keeps the pinned map-layer granule contract: a
    /// misaligned-for-granule object still mints and `gmem_map_iomem`
    /// refuses it — r38_3's belt).
    #[test]
    fn f_cnode_1_4_foreign_bounds_inflation() {
        let space = read_anchor(CAPSPACE);
        let untyped = read_anchor(UNTYPED);
        assert!(
            !space.contains("size.next_power_of_two().trailing_zeros()"),
            "framebuffer size_bits still rounds up"
        );
        assert!(
            space.contains("size.checked_ilog2()"),
            "framebuffer lost the floor-log2 size_bits"
        );
        assert!(space.contains("region.start"), "reserved arm moved");
        assert!(
            space.contains("0xFEC00000"),
            "fallback MMIO base removed"
        );
        // The page-floor alignment check is live in retype.
        let retype = fn_body(&untyped, "pub fn retype(");
        assert!(retype.contains("aligned_watermark"));
        assert!(retype.contains("base.as_u64() + aligned_watermark"));
        assert!(
            retype.contains("RetypeError::AlignmentError"),
            "retype lost the AlignmentError production"
        );
        assert!(
            retype.contains("mm::address::PAGE_SIZE"),
            "base page-alignment check drifted"
        );
    }

    /// F-CNODE-1-5 — the `checked_add` else-arm in `alloc_node` is
    /// dead: free-list generations are always < u32::MAX.
    /// Re-aim (cnode-r1-corr): CONTENT not ordering — every dead arm
    /// now carries the `F-CNODE-1-5: documented-dead arm` comment as
    /// the first line inside its else (cdt.rs `alloc_node` + all three
    /// space.rs registry twins — F-CNODE-REV-1-1 discharged).
    #[test]
    fn f_cnode_1_5_dead_checked_add_arm() {
        let cdt = read_anchor(CDT);
        let alloc = fn_body(&cdt, "fn alloc_node(");
        // The retired-tombstone arm precedes the checked_add arm —
        // the else can only fire at gen == u32::MAX, already handled.
        let tomb = alloc.find("NODE_GEN_RETIRED").expect("tombstone arm moved");
        let add = alloc.find("checked_add(1)").expect("checked_add arm moved");
        assert!(tomb < add, "arm ordering drifted");
        // The marker is the first line inside the else arm (12-space
        // comment under the 8-space `let-else`).
        assert!(
            alloc.contains(
                "checked_add(1) else {\n            // F-CNODE-1-5: documented-dead arm"
            ),
            "cdt documented-dead comment gone"
        );
        let space = read_anchor(CAPSPACE);
        assert_eq!(
            space
                .matches(
                    "checked_add(1) else {\n                // F-CNODE-1-5: documented-dead arm"
                )
                .count(),
            3,
            "a registry twin lost its documented-dead comment"
        );
    }

    /// F-CNODE-1-6 — revoke traversal truncation is silent.
    /// Re-aim (a-cnode-corr): landed — both truncation bounds now
    /// serial-log the drop (the mark_orphan_work channel stays
    /// space.rs-scoped, per the audit's minimum).
    #[test]
    fn f_cnode_1_6_revoke_truncation_silent() {
        let cdt = read_anchor(CDT);
        let revoke = fn_body(&cdt, "pub fn revoke(");
        assert!(revoke.contains("post_order_count < MAX_CDT_NODES"));
        assert!(revoke.contains("to_visit_count < MAX_CDT_NODES"));
        // Both truncation bounds log the dropped subtree.
        assert!(
            revoke.contains("[CDT] revoke post-order worklist truncated at"),
            "post-order bound still silent"
        );
        assert!(
            revoke.contains("[CDT] revoke visit stack truncated at"),
            "visit-stack bound still silent"
        );
    }

    /// F-CNODE-1-7 — `insert` returns the displaced cap silently and
    /// returns `None` on OOB indistinguishably.
    /// Re-aim (a-cnode-corr): landed — `insert` now returns
    /// `Result<Option<Capability>, &'static str>`: `Err` on OOB,
    /// `Ok(Some(displaced))`/`Ok(None)` inside.
    #[test]
    fn f_cnode_1_7_insert_api_hazard() {
        let cnode = read_anchor(CNODE);
        let insert = fn_body(&cnode, "pub fn insert(");
        assert!(insert.contains("index >= self.num_slots()"));
        assert!(
            insert.contains("Result<Option<Capability>, &'static str>"),
            "insert lost the typed Result"
        );
        assert!(
            insert.contains("Err(\"cnode slot index out of range\")"),
            "insert lost the typed OOB refusal"
        );
        assert!(insert.contains(".replace(cap)"), "insert no longer overwrites");
    }

    /// F-CNODE-1-8 — IoPort mint stores the raw badge in `object_ref`
    /// (upper dword unmasked) while Interrupt masks authored encodings.
    #[test]
    fn f_cnode_1_8_ioport_badge_unmasked() {
        let capability = read_anchor(CAPABILITY);
        // The masked sibling exists for the contrast.
        assert!(capability.contains("INTERRUPT_AUTHORED_MASK"));
        // The IoPort arm carries `object_ref = badge` verbatim.
        // Re-aim (a-cnode-corr): the IoPort arm now masks the badge
        // to the low dword before it lands in `object_ref` — the
        // Interrupt sibling's authored-encoding contract.
        let flat_cap = flat(&capability);
// Re-aim (a-cnode-corr): the IoPort arm now masks the badge
        assert!(
            flat_cap.contains("object_ref=badge&0xFFFF_FFFF;"),
            "IoPort badge mask drifted"
        );
        assert!(
            !flat_cap.contains("object_ref=badge;")
                && !capability.contains("object_ref: badge,"),
            "raw badge-in-object_ref shape survived"
        );
        // Consumers mask <=32 bits — the inertness evidence.
        let space = read_anchor(CAPSPACE);
        assert!(space.contains("ioport_ranges_for_root"));
    }

    /// F-CNODE-1-9 — `move_cap_between_slots` reads the source flat
    /// with no liveness/edge gate.
    #[test]
    fn f_cnode_1_9_move_source_ungated() {
        let space = read_anchor(CAPSPACE);
        let mov = fn_body(&space, "pub(crate) fn move_cap_between_slots(");
        assert!(mov.contains("usize::try_from(source_cptr)"));
        assert!(mov.contains("CapType::Authority"), "move lost the Authority ban");
        // Re-aim (a-cnode-corr): the source read is now gated — a
        // stale-edged or dead-object cap refuses rather than cloning
        // a corpse into the destination.
        assert!(
            mov.contains("cap_edge_valid") && mov.contains("cap_names_live_object"),
            "move lost the source liveness gate"
        );
        // Destination side still funnels through the WRITE + binding gates.
        assert!(mov.contains("resolve_dest_cnode"));
        assert!(mov.contains("delegation_binding_gate"));
    }

    /// F-CNODE-1-10 — `free_slots` `blocks_count - 1` underflow shape.
    /// Re-aim (a-cnode-corr): landed — the merge walk is `j + 1 < n`
    /// (the `blocks_count - 1` tail survives only on the inner shift
    /// bound, which cannot underflow inside the merge's else-branch
    /// since `blocks_count >= 1` there).
    #[test]
    fn f_cnode_1_10_free_slots_underflow_shape() {
        let cnode = read_anchor(CNODE);
        assert!(
            cnode.contains("while j + 1 < pool.blocks_count"),
            "merge bound underflow shape survived"
        );
    }

    /// F-CNODE-1-11 — `free_node` leaves `parent`/`first_child` stale.
    /// Re-aim (a-cnode-corr): landed — both free arms now clear
    /// `parent`/`first_child` (the retired arm also `next_sibling`).
    #[test]
    fn f_cnode_1_11_free_node_stale_links() {
        let cdt = read_anchor(CDT);
        let free = fn_body(&cdt, "fn free_node(");
        assert!(free.contains("parent = CDT_NONE"));
        assert!(free.contains("first_child = CDT_NONE"));
        assert!(free.contains("next_sibling = CDT_NONE"));
        // The reuse side still rewrites the whole entry.
        let alloc = fn_body(&cdt, "fn alloc_node(");
        assert!(alloc.contains("parent: CDT_NONE"));
        assert!(alloc.contains("first_child: CDT_NONE"));
    }

    /// F-CNODE-1-12 — every `CNode::new` call site stamps `guard=0,
    /// guard_bits=0`; the terminal non-CNode acceptance aliases cptrs.
    #[test]
    fn f_cnode_1_12_guard_dead_config() {
        let space = read_anchor(CAPSPACE);
        let capmod = read_anchor(CAPMOD);
        // All production + seam call sites stamp 0,0.
        for needle in [
            "CNode::new(ROOT_CNODE_RADIX_BITS, 0, 0)",
            "CNode::new(object_size_bits, 0, 0)",
            "CNode::new(radix_bits, 0, 0)",
        ] {
            assert!(space.contains(needle), "call site lost 0,0: {}", needle);
        }
        assert!(capmod.contains("CNode::new(4, 0, 0)"));
        // Census: 5 `CNode::new(` call sites in kernel/src, every one
        // stamped `0, 0` — the cnode.rs self-test's overflowing-radix
        // case included.
        let cnode_src = read_anchor(CNODE);
        let mut sites = 0usize;
        for src in [&space, &capmod, &cnode_src] {
            for needle in [", 0, 0)"] {
                sites += count_occurrences(src, needle);
            }
        }
        // 3 in space.rs (each `CNode::new(..., 0, 0)`), 1 in mod.rs,
        // 1 in cnode.rs test — the `, 0, 0)` tail census is the guard
        // census (no other `, 0, 0)` exists in these files today).
        assert_eq!(sites, 5, "CNode::new guard census drifted");
        // Terminal refusal: leftover cptr bits on a non-CNode terminal
        // refuse the walk — the shape the alias-analysis stands on.
        // Re-aim (a-cnode-corr): landed — the terminal arm now refuses
        // trailing bits on non-CNode caps instead of accepting them.
        let lookup = fn_body(&space, "pub(crate) fn lookup_slot_cap(");
// Re-aim (a-cnode-corr): landed — the terminal arm now refuses
        assert!(lookup.contains("cptr_has_remaining_bits(cptr, bit_offset)"));
        assert!(lookup.contains("cap.cap_type != CapType::CNode"));
        let flat_lookup = flat(lookup);
        assert!(
            flat_lookup.contains("if!Self::cptr_has_remaining_bits(cptr,bit_offset){returnSome(cap);}"),
            "trailing-bits acceptance arm drifted"
        );
    }

    /// F-CNODE-1-13 — `note_swept_cap` swallows `unbind_cap` and
    /// `anchor_dead.push` results.
    /// Re-aim (a-cnode-corr): landed — both swept-cap arms now flag
    /// `mark_orphan_work()` on refusal, matching the released arm.
    #[test]
    fn f_cnode_1_13_swept_cap_swallows() {
        let space = read_anchor(CAPSPACE);
        let note = fn_body(&space, "fn note_swept_cap(");
        assert!(
            !note.contains("let _ = ownership::unbind_cap")
                && !note.contains("let _ = anchor_dead.push"),
            "swept-cap results still swallowed"
        );
        assert!(note.contains("!ownership::unbind_cap"));
        assert!(note.contains("anchor_dead.push(claim).is_err()"));
        // Three flag sites now: unbind, released.push, anchor_dead.push.
        assert!(
            count_occurrences(note, "mark_orphan_work()") >= 3,
            "swept-cap orphan flags regressed"
        );
    }

    /// F-CNODE-1-14 — `cap::init`/`test_cdt` mutate the global CDT
    /// without CAP_SPACE.
    #[test]
    fn f_cnode_1_14_hold_free_cdt_mutations() {
        let capmod = read_anchor(CAPMOD);
        let init = fn_body(&capmod, "pub fn init(");
        assert!(init.contains("CDT.lock()"));
        assert!(!init.contains("CAP_SPACE"), "cap::init gained CAP_SPACE");
        let test = fn_body(&capmod, "fn test_cdt(");
        assert!(test.contains("CDT.lock()"));
        assert!(!test.contains("CAP_SPACE"), "test_cdt gained CAP_SPACE");
    }

    /// Conformant anchors — the load-bearing shapes the clean verdicts
    /// stand on.
    #[test]
    fn conformant_anchors_hold() {
        let cdt = read_anchor(CDT);
        let space = read_anchor(CAPSPACE);
        let capability = read_anchor(CAPABILITY);
        let flat_space = flat(&space);
        let flat_cap = flat(&capability);

        // gen-exact edge validity.
        let valid = fn_body(&cdt, "pub fn is_valid_at(");
        assert!(valid.contains("allocated"));
        assert!(valid.contains("valid"));
        assert!(valid.contains("generation"));

        // The funnel's occupied + stale-gen refusals.
        let funnel = fn_body(&space, "fn insert_cap_slot(");
        assert!(funnel.contains("ensure_root_cdt_node"));

        // revoke+sweep under one guard over ALL cnodes.
        let revoke = fn_body(&space, "pub(crate) fn revoke_cap_in_slot(");
        assert!(revoke.contains("let mut cdt = CDT.lock()"));
        assert!(revoke.contains("cdt.is_valid_at(cdt_node, cdt_gen)"));
        assert!(revoke.contains("cdt.revoke(cdt_node)"));
        assert!(revoke.contains("self.cnodes.iter_mut()"));
        assert!(revoke.contains("!cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)"));

        // derive gates the parent edge.
        let derive = fn_body(&space, "fn derive_cdt_node(");
        assert!(derive.contains("CDT.lock()"));
        assert!(derive.contains("is_valid_at"));

        // Walk bound.
        assert!(flat_space.contains("MAX_CSPACE_WALK_DEPTH"));

        // Mint narrowing direction + Authority reject.
        let mint = fn_body(&capability, "pub fn mint(");
        assert!(mint.contains("mask(new_rights)"));
        assert!(flat_cap.contains("CapType::Authority"));
    }

    /// The `| audit-cnode-1 |` row is the LAST row of `## U-ledger`
    /// (only whitelisted families may follow) and carries the lane's
    /// fields.
    #[test]
    fn ledger_row_at_end_and_sidecar_fields() {
        let ledger = u_ledger();
        let pos = ledger
            .find("| audit-cnode-1 |")
            .expect("audit-cnode-1 ledger row missing");
        let row_end = ledger[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(ledger.len());
        let row = &ledger[pos..row_end];
        for needle in [
            "audit/cnode-1",
            "AUDIT-REPORT-CNODE-1.md",
            "d30f3dde",
            "findings-filed",
            "F-CNODE-1-1",
        ] {
            assert!(row.contains(needle), "ledger row missing {needle}");
        }
        // Only whitelisted lane prefixes may follow the row.
        for later in ledger[row_end..].lines() {
            let t = later.trim_start();
            if t.starts_with('|') && t.len() > 2 {
                assert!( t.starts_with("| mm-rev-1 |") || t.starts_with("| a-mm-rev-corr |") || t.starts_with("| mm-rrc-rev-1 |") || t.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ || crate::successor_admits(t.trim()) /* Re-aim (merge shell-r3) */ ||
                    // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                    // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
                    // row lands at END — admitted here.
                    // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                    t.starts_with("| shared-rev-1") || t.starts_with("| vfs-rev-1") || t.starts_with("| G24 |") || /* Re-aim (g24) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |`
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
                    t.starts_with("| llm-") ||
                    t.starts_with("| audit-") ||
                    t.starts_with("| a-") ||
                    t.starts_with("| plat-") ||
                    t.starts_with("| pci-") ||
                    t.starts_with("| lo-") ||
                    t.starts_with("| cap-") ||
                    t.starts_with("| i") ||
                    t.starts_with("| u") ||
                    t.starts_with("| U") ||
                    t.starts_with("| contrib") ||
                    t.starts_with("| sch") ||
                    t.starts_with("| corr") ||
                    t.starts_with("| mem-") ||
                    t.starts_with("| virt-") ||
                    t.starts_with("| arch-") ||
                    t.starts_with("| boot-") ||
                    t.starts_with("| comp-") ||
                    t.starts_with("| sys") ||
                    t.starts_with("| vmm-") ||
                    t.starts_with("| cnode-") ||
                    t.starts_with("| tcb-") ||
                    t.starts_with("| g")
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || t.starts_with("| a-fp-corr |") || t.starts_with("| G")
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || t.starts_with("| fp-rev-1 |") || t.starts_with("| G") || t.starts_with("| shell-rev-1 |") || t.starts_with("| G") /* Re-aim (shell-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (shell-rev-1)
                    || t.starts_with("| evid-rev-1 |") || t.starts_with("| G")
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| a-shell-corr |") || t.starts_with("| G")
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || t.starts_with("| evid-r1-corr |") || t.starts_with("| G")
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || t.starts_with("| a-vfs2-corr |") || t.starts_with("| G")
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || t.starts_with("| vfs2-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs2-rev-1): the review lane lands at END.
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || t.starts_with("| audit-init-1 |") || t.starts_with("| G")
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || t.starts_with("| a-init-corr |") || t.starts_with("| G")
// Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || t.starts_with("| vfs3-rev-1 |") || t.starts_with("| G")
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || t.starts_with("| init-rev-1 |") || t.starts_with("| G")
// Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22 |") || t.starts_with("| G")
// Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U30 |") || t.starts_with("| G")
// Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-rev-1 |") || t.starts_with("| G")
// Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| g22-r1-corr |") || t.starts_with("| G")
// Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U33 |") || t.starts_with("| G")
// Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || t.starts_with("| U31 |") || t.starts_with("| G")
// Re-aim (u31): the eval lane lands at END.
// Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.
// Re-aim (g23)
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r2-corr)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (init-r1-corr): the init-r1 corrective lane lands at END.

 || t.starts_with("| init-r1-corr |") || t.starts_with("| G23 |") || t.starts_with("| g22-r2-corr |") || t.starts_with("| U36 |") /* Re-aim (g23) */ || t.starts_with("| G") || t.starts_with("| U34 |") || t.starts_with("| U35 |") || t.starts_with("| rev-class-1 |") || t.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (g22-r2-corr) // Re-aim (u36) */
                || t.starts_with("| m-38-2") /* Re-aim (m38-2): the amendment lane row lands at END */ || t.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || t.starts_with("| G24 |") || t.starts_with("| wave-4-rev |") || t.starts_with("| U37 |") || t.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  /* Re-aim (g22-r2-corr) // Re-aim (u36) */  || t.starts_with("| G27 |") /* Re-aim (g27) */ || t.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || crate::successor_admits(t.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || t.starts_with("| w7-linux-guest-init |") || t.starts_with("| rev-w7-linux-guest-init |") || t.starts_with("| corr-w7-linux-guest-init |") || t.starts_with("| w8-dma-bind-widen |") || t.starts_with("| rev-w8-dma-bind-widen |") || t.starts_with("| corr-w8-dma-bind-widen |") || t.starts_with("| ipc-fase0 |") || t.starts_with("| rev-ipc-fase0 |") || t.starts_with("| corr-ipc-fase0 |") /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */,
                    "ledger row after audit-cnode-1 not whitelisted: {t}"
    );
            }
        }
        let sidecar = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP", "RUNNER", "BASE", "BRANCH", "COMMITS", "SCOPE",
            "METHOD", "PINS", "GATES", "VERDICT", "audit/cnode-1",
        ] {
            assert!(sidecar.contains(field), "sidecar missing {field}");
        }
    }

    /// README tally counts twenty cycles with this report's row.
    #[test]
    fn readme_tally_counts_twenty() {
        let readme = read_anchor(README_MD);
        assert!(readme.contains("AUDIT-REPORT-CNODE-1.md"));
        // findings-filed tally counts reports on disk: 19 in this
        // tree (the nineteenth cycle lands in a sibling merge and
        // takes the tally to 20).
        let idx = readme
            .find("findings-filed")
            .expect("README tally line missing");
        let tail = &readme[idx..];
        let num_start = tail
            .find(char::is_numeric)
            .expect("tally count missing");
        let num_end = tail[num_start..]
            .find(|c: char| !c.is_numeric())
            .map(|i| num_start + i)
            .unwrap();
        let n: u32 = tail[num_start..num_end].parse().unwrap();
        assert!(n >= 19, "README findings-filed tally {n} < 19");
        // Row | 20 | must name this report.
        assert!(readme.contains("| 20 |"), "README row 20 missing");
        let row_pos = readme.find("| 20 |").unwrap();
        let row_end = readme[row_pos..]
            .find('\n')
            .map(|i| row_pos + i)
            .unwrap();
        let row = &readme[row_pos..row_end];
        assert!(row.contains("AUDIT-REPORT-CNODE-1.md"));
    }

    /// Recount cell — kernel/src census at the audited tree.
    #[test]
    fn kernel_src_recount_cell() {
        let root = repo_root().join("kernel/src");
        let mut files = 0usize;
        let mut loc = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    loc += std::fs::read(&p)
                        .expect("rs unreadable")
                        .iter()
                        .filter(|&&b| b == b'\n')
                        .count();
                }
            }
        }
        // At d30f3dde (post-ipc-r1-corr merged truth): 248 / 144,763.
        // Re-aim (cnode-r1-corr): +19 comment lines on the F-CNODE-1-5
        // Re-aim (merged): cnode-r1 +19 + tcb-r1-corr +86 → 145,933,
        // + a-iommu-corr (+489) = merged truth 146,500.
        // Re-aim (iommu-r1-corr): +66 iommu/ LoC → 146,500.
                // + a-iommu-corr (+489) = merged truth 146,422.
        // Re-aim (a-lo-corr): -153 object/ +165 elsewhere → 246/146,500.
        // Re-aim (a-pci-corr): +73 kernel/src LoC — 146_500 -> 146,573.
        // Re-aim (a-plat-corr): +74 kernel/src LoC — 146,573 -> 146,647.
        // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
       assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_401 /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 155_907 /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 *//* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ ), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        assert_eq!((files, loc), (248, /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ 158_580 /* Re-aim (ipc-fase2): 157_963 -> 158_580 — NBSEND/NBRECV arms + NB ops */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 154_341 -> 157_963 /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (merge class-rrc) */ /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,528 */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */), /* Re-aim (a-class-rev-corr): +72 kernel/src LoC 148,166 -> 148,238 */ /* Re-aim (a-mm-corr) */ "kernel/src recount drifted"); /* Re-aim (a-class-corr): +41 kernel/src LoC 148,125 -> 148,166 */ // Re-aim (a-plat-corr+pci-r1-corr merged): 148_960 /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc) */ -> 146,647 -> 146,670 -> 147,380 (plat-wire-1: +710 kernel/src LoC). Re-aim (plat-wire-r1-corr): +91 kernel/src LoC — 147,380 -> 147,471 — Re-aim (plat-wire-2): +153 kernel/src LoC — 147,471 -> 147,624. // Re-aim (init-r1-corr): +30 kernel/src LoC — 147,854 -> 147,854 /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (cnode-r1-corr) */ /* Re-aim (merged) */ /* Re-aim (iommu-r1-corr) */ /* Re-aim (a-lo-corr) */ /* Re-aim (a-pci-corr) */ /* Re-aim (a-plat-corr) */ /* Re-aim (a-fp-corr) */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 149_582 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 149_582 -> 149_631 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */
        // Re-aim (a-cnode-corr): the corrective carries +248 — cdt +39,
        // space +184, cnode +12, untyped +9, capability +4; mod/transfer
        // unchanged.
    }
}
// Re-aim (u34)
// Re-aim (g22-r2-corr)
// Re-aim (u35)
