//! Phase 41-corr (p41/corr) — the F-40-1-5 `entry.window` corrective.
//!
//! The freeze §10 known-divergence clause (verbatim): `SYS_VIRTIO_DMA_UNMAP`
//! (row 46) unmaps + flushes the virtio DMA window but never cleared
//! `handoff.rs`'s `get_or_insert`-created `entry` record — a re-claim after
//! unmap read a stale `entry.window`. The corrective: on the arm's success
//! path (post unmap + post domain-scoped flush) the arm retires the
//! recorded window through `VirtioDeviceEntry::clear_window_on_unmap` —
//! the record's lifecycle completing under the same authority that
//! registered it (R0_8), inside the same table hold. Failure arms return
//! before the clear — a failed unmap keeps the window live, and the
//! record with it. The wire does not change: the frozen row already reads
//! "unmaps + flushes"; removing the residual the contract never licensed
//! is inside the arm's contract — the manifest stays byte-identical, no
//! §13 amendment.
//!
//! BOUND: no in-tree consumer calls `SYS_VIRTIO_DMA_UNMAP` (the census's
//! F-40-1-5 record stands — `libveridian::virtio_dma_unmap` is an
//! uncalled wrapper; the virtio-blk teardown arc deliberately does not
//! unmap — `crates/virtio-blk-driver/src/main.rs` hands unmap+IOTLB to
//! the broker-mediated revoke). No surviving TCG carrier exercises
//! unmap→re-claim honestly, so the TCG leg is a named carry — the
//! structural fix is pinned host-side here, never fabricated.

