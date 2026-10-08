//! Corrective pins closing rev/w1-reclaim-thread's three findings
//! (docs/reviews/REVIEW-W1-RECLAIM_THREAD.md — REVISE 0c/1M/1m/1n) on
//! `corr/w1-reclaim-thread`, PR into `rev/w1-reclaim-thread`:
//!
//!   F-W1-RECLAIM_THREAD-1 (major): the lane's amendment file
//!       A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md is now admitted by name
//!       in `r_evid_rev1::notes_pinned`'s naming bound with a
//!       `Re-aim (w1-reclaim-thread)` marker — the bound is extended,
//!       never weakened, and the suite's red pin goes green.
//!   F-W1-RECLAIM_THREAD-2 (minor): both push-fail arms roll back for
//!       real via `unclaim_reclaim` — the claimed-set entry is released
//!       and the orphan sweep armed (the REV-03 fallback); the hand
//!       path rolls back outside the RECLAIM_WORK hold so no
//!       work→claimed edge is minted; the lane doc's claim matches the
//!       mechanism (no more "re-enqueues regardless").
//!   F-W1-RECLAIM_THREAD-3 (nit): `reclaim_thread_round`'s scoped-pop
//!       comment now cites the real reason — the work queue and
//!       CAP_SPACE share no legal hold pair, so a held guard would
//!       mint a reversed rank-70→10 edge — not a RECLAIM_WORK scrub
//!       that deliberately does not exist.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const EVID_RS: &str = "kernel/tests/r01a-host/src/r_evid_rev1.rs";
    const LANE_DOC: &str = "docs/tracku/W1_RECLAIM_THREAD.md";
    const REVIEW: &str = "docs/reviews/REVIEW-W1-RECLAIM_THREAD.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w1-reclaim-thread.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Slice a `fn name(` body out of a source blob (to the next
    /// column-0 `fn ` decl or EOF) — same convention as the r_rev_*
    /// siblings.
    fn fn_body<'a>(src: &'a str, decl: &str) -> &'a str {
        let start = src.find(decl).unwrap_or_else(|| panic!("{decl:?} missing"));
        let rest = &src[start..];
        let end = rest[1..].find("\nfn ").map(|i| i + 1).unwrap_or(rest.len());
        &rest[..end]
    }

    /// F-1 closure is load-bearing: the amendment file is admitted BY
    /// NAME in the notes_pinned naming bound, carrying the
    /// `Re-aim (w1-reclaim-thread)` marker — the bound is extended to
    /// cover the lane's own §8 surface table, not bypassed.
    #[test]
    fn f1_amendment_admitted_by_name() {
        let evid = read_anchor(EVID_RS);
        assert!(
            evid.contains("A-G19-1-RECLAIM-THREAD-DOOR-ENQUEUE.md"),
            "naming bound does not admit the amendment file"
        );
        assert!(
            evid.contains("Re-aim (w1-reclaim-thread)"),
            "admission must carry the Re-aim (w1-reclaim-thread) marker"
        );
    }

    /// F-2 closure is load-bearing: `unclaim_reclaim` is a real
    /// roll-back — it removes the claimed-set entry and arms the orphan
    /// sweep — and both push-fail arms call it: the claim pass inside
    /// its CAP_SPACE hold (the CAP_SPACE → CLAIMED edge already
    /// exists), the hand path outside the work hold (the work queue and
    /// the claimed set share rank 70 — un-claim under the work guard
    /// would mint a same-rank edge). `enqueue_pending_reclaim` stays
    /// single-call in the batch (the legitimate Retain arm) — an
    /// in-place re-enqueue of a claimed handle would be the inert
    /// `AlreadyQueued` the review named.
    #[test]
    fn f2_rollback_is_real() {
        let src = read_anchor(SPACE_RS);
        let unclaim = flat(fn_body(&src, "fn unclaim_reclaim("));
        for needle in [
            "CLAIMED_RECLAIM.lock()",
            "swap_remove(pos)",
            "mark_orphan_work()",
        ] {
            assert!(
                unclaim.contains(needle),
                "unclaim_reclaim missing {needle} — not a real roll-back"
            );
        }
        let batch = flat(fn_body(&src, "pub(crate) fn claim_reclaim_batch("));
        assert!(
            batch.contains("unclaim_reclaim(handle)"),
            "claim_reclaim_batch's push-fail arm does not roll back"
        );
        assert_eq!(
            batch
                .matches("enqueue_pending_reclaim(handle,reason)")
                .count(),
            1,
            "the inert AlreadyQueued re-enqueue is still armed"
        );
        let hand_src = fn_body(&src, "fn hand_claims_to_thread(");
        let hand = flat(hand_src);
        assert!(
            hand.contains("unclaim_reclaim(handle)"),
            "hand_claims_to_thread push-fail has no roll-back"
        );
        // The roll-back rides after the work guard's scoped block —
        // un-claiming under the hold would mint a same-rank edge.
        let refused_loop = hand_src
            .find("for handle in refused")
            .expect("no refused roll-back loop");
        let depth: i64 = hand_src[..refused_loop]
            .chars()
            .map(|c| match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            })
            .sum();
        assert_eq!(
            depth, 1,
            "the refused roll-back must run outside the work hold"
        );
    }

    /// F-3 closure is load-bearing: the scoped-pop comment cites the
    /// lock-order reason (no legal hold pair; rank 70 held over a
    /// rank-10 acquire) — the nonexistent RECLAIM_WORK scrub is gone.
    #[test]
    fn f3_comment_cites_lock_order() {
        let src = read_anchor(SPACE_RS);
        let round = fn_body(&src, "fn reclaim_thread_round()");
        assert!(
            round.contains("no legal hold pair"),
            "scoped-pop comment lost the lock-order rationale"
        );
        assert!(
            !round.contains("purges RECLAIM_WORK and would deadlock"),
            "the nonexistent purge claim is still cited"
        );
    }

    /// F-2's doc arm: the lane doc's bound paragraph now matches the
    /// mechanism — pushes cannot fail under the shared bound, and a
    /// violated bound releases the claim to the orphan sweep rather
    /// than re-enqueueing in place.
    #[test]
    fn f2_lane_doc_matches_mechanism() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("unclaim_reclaim"), "doc omits the roll-back");
        assert!(
            !doc.contains("re-enqueues regardless"),
            "the overclaim is still in the lane doc"
        );
        // The review addendum records per-finding closure.
        let review = read_anchor(REVIEW);
        assert!(
            review.contains("corr-w1-reclaim-thread"),
            "review doc missing the corr addendum"
        );
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, TRACK-U census.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| corr-w1-reclaim-thread |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w1_reclaim_thread\","));
        assert!(lib.contains("\"| corr-w1-reclaim-thread |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_corr_w1_reclaim_thread;" || successor_admits(last_mod));
        assert!(successor_admits("pub mod r_corr_w1_reclaim_thread;"));
        assert!(successor_admits("| corr-w1-reclaim-thread |"));
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w1-reclaim-thread", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — 526 exp-revoke tip + fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w1_reclaim_thread::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
