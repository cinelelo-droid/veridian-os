//! Corrective pins closing rev/w4-sharedframe-1gib's five findings
//! (docs/reviews/REVIEW_W4_SHAREDFRAME_1GIB.md — REVISE 0c/0M/0m/5n)
//! on `corr/w4-sharedframe-1gib`, PR into `wave1/integration`:
//!
//!   F-W4SF1G-REV-1 (nit): the bound-domain `DmaMapping` claim row is
//!       leaf-sized — `len: leaf_size` and the overlap probe spans
//!       `gpa + leaf_size`, so the ledger's non-overlap invariant
//!       covers every page a leaf install makes DMA-translatable.
//!   F-W4SF1G-REV-2 (nit): `sharedframe_derive`'s coverage-loop
//!       comment re-aimed `≤1024` → `≤524288` pages — the real
//!       `SHAREDFRAME_MAX_PAGES` bound the lift installed.
//!   F-W4SF1G-REV-3 (nit): every w4 lane surface names the live
//!       dispatch census — a `w4-sharedframe-1gib-corr` §13
//!       record-class errata row filed ahead of the stale record
//!       (committed amendment rows are immutable under the gate; the
//!       stale row stays verbatim), the A-D1-5 cell reads
//!       `arms = 82`, the lane sidecar reads `82/84`.
//!   F-W4SF1G-REV-4 (nit): the production-latent backing gate is
//!       disclosed in the lane doc + freeze decision text — no
//!       served door commits >4 KiB non-UC coverage, so
//!       `size_bits == 30` is refusable but not installable outside
//!       the host model.
//!   F-W4SF1G-REV-5 (nit): the lane sidecar's `--- verbatim tails ---`
//!       carries the real gate output.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const IMPL_DOC: &str = "docs/tracku/W4_SHAREDFRAME_1GIB.md";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w4-sharedframe-1gib.cmd.txt";
    const REVIEW: &str = "docs/reviews/REVIEW_W4_SHAREDFRAME_1GIB.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W4_SHAREDFRAME_1GIB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w4-sharedframe-1gib.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — same convention the
    /// r_rev_w4_sharedframe_1gib sibling carries (a bare next-line
    /// slicer over-runs `pub(crate) fn` successors).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src
            .find(sig)
            .unwrap_or_else(|| panic!("{sig} missing from space.rs"));
        let tail = &src[start..];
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
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// F-W4SF1G-REV-1 closure is load-bearing: the bound-domain claim
    /// row and its overlap probe are sized to the leaf extent, not one
    /// 4 KiB seed — the ledger's non-overlap invariant now sees every
    /// page a leaf install makes DMA-translatable.
    #[test]
    fn f1_bound_domain_claim_row_leaf_sized() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_map(");
        let plant = body
            .find("let mapping = crate::dma_domain::DmaMapping {")
            .expect("dma plant");
        let lit: String = body[plant..].chars().take(400).collect();
        assert!(
            !lit.contains("len: 4096") && lit.contains("len: leaf_size"),
            "bound-domain claim row still 4 KiB-shaped for leaf installs"
        );
        assert!(
            !body.contains("m.iova < gpa + 4096") && body.contains("m.iova < gpa + leaf_size"),
            "bound-domain overlap probe still covers only the first page"
        );
    }

    /// F-W4SF1G-REV-2 closure: the coverage-loop bound comment names
    /// the real `SHAREDFRAME_MAX_PAGES` figure.
    #[test]
    fn f2_derive_bound_comment_reaimed() {
        let s = read_anchor(SPACE);
        assert!(
            !s.contains("Bounded: ≤1024 pages"),
            "sharedframe_derive's coverage-loop bound comment unre-aimed"
        );
        assert!(
            s.contains("Bounded: <=524288 pages"), /* Re-aim (w13-guest-oom): source sanitize ≤ -> <= */
            "coverage-loop bound comment lost the real bound"
        );
    }

    /// F-W4SF1G-REV-3 closure: the first w4 census row on every lane
    /// surface names the live dispatch figure — the
    /// `w4-sharedframe-1gib-corr` §13 errata resolves ahead of the
    /// verbatim stale record, A-D1-5's cell reads `arms = 82`, the
    /// sidecar reads `82/84`.
    #[test]
    fn f3_lane_rows_name_live_census() {
        let m = read_anchor(MANIFEST);
        let row = m
            .lines()
            .find(|l| l.starts_with("w4-sharedframe-1gib"))
            .expect("w4 manifest row");
        assert!(
            row.starts_with("w4-sharedframe-1gib-corr")
                && !row.contains("arms = 81")
                && row.contains("arms = 82"),
            "w4 manifest row still quotes the stale census cell"
        );
        // The committed record stays verbatim — amendment rows are
        // immutable under the gate.
        assert!(
            m.lines()
                .any(|l| l.starts_with("w4-sharedframe-1gib (") && l.contains("arms = 81")),
            "the committed w4 record must stay verbatim"
        );
        let f = read_anchor(FREEZE_MD);
        let frow = f
            .lines()
            .find(|l| l.starts_with("| w4-sharedframe-1gib"))
            .expect("w4 freeze row");
        assert!(
            frow.starts_with("| w4-sharedframe-1gib-corr")
                && !frow.contains("arms = 81")
                && frow.contains("arms = 82"),
            "w4 freeze row still quotes the stale census cell"
        );
        let a = read_anchor(AMENDMENT);
        assert!(
            a.contains("`arms = 82`") && !a.contains("`arms = 81`"),
            "A-D1-5 census cell still quotes the stale figure"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("81/84") && sc.contains("82/84"),
            "lane sidecar still quotes the stale 81/84 census"
        );
    }

    /// F-W4SF1G-REV-4 closure: the production-latent backing gate is
    /// disclosed in BOTH the lane doc and the freeze decision text.
    #[test]
    fn f4_production_latency_disclosed() {
        let doc = read_anchor(IMPL_DOC);
        let amend = read_anchor(AMENDMENT);
        assert!(
            doc.contains("latent"),
            "lane doc still lacks the production-latency disclosure"
        );
        assert!(
            amend.contains("latent"),
            "freeze decision text still lacks the production-latency disclosure"
        );
    }

    /// F-W4SF1G-REV-5 closure: the lane sidecar's verbatim tails
    /// section carries real gate output.
    #[test]
    fn f5_sidecar_tails_present() {
        let s = read_anchor(LANE_SIDECAR);
        let tails = s
            .split("--- verbatim tails ---")
            .nth(1)
            .expect("tails marker");
        assert!(
            tails.contains("test result:") && tails.contains("PASS"),
            "lane sidecar's verbatim tails section is empty"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the w1/w2/w3
    /// corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w4-sharedframe-1gib",
            "F-W4SF1G-REV-1",
            "F-W4SF1G-REV-2",
            "F-W4SF1G-REV-3",
            "F-W4SF1G-REV-4",
            "F-W4SF1G-REV-5",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, named lane doc, TRACK-U census,
    /// the central recount cell unchanged on this head.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w4-sharedframe-1gib |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w4-sharedframe-1gib |"))
            .expect("corr row");
        assert!(
            own_row.contains("leaf_size") && own_row.contains("latent"),
            "corr row lost the fix names"
        );
        // The impl/rev rows' Evidence cells record the correction.
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w4-sharedframe-1gib |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w4-sharedframe-1gib |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w4-sharedframe-1gib")
                && rev_row.contains("corr-w4-sharedframe-1gib"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w4_sharedframe_1gib\","));
        assert!(lib.contains("\"| corr-w4-sharedframe-1gib |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w4_sharedframe_1gib;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w4_sharedframe_1gib;"));
        assert!(successor_admits("| corr-w4-sharedframe-1gib |"));
        // Central recount cell unchanged — same-line space.rs edits
        // keep kernel/src LoC at the reviewed head's figure.
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "central recount cell drifted"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W4SF1G-REV-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w4-sharedframe-1gib", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +corr END row over their head */ /* Re-aim (corr-w4-sharedframe-1gib): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w4_sharedframe_1gib::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