#[cfg(test)]
mod tests {
    use crate::pci::device::Bdf;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::virtio::handoff::{
        record_window, register_device, reset_devices, with_entry, DmaWindow, VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HANDOFF: &str = "kernel/src/virtio/handoff.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const PLAN: &str = "PLAN-PHASE41.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r41-corr.cmd.txt";

    /// The dispatch-arm slice for row 46: from the `SYS_VIRTIO_DMA_UNMAP`
    /// pattern line to the next arm's pattern (`SYS_VIRTIO_BIND`).
    fn unmap_arm_slice(src: &str) -> &str {
        let start = src
            .find("SYS_VIRTIO_DMA_UNMAP =>")
            .expect("the SYS_VIRTIO_DMA_UNMAP arm is absent");
        let tail = &src[start..];
        let end = tail
            .find("SYS_VIRTIO_BIND =>")
            .expect("the next dispatch arm (SYS_VIRTIO_BIND) is absent");
        &tail[..end]
    }

    /// Fresh registered entry; caller holds TEST_LOCK. Returns the
    /// table handle.
    fn fresh_device() -> u64 {
        reset_devices();
        register_device(
            create_mock_device(),
            create_mock_authority(),
            create_broker_mmio_grant(),
            Bdf {
                segment: 0,
                bus: 0,
                device: 4,
                function: 0,
            },
        )
        .expect("registration ok")
    }

    const W1: DmaWindow = DmaWindow {
        iova: 0x1000_0000,
        hpa: 0x3000_0000,
        len: 0x1_0000,
    };
    const W2: DmaWindow = DmaWindow {
        iova: 0x2000_0000,
        hpa: 0x5000_0000,
        len: 0x1_0000,
    };

    // ── source probes: the arm's structure ─────────────────────────────

    /// The arm's success path retires the record through the handoff
    /// seam: `clear_window_on_unmap` runs inside the `Some(domain)`
    /// branch, after the real unmap and after the domain-scoped flush,
    /// on the entry the same held table hands mutably.
    #[test]
    fn arm_success_path_clears_record_source_probe() {
        let src = read_anchor(SYSCALL);
        let arm = unmap_arm_slice(&src);
        let clear = arm
            .find("clear_window_on_unmap(iova, len)")
            .expect("the arm never retires the window record");
        // 39.2-corr re-aim: the call is now `let removed = match
        // crate::iommu::unmap_domain_iova(domain, Iova(iova), len)` —
        // it returns the retired record so the arm can release the
        // record's frame retention inside the same hold.
        let unmap = arm
            .find("crate::iommu::unmap_domain_iova(")
            .expect("the arm's real unmap is absent");
        let flush = arm
            .find("flush_iotlb_domain(domain)")
            .expect("the domain-scoped flush is absent");
        // Ordering: unmap → flush → clear — the clear is the epilogue,
        // never ahead of the invalidation it completes.
        assert!(
            unmap < flush && flush < clear,
            "the clear must follow the successful unmap + flush"
        );
        // The clear mutates the entry through the already-held table —
        // one critical section with the unmap+flush, no split lock.
        assert!(
            arm.contains("table[idx].as_mut()"),
            "the record must be retired inside the arm's table hold"
        );
        // Exactly one retirement site.
        assert_eq!(
            arm.matches("clear_window_on_unmap").count(),
            1,
            "the clear must exist exactly once on the success path"
        );
    }

    /// Failure arms never reach the clear: every `return u64::MAX` in
    /// the arm precedes it, and the `None`-domain branch still refuses
    /// fail-closed before any bookkeeping change.
    #[test]
    fn failure_arms_never_clear_source_probe() {
        let src = read_anchor(SYSCALL);
        let arm = unmap_arm_slice(&src);
        let clear = arm
            .find("clear_window_on_unmap")
            .expect("the arm never retires the window record");
        let none_arm = arm
            .find("None => return u64::MAX")
            .expect("the domain-less branch must stay fail-closed");
        // Control flow: the `None` arm is the clear's mutually-
        // exclusive sibling — reaching it never reaches the clear.
        // Every failure return on the success path (the linear prefix
        // + inside `Some(domain)`) must precede the clear.
        assert!(none_arm > clear, "the None arm must stay the disjoint sibling");
        for (pos, _) in arm[..none_arm].match_indices("return u64::MAX") {
            assert!(
                pos < clear,
                "a success-path failure return sits after the record retirement"
            );
        }
        // The `None` arm retires nothing: no clear after it.
        assert!(
            !arm[none_arm..].contains("clear_window_on_unmap"),
            "the domain-less branch must not touch the record"
        );
        // Re-aim (w25-dma-atomicity, F-DMA-3): the redundant post-unmap
        // invalidate is now log-and-continue — it still precedes the
        // bookkeeping legs, but its failure no longer wedges the
        // release + window clear (that early-return WAS the defect).
        let flush_pos = arm
            .find("if let Err(err) = crate::iommu::flush_iotlb_domain(domain)")
            .expect("redundant flush call absent");
        assert!(
            flush_pos < clear,
            "the redundant flush must precede the clear"
        );
        assert!(
            arm[flush_pos..clear].contains("DMA_UNMAP redundant invalidate residue"),
            "the redundant flush's residue log is gone"
        );
        let unmap_err = arm
            .find("crate::iommu::unmap_domain_iova(")
            .unwrap();
        let unmap_err_ret = arm[unmap_err..]
            .find("return u64::MAX")
            .map(|p| unmap_err + p)
            .expect("unmap error return absent");
        assert!(unmap_err_ret < clear, "the unmap error return must precede the clear");
    }

    /// The retirement predicate is exact-match on `(iova, len)` — the
    /// same lifecycle discipline `unmap_iova` applies to the domain's
    /// own `mappings` ledger — and the `record_window`/`get_or_insert`
    /// first-wins contract is unchanged (the needle stays at
    /// handoff.rs:362, the r40_rev_corr pin's anchor — re-aim
    /// a-virt-corr: the F-VIRT-1-2 caps-validation block shifted it).
    #[test]
    fn clear_method_exact_match_and_first_wins_intact_source_probe() {
        let handoff = read_anchor(HANDOFF);
        for needle in [
            "pub fn clear_window_on_unmap(&mut self, iova: u64, len: u64) -> bool",
            "w.iova == iova && w.len == len",
            "self.window = None",
        ] {
            assert!(handoff.contains(needle), "handoff.rs missing: {needle}");
        }
        // The first-wins writer is untouched: the residual's *creation*
        // shape is unchanged; the corrective adds the removal path.
        assert!(
            handoff.lines().nth(378).unwrap().contains("get_or_insert"),
            "the entry.window get_or_insert needle drifted off :362"
        );
        // The iommu layer's own ledger still removes on exact
        // (iova, len) match — the predicate the corrective mirrors.
        let iommu = read_anchor("kernel/src/iommu/mod.rs");
        assert!(
            iommu.contains("mapping.iova == iova && mapping.len == len"),
            "unmap_iova's exact-match record removal is gone"
        );
    }

    // ── exercised pins: the record lifecycle host-side ─────────────────

    /// The claim→unmap→re-claim arc: record W1, retire it as the
    /// unmap's success path does (the same `table[idx].as_mut()` +
    /// `clear_window_on_unmap` sequence the arm runs), then re-claim —
    /// `get_or_insert` admits the FRESH window; the stale W1 triple is
    /// gone. Before the corrective the re-claim kept serving W1's
    /// retired HPA.
    #[test]
    fn claim_unmap_reclaim_reads_fresh_window() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let handle = fresh_device();

        record_window(handle, W1).expect("record W1");
        // The arm's success-path sequence verbatim: same held table,
        // same mutable entry, same call.
        {
            let mut table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_mut().expect("entry live");
            assert!(
                entry.clear_window_on_unmap(W1.iova, W1.len),
                "the matching record must retire"
            );
            assert!(entry.window.is_none(), "the stale record must be gone");
        }
        // Re-claim: get_or_insert now admits the fresh window.
        record_window(handle, W2).expect("record W2");
        let win = with_entry(handle, |e| e.window).flatten().expect("window recorded");
        assert_eq!(
            (win.iova, win.hpa, win.len),
            (W2.iova, W2.hpa, W2.len),
            "the re-claim must read the fresh window, never the stale one"
        );
    }

