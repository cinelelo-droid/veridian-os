//! CORRECTIVE leg — lane `w7-sf-dma-unbind` (A-D1-9,
//! `SYS_SHAREDFRAME_DMA_UNBIND` row 85). Closes the two note-class
//! findings of `rev/w7-sf-dma-unbind` @ `ddeea9c7` (rev PR #93 →
//! `wave1/integration`, verdict REVISE 0c/0M/0m/2n), landed on the
//! merged head where the `w6-gmem-large-map` + `w6-dma-bind-perms`
//! chains fuse into the A-D1 family:
//!   * F-W7DU-REV-1 (n): the dispatch arm dropped `frame.rdx` — `RDX =
//!     0 reserved-in / installs-drained out` was documented in four
//!     places (arm comment, A-D1-9 §Semantics, freeze §13 row, lane
//!     doc) but never validated. Fixed shape: the arm threads
//!     `frame.rdx` to the door as `reserved_in` (the sibling row-84
//!     arm's shape) and every gated arm refuses `!= 0` —
//!     `reserved != 0 || reserved_in != 0 → InvalidArgument` — before
//!     any consult.
//!   * F-W7DU-REV-2 (n): the `cfg(test)` arm counted
//!     `install.dma.is_some()` — a stale claim tuple (the domain
//!     holder's `SYS_DMA_UNMAP` retired the shared ledger row + SLPT
//!     twin but cannot reach the window-side `install.dma`) counted
//!     under the model while production's `Ok(None)`-skip excludes
//!     it. Fixed shape: the model counts an install iff its recorded
//!     claim tuple still stands in the bound domain's `mappings`
//!     ledger — `domain.mappings.iter().any(|m| *m == dma.mapping)`
//!     (the same pairing `drop_shared_dma_record` uses) — the
//!     cap-side stand-in for the manager record `unmap_domain_iova`
//!     finds.
//! Both `defect_n_w7du_rev*` pins flip green with no edits to the
//! review file's assertions (its callsites only carry the mechanical
//! `+reserved_in` re-aim the signature change requires); this module
//! re-derives each fix at source AND on the host model.
//!
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DMA_PERM_READ};
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::read_anchor;
    use crate::successor_admits;
    use crate::virtio::handoff::register_device;
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W7_SF_DMA_UNBIND.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W7_SF_DMA_UNBIND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w7-sf-dma-unbind.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w7_sf_dma_unbind.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    /// The fixture device: segment 0, bus 0, device 6, fn 0 — packed
    /// `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Slice a function body by signature needle → the matching `}` at
    /// depth 0 (the review file's own helper convention).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let mut depth = 0i32;
        let mut open = None;
        for (i, ch) in src[start..].char_indices() {
            match ch {
                '{' => {
                    depth += 1;
                    if open.is_none() {
                        open = Some(start + i);
                    }
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[open.unwrap()..start + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unterminated {sig}")
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for slot in table.iter_mut() {
            *slot = None;
        }
        drop(table);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root, destination)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn model_vm_family(space: &mut CapabilitySpace, root: u64, destination: u64) -> (u64, u64) {
        space
            .test_install_authority_cap(
                crate::cnode_h(&*space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        let _ = space
            .vm_create(
                crate::cnode_h(&*space, root),
                dest_cptr(4),
                2,
                5,
                VmmBackend::Svm,
                VmBackendState::ModelOnly,
                GmemBackendState::ModelOnly,
            )
            .expect("model vm create");
        assert_eq!(
            space.vcpu_create(crate::cnode_h(&*space, root), dest_cptr(5), 2, 7),
            Ok(0)
        );
        space
            .vm_derive_gmem(crate::cnode_h(&*space, root), dest_cptr(5), 2, 8)
            .expect("derive gmem");
        let gmem_id = space.test_slot_cap(destination, 8).unwrap().object_ref;
        (gmem_id, dest_cptr(8))
    }

    fn backed_gmem(space: &mut CapabilitySpace, root: u64, gmem_cptr: u64) -> u64 {
        let frame_id = space
            .test_create_frame(root, FRAME_SLOT)
            .expect("backing frame");
        space
            .gmem_map(
                crate::cnode_h(&*space, root),
                gmem_cptr,
                FRAME_SLOT as u64,
                GPA_BASE,
                crate::syscall::GMAP_PERM_READ as u8,
            )
            .expect("gmem commit");
        frame_id
    }

    fn derived_window(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        gmem_cptr: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, 1)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

    /// Mint a DmaDomain through the production door into `destination`
    /// slot `slot`; returns (domain id, domain cptr, generation-exact
    /// handle).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64, ObjectHandle) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (
            domain_id,
            dest_cptr(slot),
            ObjectHandle {
                id: cap.object_ref,
                generation: cap.object_gen,
            },
        )
    }

    /// The fixture device — the program leg the drain is measured
    /// against; unbind takes no device selector.
    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = DEV_BDF;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            DEV_BDF,
        )
        .expect("register virtio device");
        space
            .test_insert_cap(
                destination,
                slot as usize,
                Capability::new(CapType::VirtioDevice, CapRights::READ, handle),
            )
            .expect("device cap");
        dest_cptr(slot)
    }

    /// The DID stamp is the attach door's provenance — under
    /// `cfg(test)` pins stamp it directly.

    /// Re-aim (merge-corr-w7-iommu-multi-device): the cfg(test)
    /// program arm now consults the anchor member's own handoff
    /// `iommu_domain` stamp — plant DID 3 on the fixture device like
    /// the attach path guarantees.
    fn stamp_anchor_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(3));
            }
        }
    }

    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(3);
    }

    // ── F-W7DU-REV-1: RDX reserved-in validation ────────────────────

    /// F-1 — text leg: the dispatch arm threads `frame.rdx` (the
    /// sibling row-84 arm's shape) and the door's signature carries
    /// the `reserved_in` word; both gated arms refuse either reserved
    /// word nonzero before any consult.
    #[test]
    fn f1_dispatch_threads_rdx_reserved_in() {
        let disp = flat(&read_anchor(MOD_RS));
        assert!(
            disp.contains(
                "space.sharedframe_dma_unbind( caller_root, frame.rdi, frame.rsi, frame.rdx, )"
            ),
            "F-W7DU-REV-1 fixed shape: dispatch threads frame.rdx"
        );
        assert!(
            !disp.contains("space.sharedframe_dma_unbind( caller_root, frame.rdi, frame.rsi, )"),
            "the bare 3-arg call shape is gone"
        );
        assert!(disp.contains("frame.rdx = drained;"), "count-out leg kept");
        let space = flat(&read_anchor(SPACE_RS));
        for needle in ["reserved_in: u64,", "reserved != 0 || reserved_in != 0"] {
            assert!(space.contains(needle), "space.rs missing {needle}");
        }
        // Both gated arms carry the doubled refusal — the production
        // arm and the cfg(test) mirror (the parked arm carries no
        // consult).
        let body = flat(fn_body(
            &read_anchor(SPACE_RS),
            "fn sharedframe_dma_unbind(",
        ));
        assert_eq!(
            body.matches("reserved != 0 || reserved_in != 0").count(),
            2,
            "reserved_in refusal present in both gated arms"
        );
    }

    /// F-1 — behavioral leg: a nonzero RDX in-word refuses
    /// `InvalidArgument` (and the RSI reserved word still refuses),
    /// while the zero/zero call drains a programmed window.
    #[test]
    fn f1_rdx_nonzero_refuses_and_zero_drains() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        // RDX=1 reserved-in refuses — the newly validated word.
        assert!(matches!(
            space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 1),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // RSI=1 still refuses — the pre-existing reserved word.
        assert!(matches!(
            space.sharedframe_dma_unbind(root_h, sf_cptr, 1, 0),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // The refusal precedes the drain: the proof is still armed.
        assert!(space
            .sharedframe_object(sf_id)
            .unwrap()
            .dma_programmed_device()
            .is_some());
        // 0/0 drains the live claim and clears the proof.
        assert_eq!(space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0), Ok(1));
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            None
        );
    }

    // ── F-W7DU-REV-2: the test arm counts the live claim ledger ─────

    /// F-2 — text leg: the `cfg(test)` count consults the bound
    /// domain's live `mappings` ledger (`*m == dma.mapping` — the
    /// `drop_shared_dma_record` pairing), not the window-side
    /// `install.dma` stand-in alone; production's `Ok(Some)`-counts /
    /// `Ok(None)`-skips drain shape is unchanged.
    #[test]
    fn f2_test_arm_counts_via_live_ledger() {
        let src = read_anchor(SPACE_RS);
        let body = flat(fn_body(&src, "fn sharedframe_dma_unbind("));
        for needle in [
            "install.dma.as_ref().is_some_and(|dma| {",
            "domain.mappings.iter().any(|m| *m == dma.mapping)",
            "Ok(Some(_)) => drained += 1",
            "Ok(None) => {}",
        ] {
            assert!(body.contains(needle), "unbind body missing {needle}");
        }
        assert!(
            !body.contains("install.dma.is_some()"),
            "F-W7DU-REV-2 fixed shape: the blind stand-in count is gone"
        );
    }

    /// F-2 — behavioral leg: the defect's fixture re-derived — bind →
    /// install → stamp → program → the domain holder's own
    /// `SYS_DMA_UNMAP` retires the shared ledger row + frees the
    /// `dma_ref_count` pin (the window-side `install.dma` stays
    /// `Some`, out of that door's reach) → unbind answers
    /// production's `Ok(None)`-skip count, `Ok(0)`, and still clears
    /// the program proof (the drain ran; nothing was counted).
    #[test]
    fn f2_domain_unmapped_stale_claim_noops() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        space
            .dma_domain_unmap(root_h, dom_cptr, GPA_BASE, 4096)
            .expect("domain unmap retires the claim row");
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
        // The stale window-side tuple stands — unbind is not unmap —
        // but it counts nothing: production's `Ok(None)` shape.
        assert!(space
            .sharedframe_object(sf_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .any(|install| install.dma.is_some()));
        assert_eq!(
            space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0),
            Ok(0),
            "stale claim tuple must not count — the ledger row is gone"
        );
        // The drain ran and the proof still cleared — a re-run is the
        // honest idempotent Ok(0).
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_device(),
            None
        );
        assert_eq!(space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0), Ok(0));
    }

    /// F-2 — positive leg: a live claim row still counts — the ledger
    /// consult changes only the stale-tuple case.
    #[test]
    fn f2_live_claim_row_still_counts() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("install");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11);
        stamp_anchor_member(DEV_BDF);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(1)
        );
        assert_eq!(space.sharedframe_dma_unbind(root_h, sf_cptr, 0, 0), Ok(1));
        // The ledger row itself survives unbind — drain-by-record is
        // the SLPT twin's lifecycle, not the claim's.
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == DMA_PERM_READ));
    }

    // ── defect-green re-derivation + review addendum ────────────────

    /// Both `defect_n_w7du_rev*` pins in the review file assert the
    /// FIXED shape — they flip green with no assertion edits (the
    /// callsite `+reserved_in` re-aims are the mechanical signature
    /// adaptation every pin file took). This pin re-derives F-1's
    /// needle against the merged tree and confirms the review file
    /// still carries both defect tests verbatim.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        assert!(
            rev.contains("fn defect_n_w7du_rev1_rdx_reserved_in_unvalidated")
                && rev.contains("fn defect_n_w7du_rev2_test_arm_counts_stale_claims"),
            "review defect pins missing"
        );
        assert!(
            rev.contains("Expected-red") || rev.contains("expected-red"),
            "review defect provenance comments preserved verbatim"
        );
        // F-1's asserted fixed shape holds on the dispatch arm.
        let disp = flat(&read_anchor(MOD_RS));
        assert!(
            !disp.contains("space.sharedframe_dma_unbind( caller_root, frame.rdi, frame.rsi, )"),
            "defect_n_w7du_rev1 needle re-derived green"
        );
        // F-2's asserted fixed shape is behavioral — re-executed
        // above in `f2_domain_unmapped_stale_claim_noops` (Ok(0) over
        // the stale tuple).
    }

    /// The review doc carries the corrective addendum recording both
    /// closures under this lane.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective",
            "F-W7DU-REV-1",
            "F-W7DU-REV-2",
            "corr-w7-sf-dma-unbind",
            "Closed",
        ] {
            assert!(doc.contains(needle), "review addendum missing {needle}");
        }
    }

    // ── bookkeeping ─────────────────────────────────────────────────

    /// TRACK-U `| ` census at the merged head: 510 rows (the union
    /// tip's 509 + this corr END row), the last row is this lane's
    /// (or a successor's own END append).
    #[test]
    fn tracker_census() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */
            /* Re-aim (corr-w7-sf-dma-unbind): union tip recount (509 +1 corr END row) */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w7_sf_dma_unbind::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U rows");
        assert!(
            last_row.starts_with("| corr-w7-sf-dma-unbind |") || successor_admits(last_row),
            "TRACK-U END row drifted: {last_row}"
        );
    }

    /// Bookkeeping: TRACK-U corr END row + amended impl/rev Evidence
    /// cells, sorted MODS/ROWS inserts + END decl in lib.rs, R0_14
    /// `cap/`/`syscall/`/`**total**` cells at live recount, lane doc +
    /// sidecar needles.
    #[test]
    fn evidence_and_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let corr_row = tracker
            .lines()
            .find(|l| l.starts_with("| corr-w7-sf-dma-unbind |"))
            .expect("corr END row");
        assert!(
            corr_row.contains("corr/w7-sf-dma-unbind")
                && corr_row.contains("REVIEW_W7_SF_DMA_UNBIND.md"),
            "corr END row names the branch + review doc"
        );
        // The impl + rev rows' Evidence cells carry the correction
        // note.
        for row_label in ["| w7-sf-dma-unbind |", "| rev-w7-sf-dma-unbind |"] {
            let row = tracker
                .lines()
                .find(|l| l.starts_with(row_label))
                .unwrap_or_else(|| panic!("missing {row_label}"));
            assert!(
                row.contains("correction landed via corr-w7-sf-dma-unbind"),
                "{row_label} Evidence cell missing corr amendment"
            );
        }
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_corr_w7_sf_dma_unbind\""),
            "MODS missing the corr pin mod"
        );
        assert!(
            lib.contains("\"| corr-w7-sf-dma-unbind |\""),
            "ROWS missing the corr ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .expect("lib.rs mod decls");
        assert!(
            last_mod == "pub mod r_corr_w7_sf_dma_unbind;" || successor_admits(last_mod),
            "lib.rs END decl drifted"
        );
        // R0_14 — every pinned figure re-derived against the tree.
        let r0 = read_anchor(R0_14);
        let total_row = r0
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            kernel_src_loc() as u64,
            "R0_14 total LoC drifted"
        );
        let cap_row = r0
            .lines()
            .find(|l| l.starts_with("| `cap/`"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            cluster_loc("kernel/src/cap"),
            "R0_14 cap/ LoC drifted"
        );
        assert!(r0.contains("Re-aim (corr-w7-sf-dma-unbind)"));
        let doc = read_anchor(LANE_DOC);
        for needle in ["F-W7DU-REV-1", "F-W7DU-REV-2", "REVISE"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w7-sf-dma-unbind",
            "VERDICT: CLOSED",
            "GATES:",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// R0_14-style per-file LoC cell: the row's second `|`-delimited
    /// number cell (the file-count cell is column 2; the LoC figure
    /// is column 3).
    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("cluster row loc cell")
            .trim()
            .replace(',', "")
            .replace('*', "")
            .parse()
            .expect("cluster row loc parse")
    }

    /// Live newline census of a kernel/src subtree (R0_14 §1's
    /// `find | cat | wc -l` convention).
    fn cluster_loc(rel: &str) -> u64 {
        let root = crate::source_pins::repo_root();
        let mut loc = 0u64;
        let mut stack = vec![root.join(rel)];
        while let Some(dir) = stack.pop() {
            for ent in std::fs::read_dir(dir).expect("cluster walk") {
                let path = ent.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    loc += std::fs::read(&path)
                        .expect("source read")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        loc
    }

    fn kernel_src_loc() -> u64 {
        cluster_loc("kernel/src")
    }
}
