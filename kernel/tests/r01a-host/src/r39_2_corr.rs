//! Phase 39.2-corr (p39/corr-2) — the 39.2 audit cycle's corrective.
//!
//! F-39-2-A: `SYS_VIRTIO_DMA_MAP` installed SLPT IOVA→HPA records with
//! zero frame retention — asymmetric with `SYS_DMA_MAP`'s
//! `dma_ref_count` pin (`space.rs:4077`). The corrective mirrors the
//! same mechanism (the architect's ruling (a)): `dma_map_and_record`
//! retains every frame object the resolved HPA range covers BEFORE
//! the SLPT install — a covered page with no live `FrameObject`
//! refuses fail-closed, an install failure unwinds the bump — and
//! `SYS_VIRTIO_DMA_UNMAP`'s success path releases it inside the same
//! CAP_SPACE → VIRTIO_DEVICES → SMOKE_MANAGER hold that retires the
//! window record (the arm takes CAP_SPACE ahead of the table — the
//! established order — so the two bookkeeping halves die together).
//! The decrement keys on the removed `DmaMapping`'s own `hpa`, so a
//! non-windowed record still frees its frames; the broker-mediated
//! `revoke_domain_mappings` (revoke + held-drain arms) releases per
//! retired record through the caller's space hold. No wire change —
//! MAP's contract already installs and UNMAP already unmaps; the
//! retention is internal bookkeeping, the manifest stays
//! byte-identical, no §13 amendment.
//!
//! F-39-2-B: `virtio-blk-driver`'s STORE_CHUNK bound `off +
//! D3_CHUNK_BYTES > 2048` wrapped at `off >= 2^64-48` — the wrap
//! admitted straight into `stage[off..]`, a slice panic in all
//! builds, on both consume legs (mailbox `req[1]` :1949, door
//! `out[5]` :2139). Checked arithmetic (`checked_add` +
//! `is_none_or`) refuses tipado on both legs, symmetric. The
//! same-axis eager `count as usize * 512` multiplies (the 2^55
//! debug-panic class the audit named at :1918/:1966/:2088/:2156)
//! reorder their `count` bound ahead of the multiply on all four
//! sites. The d3-wire fuzz harness gains STORE_CHUNK/STORE_RANGE
//! legs carrying the verbatim bounds, and four wrap-boundary cases
//! join the committed corpus.
//!
//! GATE-TRACE (F-39-2-A, all three reclaim surfaces): retype —
//! caught-by-gate (a frame only dies through `free_frame_object`/
//! `free_orphan`/`reclaim_pins`, all consulting `dma_ref_count`;
//! exercised pin below). `destroy_vspace` — caught-by-gate (the
//! sweep skips cap-owned leaves via `cap_owns_phys`; a live
//! FrameObject is registry-owned, never leaf-swept). `gmem_unmap` —
//! caught-by-gate (it unmaps translations only; the object survives
//! to the reclaim gate). No fallback surface needed.
//!
//! BOUND: no in-tree TCG consumer writes a wrap-boundary STORE_CHUNK
//! — the scripted ptvblk legs drive ordinary block I/O. The refusal
//! is pinned host-side (corpus verdicts + source probes); the TCG
//! ptvblk re-run is the non-regression floor (MAP/UNMAP exercised
//! live, device still works), never fabricated refusal evidence.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::pmm::PMM;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const BLK: &str = "crates/virtio-blk-driver/src/main.rs";
    const VMM: &str = "kernel/src/mm/vmm.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const PLAN: &str = "PLAN-PHASE39.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r39-2-corr.cmd.txt";
    const EXPECTED: &str = "conformance/fuzz/corpus/d3-wire/expected.txt";
    const GEN: &str = "conformance/fuzz/tools/gen_corpus.py";
    const HARNESS: &str = "conformance/fuzz/src/harness/d3_wire.rs";

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    /// The `dma_map_and_record` body — from its signature to the
    /// non-program stub that follows.
    fn map_fn_slice(src: &str) -> &str {
        let start = pos(src, "fn dma_map_and_record(\n    handle: u64");
        let tail = &src[start..];
        let end = pos(tail, "#[cfg(all(feature = \"virtio\", not(feature = \"iommu-program\")))]");
        &tail[..end]
    }

    /// The dispatch-arm slice for row 46, same convention r41_corr uses.
    fn unmap_arm_slice(src: &str) -> &str {
        let start = pos(src, "SYS_VIRTIO_DMA_UNMAP =>");
        let tail = &src[start..];
        let end = pos(tail, "SYS_VIRTIO_BIND =>");
        &tail[..end]
    }

    /// r19_reclaim_a2's fixture — a fresh space with a root CNode.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    const FULL_SWEEP: usize = usize::MAX;
    /// `test_create_frame` pins phys_base at `0x1_0000_0000 + slot*0x1000`.
    const fn frame_phys(slot: u64) -> u64 {
        0x1_0000_0000 + slot * 0x1000
    }

    // ── F-39-2-A: the install path's retention ───────────────────────

    /// The anchor resolves: `dma_map_and_record` retains the resolved
    /// HPA range under CAP_SPACE BEFORE `map_domain_iova` installs the
    /// SLPT record — the same `dma_ref_count` mechanism (not a
    /// parallel one), bump via `saturating_add(1)` exactly as
    /// `dma_domain_map` does (Re-aim (corr-w25-fix-capspace-rev): the
    /// pre-heal checked_add->u32::MAX form is gone), and the
    /// install-failure arm unwinds the bump (net-zero — the
    /// architect's "failure arms decrement nothing" reads as nothing
    /// *persists*: the unwind undoes only this call's own bump).
    #[test]
    fn map_path_retains_before_install_source_probe() {
        let src = read_anchor(SYSCALL);
        let f = map_fn_slice(&src);
        let retain = pos(f, "space.dma_retain_phys_range(hpa, len)");
        let install = pos(f, "map_domain_iova(");
        let unwind = pos(f, "space.dma_release_phys_range(hpa, len)");
        let record = pos(f, "record_window(");
        let lock = pos(f, "crate::cap::space::CAP_SPACE.lock()");
        assert!(
            lock < retain && retain < install && install < unwind && unwind < record,
            "the retain→install→(unwind)→record order drifted"
        );
        // Fail-closed: the retain's refusal returns before install.
        let retain_err = pos(f, "if space.dma_retain_phys_range(hpa, len).is_err()");
        let ret_after = pos(&f[retain_err..], "return u64::MAX") + retain_err;
        assert!(ret_after < install, "a refused retain still installs");
        // The helpers are the same dma_ref_count field — no parallel
        // counter exists for the SLPT path.
        let space_src = read_anchor(SPACE_RS);
        // Re-aim (corr-w25-fix-capspace-rev): the retention counter
        // increments are `saturating_add(1)` post-fix-w25-capspace.
        // Re-aim (fix-w25-pmm-cdt, F-PC-4): decrements route through
        // `Self::dma_ref_dec` -- no bare `saturating_sub(1)` remains.
        for needle in [
            "fn dma_retain_phys_range(",
            "fn dma_release_phys_range(",
            "frame.dma_ref_count",
            "saturating_add(1)",
            "Self::dma_ref_dec(",
        ] {
            assert!(space_src.contains(needle), "space.rs missing: {needle}");
        }
        assert_eq!(
            space_src.matches("dma_ref_count").count() > 0
                && !space_src.contains("slpt_ref_count")
                && !space_src.contains("iommu_ref_count"),
            true,
            "a parallel retention counter appeared — ruling (a) says mirror"
        );
    }

    /// UNMAP-success symmetry: the arm takes CAP_SPACE ahead of
    /// VIRTIO_DEVICES (the established CAP_SPACE → VIRTIO_DEVICES →
    /// SMOKE_MANAGER order — no split-lock window), and inside the
    /// `Some(domain)` hold the release keyed on the removed record's
    /// `hpa` retires beside `clear_window_on_unmap`. Every failure arm
    /// still returns before the pair.
    #[test]
    fn unmap_arm_single_hold_retire_source_probe() {
        let src = read_anchor(SYSCALL);
        let arm = unmap_arm_slice(&src);
        let space_lock = pos(
            arm,
            "#[cfg(feature = \"iommu-program\")]\n            let mut space = crate::cap::space::CAP_SPACE.lock();",
        );
        let table_lock = pos(arm, "let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();");
        assert!(
            space_lock < table_lock,
            "CAP_SPACE must precede VIRTIO_DEVICES — the established order"
        );
        let unmap = pos(arm, "crate::iommu::unmap_domain_iova(");
        let flush = pos(arm, "flush_iotlb_domain(domain)");
        let release = pos(arm, "space.dma_release_phys_range(m.hpa.0, m.len)");
        let clear = pos(arm, "clear_window_on_unmap(iova, len)");
        // unmap → flush → release → clear — both halves inside the hold.
        assert!(unmap < flush && flush < release && release < clear);
        // Failure arms decrement nothing: every failure return precedes
        // the release.
        let none_arm = pos(arm, "None => return u64::MAX");
        assert!(none_arm > release, "the None arm moved");
        for (p, _) in arm[..none_arm].match_indices("return u64::MAX") {
            assert!(p < release, "a failure return sits after the release");
        }
        // The removed record's own hpa keys the release — a
        // non-windowed mapping still frees (never `entry.window.hpa`).
        assert!(arm.contains("if let Some(m) = removed"));
        assert!(
            !arm.contains("window.hpa"),
            "the release must key on the removed record, not the window"
        );
    }

    /// `unmap_iova` returns the retired record and both retire paths
    /// release retention through the caller's space hold: the UNMAP
    /// arm (via `unmap_domain_iova`) and `revoke_domain_mappings`
    /// (per-record, keyed on `m.hpa.0`/`m.len`); the free wrapper takes
    /// CAP_SPACE itself so callers holding nothing keep the order.
    #[test]
    fn retire_paths_release_through_space_source_probe() {
        let src = read_anchor(IOMMU_MOD);
        for needle in [
            "-> Result<Option<DmaMapping>, IommuError>",
            "let removed = domain\n            .mappings",
            "space: &mut crate::cap::space::CapabilitySpace,\n    ) -> Result<usize, IommuError>",
            "if let Some(m) = self.unmap_iova(domain, Iova(iova), len)?",
            "space.dma_release_phys_range(m.hpa.0, m.len)",
            "self.revoke_domain_mappings(live_did, space)",
        ] {
            assert!(src.contains(needle), "iommu/mod.rs missing: {needle}");
        }
        // The free wrapper acquires CAP_SPACE *before* SMOKE_MANAGER.
        let free = pos(&src, "pub fn revoke_domain_mappings(domain: DmaDomainId)");
        let tail = &src[free..free + 800];
        let space_lock = pos(tail, "CAP_SPACE.lock()");
        let mgr_lock = pos(tail, "SMOKE_MANAGER\n        .lock()");
        assert!(
            space_lock < mgr_lock,
            "the free wrapper must take CAP_SPACE before SMOKE_MANAGER"
        );
    }

    /// Exercised host cell (i)/(ii)/(iii): retain over a created
    /// frame's phys pins `dma_ref_count`; the retype-while-SLPT-mapped
    /// class now refuses tipado — the cap is revoked away and the
    /// reclaim sweep CANNOT free the frame (the previously-passing
    /// retype-while-mapped path now hits the `dma_ref_count` gate the
    /// record shares with `SYS_DMA_MAP`); the release decrements
    /// exactly once and the next sweep collects it.
    #[test]
    fn retained_frame_survives_orphan_sweep_release_frees() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let frame_id = space.test_create_frame(root, 1).expect("frame");
        let phys = frame_phys(1);

        // (i) the bump: one distinct frame retained.
        assert_eq!(space.dma_retain_phys_range(phys, 0x1000).unwrap(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);

        // (ii) retype-while-mapped refuses tipado: the sweep hits the
        // gate — the frame outlives its last cap while SLPT-retained.
        space.test_remove_cap(root, 1);
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.pinned >= 1, "the SLPT-retained frame must pin");
        assert!(
            space.frame_object(frame_id).is_some(),
            "a retained frame must survive the sweep (F-39-2-A closed)"
        );

        // (iii) the release decrements exactly once — and the next
        // sweep collects.
        assert_eq!(space.dma_release_phys_range(phys, 0x1000), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        let report = space.orphan_sweep(FULL_SWEEP);
        assert!(report.freed >= 1);
        assert!(space.frame_object(frame_id).is_none());
    }

    /// (iii) the failure-arm direction, host-side: a retain over a
    /// range whose tail page has no live `FrameObject` refuses AND
    /// rolls the partial bump back — a mid-range hole is not left
    /// half-retained. Distinct objects each bump once; the dedup
    /// counts a larger record's frames correctly.
    #[test]
    fn retain_fail_closed_rolls_back_partial_bump() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let frame_id = space.test_create_frame(root, 1).expect("frame");
        let phys = frame_phys(1);

        // Two-page range: page 1 resolves, page 2 has no object.
        assert!(space.dma_retain_phys_range(phys, 0x2000).is_err());
        assert_eq!(
            space.frame_object(frame_id).unwrap().dma_ref_count(),
            0,
            "the refused retain must leave no partial bump"
        );

        // Re-retain the single page succeeds — rollback was complete.
        assert_eq!(space.dma_retain_phys_range(phys, 0x1000).unwrap(), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // Releasing a disjoint range frees nothing on this frame.
        assert_eq!(space.dma_release_phys_range(phys + 0x8000, 0x1000), 0);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        // Releasing a superset range decrements this frame once (the
        // walk is phys-keyed, dedup per distinct object).
        assert_eq!(space.dma_release_phys_range(phys, 0x2000), 1);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);

        // Two adjacent objects in one range: each bumps once.
        let frame_id_b = space.test_create_frame(root, 2).expect("frame b");
        assert_eq!(space.dma_retain_phys_range(phys, 0x2000).unwrap(), 2);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        assert_eq!(space.frame_object(frame_id_b).unwrap().dma_ref_count(), 1);
        assert_eq!(space.dma_release_phys_range(phys, 0x2000), 2);
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        assert_eq!(space.frame_object(frame_id_b).unwrap().dma_ref_count(), 0);
    }

    /// (iv) the gate-trace verdicts, machine-checked per surface.
    /// retype/reclaim: `free_frame_object` refuses while
    /// `dma_ref_count > 0` and `reclaim_pins` names the reason;
    /// destroy_vspace: the leaf sweep consults `cap_owns_phys` (a
    /// retained FrameObject is cap-owned → the leaf's frame is never
    /// PMM-freed); gmem_unmap: unmaps translations only — no frame
    /// free path exists in it; the surviving `mappings.clear()` drain
    /// arm is `#[cfg(all(test, not(iommu-program)))]` — never coexists
    /// with the retention cfg.
    #[test]
    fn gate_trace_all_reclaim_surfaces_source_probe() {
        let space_src = read_anchor(SPACE_RS);
        // retype/sweep surface: the gate fires before any free —
        // `has_dma_ref` refuses while the covering frame's
        // `dma_ref_count > 0`, and `reclaim_pins` names the reason.
        let gate = pos(&space_src, "let has_dma_ref = self");
        let gate_tail = &space_src[gate..gate + 600];
        assert!(gate_tail.contains("frame.dma_ref_count > 0"));
        assert!(gate_tail.contains("if has_dma_ref {\n            return false;\n        }"));
        let pins = pos(&space_src, "fn reclaim_pins(");
        let pin_arm = pos(&space_src[pins..], "PinReason::DmaRefCount") + pins;
        assert!(pin_arm > pins, "reclaim_pins lost its DmaRefCount arm");
        // destroy_vspace: the sweep's cap-ownership consult.
        let vmm_src = read_anchor(VMM);
        assert!(
            vmm_src.contains("cap_space.cap_owns_phys(leaf_phys)"),
            "destroy_vspace's cap-owned-leaf skip is gone — the destroy \
             surface would bulk-free retained frames (fallback would be \
             owed)"
        );
        // gmem_unmap: no free path — translation clear only.
        let gmem = pos(&space_src, "fn gmem_unmap(");
        let gmem_tail = &space_src[gmem..gmem + 2500];
        for needle in ["gmem.unmap_4k(gpa)"] {
            assert!(gmem_tail.contains(needle), "gmem_unmap missing: {needle}");
        }
        assert!(
            !gmem_tail.contains("free_frame_object") && !gmem_tail.contains("free_orphan"),
            "gmem_unmap must not free frames — the reclaim gate carries it"
        );
        // The drain arm's blanket clear is test-only, disjoint from the
        // retention cfg.
        let iommu_src = read_anchor(IOMMU_MOD);
        let clear = pos(&iommu_src, "mappings.clear()");
        let guard = iommu_src[..clear]
            .rfind("#[cfg(all(test, not(feature = \"iommu-program\")))]")
            .expect("the drain arm lost its cfg guard");
        assert!(
            clear - guard < 4000,
            "the cfg guard is no longer adjacent to mappings.clear()"
        );
    }

    // ── F-39-2-B: the checked bounds ─────────────────────────────────

    /// Both consume legs refuse tipado on checked arithmetic, and the
    /// compute-then-check shape is gone — zero remaining `off +
    /// d3::D3_CHUNK_BYTES` unchecked adds in the driver (the svc-
    /// readback echo leg carries the same checked bound against
    /// `echo.len()` — the same-class adjacent site closed with it).
    #[test]
    fn store_chunk_checked_add_both_legs_source_probe() {
        let src = read_anchor(BLK);
        assert_eq!(
            src.matches("off.checked_add(d3::D3_CHUNK_BYTES).is_none_or(|end| end > 2048)")
                .count(),
            2,
            "the checked bound must land on exactly the two STORE_CHUNK legs"
        );
        assert_eq!(
            src.matches("off\n                .checked_add(d3::D3_CHUNK_BYTES)").count(),
            1,
            "the svc-readback echo leg lost its checked bound"
        );
        assert_eq!(
            src.matches("off + d3::D3_CHUNK_BYTES").count(),
            0,
            "an unchecked `off + D3_CHUNK_BYTES` survives"
        );
        // The mailbox leg checks req[1]; the door leg checks out[5].
        assert!(src.contains("let off = req[1] as usize;"));
        assert!(src.contains("let off = out[5] as usize;"));
        // Refusal is typed, symmetric: the same err_marker +
        // D3_OP_ERR shape both legs already carried.
        assert!(src.matches("err_marker(w0, \"oversized-range\")").count() >= 6);
    }

    /// The same-axis multiply class closed: on all four sites the
    /// `count` bound runs BEFORE `count as usize * 512` — the eager
    /// multiply-ahead-of-bound shape is gone.
    #[test]
    fn range_count_bound_precedes_multiply_source_probe() {
        let src = read_anchor(BLK);
        let mul = "byte_len = count as usize * 512";
        let bound = "count == 0 || count > g3::D3_MAX_SECTORS";
        assert_eq!(src.matches(mul).count(), 4, "multiply sites drifted");
        assert_eq!(src.matches(bound).count(), 4, "bound sites drifted");
        // Every multiply is lexically after its bound in the same leg.
        let mut cursor = 0usize;
        for _ in 0..4 {
            let b = pos(&src[cursor..], bound) + cursor;
            let m = pos(&src[cursor..], mul) + cursor;
            assert!(b < m, "a `count * 512` still precedes its bound");
            cursor = m + mul.len();
        }
    }

    /// The corpus feed landed: the harness carries both store legs
    /// (verbatim bound shape — `checked_add` for STORE_CHUNK, bound-
    /// first for STORE_RANGE), the generator emits the four cases, and
    /// expected.txt pins their refusal-not-panic verdicts.
    #[test]
    fn corpus_wrap_cases_registered_source_probe() {
        let harness = read_anchor(HARNESS);
        assert!(harness.contains("d3::D3_OP_STORE_CHUNK =>"));
        assert!(harness.contains("d3::D3_OP_STORE_RANGE =>"));
        assert!(harness.contains("off.checked_add(d3::D3_CHUNK_BYTES)"));
        assert!(harness.contains("store:refuse"));
        let gen_py = read_anchor(GEN);
        for needle in [
            "store-chunk-wrap",
            "store-chunk-boundary",
            "store-chunk-no-session",
            "store-range-huge-count",
        ] {
            assert!(gen_py.contains(needle), "gen_corpus missing: {needle}");
        }
        let expected = read_anchor(EXPECTED);
        for needle in [
            "018-store-chunk-wrap = hello:ack:0;store:refuse;store:refuse;store:refuse",
            "019-store-chunk-boundary",
            "020-store-chunk-no-session = store:no-session;store:no-session",
            "021-store-range-huge-count",
            "store-range:ack:2048",
        ] {
            assert!(expected.contains(needle), "expected.txt missing: {needle}");
        }
        // The case files themselves exist.
        for case in [
            "018-store-chunk-wrap",
            "019-store-chunk-boundary",
            "020-store-chunk-no-session",
            "021-store-range-huge-count",
        ] {
            assert!(
                anchor_path(&format!("conformance/fuzz/corpus/d3-wire/{case}.hex")).is_file(),
                "corpus case {case}.hex absent"
            );
        }
    }

    // ── the freeze surface + lane bookkeeping ────────────────────────

    /// The no-amendment invariant, machine-checked: the manifest's
    /// rows-45/46 surface entries are verbatim (arm membership, the
    /// iommu-program cfg-block, the `0` tail, the wire constants) —
    /// the corrective lands inside bodies the derived manifest never
    /// watches; no §13 amendment record exists.
    #[test]
    fn no_amendment_manifest_byte_identical_source_probe() {
        let manifest = read_anchor(MANIFEST);
        for needle in [
            "SYS_VIRTIO_DMA_MAP: u64 = 45",
            "SYS_VIRTIO_DMA_UNMAP: u64 = 46",
            "arm SYS_VIRTIO_DMA_MAP cfg(feature = \"virtio\")",
            "arm SYS_VIRTIO_DMA_UNMAP cfg(feature = \"virtio\")",
            "cfg-block SYS_VIRTIO_DMA_UNMAP cfg(feature = \"iommu-program\")",
            "tail SYS_VIRTIO_DMA_UNMAP -> 0",
        ] {
            assert!(manifest.contains(needle), "manifest missing: {needle}");
        }
        // No new wire constant: the syscall space is untouched.
        let abi = read_anchor("kernel/src/syscall/abi.rs");
        assert!(
            !abi.contains("SYS_VIRTIO_DMA") || abi.matches("SYS_VIRTIO_DMA").count() <= 3,
            "a new wire constant appeared — that is an amendment"
        );
    }

    /// One `| 39.2-corr | ... | done |` row at the END of `## Ledger`
    /// (before `## Sign-off`), carrying the commit prefix, and the
    /// sidecar exists.
    #[test]
    fn ledger_row_at_end_and_sidecar() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r39-2-corr.cmd.txt sidecar is absent");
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
            .find(|l| l.starts_with("| 39.2-corr |") )
            .expect("ledger missing the 39.2-corr row");
        assert!(
            row.contains("done") && row.contains("phase39 39-2-corr:"),
            "the 39.2-corr ledger row is incomplete: {row}"
        );
        // At END: no ledger row follows it before the section close.
        let tail_after = ledger.split("| 39.2-corr |").nth(1).unwrap_or("");
        assert_eq!(
            tail_after
                .lines()
                .filter(|l| l.starts_with("| ") || l.starts_with("| G24 |") || l.starts_with("| G26 |") /* Re-aim (g26) */ || l.starts_with("| G27 |") /* Re-aim (g27) */ ) /* Re-aim (g24) */
                .count(),
            0,
            "a ledger row lands after 39.2-corr — the row must sit at END"
        );
    }
}