    /// The defect shape pinned so the corrective's value is visible:
    /// absent the retire, `get_or_insert` keeps the stale record —
    /// a re-claim of W2 reports W1's (retired) hpa.
    #[test]
    fn stale_window_defect_shape_demonstrated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let handle = fresh_device();

        record_window(handle, W1).expect("record W1");
        // No retirement — the divergence the freeze recorded.
        // Re-aim (orch4-triage): 017b4523c (fix-w25-dma-record F-DMA-6, one-window
        // contract) makes a second, different window an explicit WindowConflict
        // instead of silently keeping the stale first-wins record.
        assert!(matches!(
            record_window(handle, W2),
            Err(crate::virtio::handoff::HandoffError::WindowConflict)
        ));
        let win = with_entry(handle, |e| e.window).flatten().expect("window recorded");
        assert_eq!(
            (win.iova, win.hpa),
            (W1.iova, W1.hpa),
            "without the retire, the first-wins record serves the stale window"
        );
    }

    /// A disjoint or partially-matching unmap retires nothing: the
    /// record names a window nobody unmapped, so it stays live.
    /// (Clearing it would manufacture the inverse bug — a live window
    /// with no provenance record.)
    #[test]
    fn disjoint_or_partial_unmap_leaves_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let handle = fresh_device();

        record_window(handle, W1).expect("record W1");
        {
            let mut table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_mut().expect("entry live");
            // Disjoint iova.
            assert!(!entry.clear_window_on_unmap(W2.iova, W1.len));
            // Same iova, different len — the exact-match predicate
            // refuses (the record still claims the full window).
            assert!(!entry.clear_window_on_unmap(W1.iova, W1.len / 2));
            // Same len, shifted base.
            assert!(!entry.clear_window_on_unmap(W1.iova + W1.len, W1.len));
            assert!(entry.window.is_some(), "a live record must survive");
        }
        let win = with_entry(handle, |e| e.window).flatten().expect("window recorded");
        assert_eq!((win.iova, win.hpa), (W1.iova, W1.hpa));
    }

    /// A "failed unmap" analogue at the record layer: an inactive
    /// device rejects further window recording (the lifecycle gate
    /// `record_window` already carries), and `clear_window_on_unmap`
    /// on an empty record is a no-op — retirement is idempotent.
    #[test]
    fn record_lifecycle_gates_hold() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let handle = fresh_device();

        // No record yet: clearing is a no-op false, not a panic.
        {
            let mut table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_mut().expect("entry live");
            assert!(!entry.clear_window_on_unmap(W1.iova, W1.len));
        }
        record_window(handle, W1).expect("record W1");
        {
            let mut table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_mut().expect("entry live");
            entry.active = false;
        }
        // Inactive: record_window refuses — the lifecycle gate stands.
        assert!(record_window(handle, W2).is_err());
    }

    // ── the freeze surface: byte-identical, no amendment ───────────────

    /// The wire is unchanged: the manifest's row-46 surface entries are
    /// verbatim (arm membership + cfg gate + the iommu-program cfg-block
    /// + the `0` tail + the §3 row text) — the corrective lands inside
    /// the arm's body, which the derived manifest does not watch, so the
    /// committed manifest stays byte-identical and no §13 record is
    /// required. The §10 clause itself is not edited — it records what
    /// the freeze found; closing the schedule is not an amendment.
    #[test]
    fn freeze_surface_byte_identical_source_probe() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "arm SYS_VIRTIO_DMA_UNMAP cfg(feature = \"virtio\")",
            "cfg-block SYS_VIRTIO_DMA_UNMAP cfg(feature = \"iommu-program\")",
            "tail SYS_VIRTIO_DMA_UNMAP -> 0",
            "SYS_VIRTIO_DMA_UNMAP: u64 = 46",
            "row 46 = SYS_VIRTIO_DMA_UNMAP | RDI=dev, RSI=iova, RDX=len | 0 | MAX | VirtioDevice+WRITE | §3.2 — real unmap iommu-program-gated; implemented-unserved (§10)",
        ] {
            assert!(manifest.contains(needle), "manifest missing: {needle}");
        }
        // The freeze doc's §10 clause stands verbatim (the finding's
        // record is historical fact — the corrective is its named
        // schedule executing).
        let doc = read_anchor(FREEZE);
        for needle in [
            "F-40-1-5",
            "known divergence",
            "entry.window",
            "handoff.rs:362",
        ] {
            assert!(doc.contains(needle), "freeze doc missing: {needle}");
        }
    }

    // ── the bound: no in-tree consumer of row 46 ───────────────────────

    /// The TCG leg's named bound, machine-checked — **discharged at
    /// 41-ev**: the census stood at zero in-tree callers when this lane
    /// ran (libveridian wrapper only; the virtio-blk teardown
    /// deliberately delegates unmap+IOTLB to the broker-mediated
    /// revoke, `Do not unmap here`). 41-ev's `vblk_ev_unmap_reclaim`
    /// arc IS the carry's named consumer — three call sites in the pt
    /// live leg (the unmap→re-claim arc plus the never-mapped and
    /// zero-length edge legs).
    #[test]
    fn tcg_leg_bound_no_unmap_consumer() {
        let wrapper = read_anchor("libveridian/src/syscalls.rs");
        assert!(
            wrapper.contains("pub fn virtio_dma_unmap(cap_cptr: u64, iova: u64, len: u64)"),
            "the libveridian wrapper drifted"
        );
        // Call sites outside the wrapper definition: pt_leg.rs carries
        // the ev consumer's three (arc + stale edge + zero edge); every
        // other file must name it only in a comment/doc, never a call.
        for (rel, allow) in [
            ("vmm_smoke/src/pt_leg.rs", 3usize),
            ("crates/virtio-blk-driver/src/main.rs", 0),
            ("init/src/main.rs", 0),
        ] {
            let src = read_anchor(rel);
            let calls = src.matches("virtio_dma_unmap(").count();
            assert_eq!(
                calls, allow,
                "{rel} gained a virtio_dma_unmap call site — re-check the TCG bound"
            );
        }
        let blk = read_anchor("crates/virtio-blk-driver/src/main.rs");
        assert!(
            blk.contains("Do not unmap here"),
            "the blk teardown's unmap delegation note is gone — re-check the bound"
        );
    }

    // ── lane bookkeeping: ledger row + sidecar ─────────────────────────

    /// One `| 41-corr | ... | done |` row at the END of `## Ledger`
    /// (P41-R7's append-only convention), and the sidecar exists.
    #[test]
    fn ledger_row_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r41-corr.cmd.txt sidecar is absent");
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
            .find(|l| l.starts_with("| 41-corr |") )
            .expect("ledger missing the 41-corr row");
        assert!(
            row.contains("done") && row.contains("phase41 41-corr:"),
            "the 41-corr ledger row is incomplete: {row}"
        );
        // The row lands at the ledger's END — only the phase's remaining
        // named rows may follow.
        let tail_after = ledger.split("| 41-corr |").nth(1).unwrap_or("");
        for row_id in tail_after
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(row_id, "41.6" | "41-rev" | "41-ev"),
                "unexpected ledger row after 41-corr's: {row_id}"
            );
        }
    }
}
