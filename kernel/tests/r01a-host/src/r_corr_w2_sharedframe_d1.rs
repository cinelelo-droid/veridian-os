//! Corrective pins closing rev/w2-sharedframe-d1's three findings
//! (docs/reviews/REVIEW-W2_SHAREDFRAME_D1.md — REVISE 0c/0M/2m/1n) on
//! `corr/w2-sharedframe-d1`, PR into `wave1/integration`:
//!
//!   F-W2-sharedframe-d1-1 (minor): `sharedframe_derive` now gates the
//!       source GuestMemory cap on `cap_names_live_object(&gmem_cap)`
//!       beside `require_valid_cdt` — a recycled slot can no longer
//!       mint a window bound to a dead generation while the coverage
//!       loop consults the NEW object's intervals. Symmetric with the
//!       map door's own stale-cap gate.
//!   F-W2-sharedframe-d1-2 (minor): the CDT child edge is derived
//!       BEFORE `alloc_sharedframe` stamps the registry object — a
//!       derive failure (CDT capacity, or the parent revoked inside
//!       the TOCTOU window `derive_cdt_node` re-checks) refuses the
//!       door with nothing committed; the stranded-object leak the
//!       orphan sweep had to collect is gone.
//!   F-W2-sharedframe-d1-3 (note): `DestroyCspaceReport` carries a
//!       typed `shared_frames_freed` counter, bumped inside
//!       `free_sharedframe` beside the rank-5 event — symmetric with
//!       `gmems_freed` / `dma_domains_freed`.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const REVIEW: &str = "docs/reviews/REVIEW-W2_SHAREDFRAME_D1.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W2_SHAREDFRAME_D1.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w2-sharedframe-d1.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — same convention the
    /// r_rev_w2_sharedframe_d1 sibling carries (a bare next-line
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

    /// F-1 closure is load-bearing: `sharedframe_derive` invokes
    /// `cap_names_live_object(&gmem_cap)` in its gate region — before
    /// the CDT edge derive and the registry stamp (a stale gate placed
    /// after the commit would be dead code). The map door's own gate
    /// is unchanged — the symmetry the review named is now real.
    #[test]
    fn f1_derive_gates_stale_gmem_cap() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_derive(");
        let gate = body
            .find("cap_names_live_object(&src_cap)") /* Re-aim (merge-w4-bzimage-consumer): derive param renamed src_cap at merged tip */
            .expect("derive still skips the live-object gate");
        let edge = body
            .find("derive_cdt_node")
            .expect("cdt edge derive missing");
        assert!(
            gate < edge,
            "live-object gate must precede the commit region"
        );
        let map = fn_body(&s, "fn sharedframe_map(");
        assert!(
            map.contains("cap_names_live_object(&sf_cap)"),
            "map door lost its own stale-cap gate"
        );
    }

    /// F-2 closure is load-bearing: inside `sharedframe_derive` the
    /// `derive_cdt_node` edge derive textually precedes
    /// `alloc_sharedframe` (refuse-before-commit), and the stamped
    /// cap still binds the derived node/gen before `insert_cap_slot`.
    #[test]
    fn f2_edge_derives_before_stamp() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn sharedframe_derive(");
        let edge = body
            .find("derive_cdt_node")
            .expect("cdt edge derive missing");
        let alloc = body.find("alloc_sharedframe").expect("alloc call missing");
        let install = body.find("insert_cap_slot").expect("install call missing");
        assert!(
            edge < alloc && alloc < install,
            "order is not edge -> stamp -> install"
        );
        assert!(
            body.contains("sf_cap.cdt_node = cdt_node")
                && body.contains("sf_cap.cdt_gen = cdt_gen"),
            "minted cap no longer binds the derived edge"
        );
    }

    /// F-3 closure is load-bearing: the report carries the typed
    /// field, `free_sharedframe` bumps it, and `empty()` zero-inits it
    /// — the same three sites gmems_freed/dma_domains_freed occupy.
    #[test]
    fn f3_report_counts_shared_frames() {
        let s = read_anchor(SPACE);
        assert!(
            s.contains("pub shared_frames_freed: usize"),
            "DestroyCspaceReport lacks the typed counter"
        );
        let free = fn_body(&s, "fn free_sharedframe(");
        let bump = free
            .find("shared_frames_freed += 1")
            .expect("free_sharedframe does not bump the counter");
        let event = free
            .find("events.push((CapType::SharedFrame")
            .expect("rank-5 event push missing");
        assert!(bump < event, "counter bump must precede the event");
        // `fn empty()` is not unique in space.rs — scope into the
        // DestroyCspaceReport impl before slicing.
        let impl_start = s
            .find("impl DestroyCspaceReport")
            .expect("DestroyCspaceReport impl missing");
        let empty = fn_body(&s[impl_start..], "fn empty()");
        assert!(
            empty.contains("shared_frames_freed: 0"),
            "DestroyCspaceReport::empty does not zero the counter"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the w1
    /// corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w2-sharedframe-d1",
            "F-W2-sharedframe-d1-1",
            "F-W2-sharedframe-d1-2",
            "F-W2-sharedframe-d1-3",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, named lane doc, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w2-sharedframe-d1 |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w2-sharedframe-d1 |"))
            .expect("corr row");
        assert!(
            own_row.contains("cap_names_live_object") && own_row.contains("shared_frames_freed"),
            "corr row lost the fix names"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w2_sharedframe_d1\","));
        assert!(lib.contains("\"| corr-w2-sharedframe-d1 |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w2_sharedframe_d1;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w2_sharedframe_d1;"));
        assert!(successor_admits("| corr-w2-sharedframe-d1 |"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W2-sharedframe-d1-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w2-sharedframe-d1", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): merged ledger */
            /* Re-aim (corr-w2-sharedframe-d1): +1 END row over the review head's 453 */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w2_sharedframe_d1::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
