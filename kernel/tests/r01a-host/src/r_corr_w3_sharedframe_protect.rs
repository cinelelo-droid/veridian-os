//! Corrective pins closing rev/w3-sharedframe-protect's three findings
//! (docs/reviews/REVIEW_W3_SHAREDFRAME_PROTECT.md — REVISE 0c/0M/1m/2n)
//! on `corr/w3-sharedframe-protect`, PR into `wave1/integration`:
//!
//!   F-W3SP-REV-1 (medium): `shootdown_pending` is honest about leaf
//!       state now — the ShootdownFailed arm writes the committed
//!       demotion into BOTH paired records first, then marks the frame
//!       record pending ("invalidation owed on a LIVE leaf"), and every
//!       pending consumer discriminates leaf state before applying the
//!       drop contract: the door's own pending leg (live leaf ⇒
//!       `clear_mapping_pending` + keep the pair at the demoted word;
//!       absent ⇒ `drop_shared_install_records`),
//!       `sweep_shared_installs`'s fast-path (gated on leaf-not-ours —
//!       a live leaf falls through to the phys-match unmap), and
//!       `unmap_frame_translations`'s pending arm (same gate, which
//!       also repairs row-10 `SYS_FRAME_PROTECT`'s inherited latent
//!       shape). A translating leaf can never outlive its records.
//!   F-W3SP-REV-2 (nit): `update_shared_install_flags` returns `bool`
//!       (`hits &=` on both exact-match halves); the Reprotected arm
//!       blocks on a half-miss, the wedged arm `debug_assert!`s it —
//!       silent pair divergence is a reported refusal now.
//!   F-W3SP-REV-3 (nit): r40_1/r40_2/r40_3 reserved-typed comments
//!       narrowed to row 79 — A-D1-4 armed 78 (and A-30-1 armed 72
//!       before it); machine cells were already correct.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SPACE: &str = "kernel/src/cap/space.rs";
    const REVIEW: &str = "docs/reviews/REVIEW_W3_SHAREDFRAME_PROTECT.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W3_SHAREDFRAME_PROTECT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w3-sharedframe-protect.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice a function body by signature needle -> the next item at
    /// or inside the signature's own indent — same convention the
    /// r_rev_w3_sharedframe_protect sibling carries (a bare next-line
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

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// F-W3SP-REV-1 closure is load-bearing: every pending consumer
    /// discriminates the leaf's state before the drop contract.
    ///
    /// (a) The door's own pending leg: the wedged arm records the
    /// committed demotion in the pair BEFORE marking pending, and the
    /// retry leg — `retry_vspace_shootdown` ACK ⇒ leaf-state branch —
    /// clears the mark and keeps the pair when the leaf still
    /// translates to the frame (`clear_mapping_pending`), dropping only
    /// when the leaf is gone (`drop_shared_install_records`).
    /// (b) `sweep_shared_installs`'s pending fast-path is gated on
    /// leaf-not-ours — a still-translating leaf falls through to the
    /// normal phys-match unmap path (a failed shootdown there re-marks
    /// pending honestly: the PTE really is cleared that time).
    /// (c) `unmap_frame_translations`'s pending arm carries the same
    /// gate — the row-10 `SYS_FRAME_PROTECT` latent shape is repaired
    /// in the shared consumer.
    #[test]
    fn f1_pending_consumers_discriminate_leaf_state() {
        let s = read_anchor(SPACE);
        assert!(
            s.contains("fn clear_mapping_pending("),
            "clear_mapping_pending counterpart missing"
        );
        let door = fn_body(&s, "fn sharedframe_protect(");
        let flat_door = flat(door);
        // Wedged arm: demoted word committed to the pair, then pending.
        let wedged = flat_door
            .find("UnmapError::ShootdownFailed")
            .expect("wedged arm missing");
        let wedged_tail = &flat_door[wedged..];
        assert!(
            wedged_tail.contains("update_shared_install_flags(sf_id,m,new_flags)")
                && wedged_tail.contains("mark_mapping_pending("),
            "wedged arm no longer records the demotion before pending"
        );
        // Pending leg: retry → ACK ⇒ discriminate → keep (clear mark)
        // or drop.
        let retry = flat_door
            .find("retry_vspace_shootdown(")
            .expect("pending leg lost the retry call");
        let leg = &flat_door[retry..];
        let keep = leg
            .find("clear_mapping_pending(")
            .expect("pending leg lost the live-leaf keep arm");
        let drop = leg
            .find("drop_shared_install_records(sf_id,m)")
            .expect("pending leg lost the absent-leaf drop arm");
        assert!(
            keep < drop,
            "live-leaf keep must sit inside the ACK branch ahead of the drop"
        );
        assert!(
            leg.contains("leaf_live") && leg.contains("translate("),
            "pending leg lost the leaf-state discrimination"
        );
        // The mark + the unmark are both on the door's record path.
        assert!(door.contains("mark_mapping_pending("));

        // (b) sweep_shared_installs: pending fast-path gated on
        // leaf-not-ours; a live leaf falls to the translate arm.
        let sweep = fn_body(&s, "fn sweep_shared_installs(");
        let flat_sweep = flat(sweep);
        assert!(
            flat_sweep.contains(
                "pending_shootdown&&vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr))!=Some(frame_phys)"
            ),
            "sweep pending fast-path lost the leaf-state gate"
        );
        // (c) unmap_frame_translations: same gate on the frame-death arm.
        let uft = fn_body(&s, "fn unmap_frame_translations(");
        let flat_uft = flat(uft);
        assert!(
            flat_uft.contains(
                "m.shootdown_pending&&vmm.translate(crate::mm::address::VirtAddr::new(m.user_vaddr))!=Some(phys_base)"
            ),
            "frame-death pending arm lost the leaf-state gate"
        );
        // The doc contract records the live-leaf meaning.
        assert!(
            s.contains("invalidation owed on a LIVE leaf") && s.contains("clear_mapping_pending"),
            "pending contract doc did not record the live-leaf meaning"
        );
    }

    /// F-W3SP-REV-2 closure is load-bearing: the paired-record rewrite
    /// returns its exact-match conjunction and BOTH call sites consume
    /// it — Reprotected blocks on a half-miss; the wedged arm asserts.
    #[test]
    fn f2_update_flags_propagates_match_result() {
        let s = read_anchor(SPACE);
        let body = fn_body(&s, "fn update_shared_install_flags(");
        let flat_body = flat(body);
        assert!(
            flat_body.contains("->bool")
                && flat_body.contains("hits&=frame.update_mapping_flags(")
                && flat_body.contains("hits&=sf.update_install_flags(")
                && flat_body.contains("}else{hits=false;")
                && flat_body.ends_with("hits"),
            "update_shared_install_flags still discards the exact-match bools"
        );
        let door = fn_body(&s, "fn sharedframe_protect(");
        let flat_door = flat(door);
        assert!(
            flat_door.contains("if!self.update_shared_install_flags(sf_id,m,new_flags)")
                && flat_door.contains("debug_assert!(self.update_shared_install_flags("),
            "a call site still discards the match result"
        );
    }

    /// F-W3SP-REV-3 closure is load-bearing: the reserved-typed census
    /// comments name only row 79 — the armed rows (72 by A-30-1, 78 by
    /// A-D1-4) are out of every reserved-typed narration.
    #[test]
    fn f3_reserved_comments_name_only_row_79() {
        let r1 = read_anchor("kernel/tests/r01a-host/src/r40_1.rs");
        let r2 = read_anchor("kernel/tests/r01a-host/src/r40_2.rs");
        let r3 = read_anchor("kernel/tests/r01a-host/src/r40_3.rs");
        assert!(
            !r2.contains("72/78/79") && !r1.contains("72, 78, 79") && !r3.contains("78/79"),
            "reserved-typed comment still names an armed row"
        );
        assert!(
            !r1.contains("72, 78, 79") && !r2.contains("72/78/79") && !r3.contains("78/79"),
            "merged truth: reserved-typed narration names an armed row"
        );
    }

    /// The review doc carries the corrective addendum recording
    /// per-finding closure on this head — same convention the w1/w2
    /// corrective lanes established.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW);
        for needle in [
            "Corrective addendum",
            "corr-w3-sharedframe-protect",
            "F-W3SP-REV-1",
            "F-W3SP-REV-2",
            "F-W3SP-REV-3",
        ] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
    }

    /// Lane bookkeeping: END ledger row, MODS/ROWS/END lib.rs
    /// admissions, own sidecar fields, named lane doc, TRACK-U census,
    /// the central recount cell re-based on this head.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w3-sharedframe-protect |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|line| line.starts_with("| corr-w3-sharedframe-protect |"))
            .expect("corr row");
        assert!(
            own_row.contains("clear_mapping_pending")
                && own_row.contains("update_shared_install_flags"),
            "corr row lost the fix names"
        );
        // The impl/rev rows' Evidence cells record the correction.
        let impl_row = ledger
            .lines()
            .find(|line| line.starts_with("| w3-sharedframe-protect |"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|line| line.starts_with("| rev-w3-sharedframe-protect |"))
            .expect("rev row");
        assert!(
            impl_row.contains("corr-w3-sharedframe-protect")
                && rev_row.contains("corr-w3-sharedframe-protect"),
            "impl/rev Evidence cells did not note the correction"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w3_sharedframe_protect\","));
        assert!(lib.contains("\"| corr-w3-sharedframe-protect |\","));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w3_sharedframe_protect;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(successor_admits("pub mod r_corr_w3_sharedframe_protect;"));
        assert!(successor_admits("| corr-w3-sharedframe-protect |"));
        // Central recount cell re-based on this head (+88 kernel/src
        // LoC, all in cap/space.rs).
        assert!(
            lib.contains("\"recount:kernel_loc\" => \"161_421\", /* Re-aim (sweep-w16-census): kernel/src recount 161_249 -> 161_421 at sweep tip; 248 files / 645 unsafe / 141 asm */" /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — verbatim-delivery consolidation */),
            "central recount cell not re-based to this head"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W3SP-REV-1", "REVISE", "host-model"] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w3-sharedframe-protect", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */
            /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (corr-w3-sharedframe-protect): +1 corr END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w3_sharedframe_protect::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
    }
}
