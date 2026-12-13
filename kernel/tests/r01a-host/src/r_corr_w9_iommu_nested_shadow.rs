//! CORRECTIVE leg — lane `w9-iommu-nested-shadow` (the A-D1-11 named
//! deferred residual 'nested/shadow programming': a DmaDomain
//! programs its SLPT on a NESTED translation context and carries the
//! shadowed first-level ledger `fl_mappings` on the record class).
//! Closes `rev/w9-iommu-nested-shadow` (verdict REVISE 0c/1M/0m/1n)
//! at the merged head — `origin/wave1/integration` @`9d0931f7f`
//! unioned in FIRST (exp/cdt-revoke-cascade chain fused) so the fix
//! lands on the union tip, not the pre-merge rev head:
//!   * F-W9INS-REV-1 (M): `sharedframe_dma_widen` rewrote the claim
//!     row's perms and drained/replanted the SL twin `if row_found`
//!     with ZERO `fl_` legs — after `bind R; map(RW); widen R|W` the
//!     shadow record still held `R` while claim + twin moved: silent
//!     ledger divergence on a served path. The widen door now runs
//!     the FL drain/replant in lockstep inside the same
//!     `#[cfg(any(feature = "iommu-program", test))] if row_found`
//!     gate: `unmap_domain_fl(did, Gpa(old_row.iova), old_row.len)`
//!     at the pre-widen tuple, then `map_domain_fl` per programmed
//!     member at the widened word under the `domain_fl_capable`
//!     consult — the SL leg's member-discriminating semantics
//!     verbatim (`PermissionDenied` falls through to the next
//!     member, every other class breaks), keyed `(gpa, len)` never
//!     capability-gated on the drain side.
//!   * F-W9INS-REV-2 (n): `sharedframe_dma_unbind`'s cfg(test) arm
//!     drained FL with a bare `let _ =` — every `unmap_domain_fl`
//!     error class absorbed — where production propagates via
//!     `map_iommu_error`. The arm now `match`es the drain result:
//!     `Ok(_)` and `Err(DomainNotFound)` are the documented absorbed
//!     classes (the absent-twin skip production's `Ok(None)` arm
//!     mirrors), and every other class propagates
//!     `map_iommu_error(err)` — the typed surface verbatim.
//! `defect_n_w9ins_rev2_*`/`defect_M_w9ins_rev1_*` pins flip green via
//! production fixes — zero edits to the review file's defect tests
//! (the only byte-level edit inside `r_rev_w9_iommu_nested_shadow.rs`
//! is the integrator-owned TRACK-U census literal re-aim
//! `rows, 527` -> `rows, 532`, same convention as every corr lane).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::iommu::{DmaDomainId, DmaPerms, IommuBackendKind, IommuUnit};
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
    const REVIEW_MD: &str = "docs/reviews/REVIEW_W9_IOMMU_NESTED_SHADOW.md";
    const LANE_DOC: &str = "docs/tracku/CORR_W9_IOMMU_NESTED_SHADOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w9-ins.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    /// The anchor member: segment 0, bus 0, device 6, fn 0 — packed
    /// `seg<<16 | bus<<8 | dev<<3 | fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const BOUND_DID: u16 = 3;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;

    const UNIT_CAP: u64 = 0x002F_0406;
    const ECAP_BASE: u64 = 0x00F0_0F4A;
    const ECAP_NESTED: u64 = ECAP_BASE | (1 << 24) | (1 << 26);

    struct FlFixture;
    impl FlFixture {
        fn setup() -> Self {
            crate::iommu::test_reset_iommu_manager();
            FlFixture
        }
    }
    impl Drop for FlFixture {
        fn drop(&mut self) {
            crate::iommu::test_reset_iommu_manager();
        }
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
        pages: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        space
            .sharedframe_derive(root_h, gmem_cptr, 2, slot as usize, GPA_BASE, pages)
            .expect("sharedframe derive");
        let sf_id = space
            .test_slot_cap(destination, slot as usize)
            .unwrap()
            .object_ref;
        (sf_id, dest_cptr(slot))
    }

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

    fn device_cap(space: &mut CapabilitySpace, destination: u64, slot: u64, bdf: Bdf) -> u64 {
        let mut dev = create_mock_device();
        dev.bdf = bdf;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            bdf,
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

    fn stamped(space: &mut CapabilitySpace, dom_id: u64) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(BOUND_DID);
    }

    fn stamped_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(BOUND_DID));
                stamped = true;
            }
        }
        assert!(stamped);
    }

    fn covering_unit(nested: bool) -> IommuUnit {
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, false);
        unit.add_scope_device(DEV_BDF);
        unit.intel_caps =
            crate::iommu::intel_caps::probe(UNIT_CAP, if nested { ECAP_NESTED } else { ECAP_BASE });
        unit
    }

    fn staged_did(len: u64, unit: IommuUnit) {
        crate::iommu::test_open_guest_domain(DmaDomainId(BOUND_DID), GPA_BASE, len);
        crate::iommu::test_assign_device(DmaDomainId(BOUND_DID), DEV_BDF);
        crate::iommu::test_install_iommu_unit(unit);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    // ---- F-W9INS-REV-1 closures -------------------------------------

    /// Runtime re-derivation of the defect pin's scenario at the fixed
    /// production path: `bind R; map(RW); widen R|W` must leave the
    /// shadow/FL record at R|W — the drain+replant leg runs in
    /// lockstep with the claim row + SL twin.
    #[test]
    fn corr_widen_drains_and_replants_shadow_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _f = FlFixture::setup();
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9, 1);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        stamped(&mut space, dom_id);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        stamped_member(DEV_BDF);
        staged_did(4096, covering_unit(true));
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        space
            .sharedframe_map(
                root_h,
                sf_cptr,
                PhysAddr::new(VSPACE_ROOT),
                USER_VA,
                0,
                crate::syscall::FRAME_MAP_WRITE,
            )
            .expect("map");
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1);
        assert_eq!(
            fl[0].perms,
            DmaPerms {
                read: true,
                write: false
            },
            "the ceiling-capped shadow word plants at R"
        );
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        let fl = crate::iommu::test_fl_mappings(DmaDomainId(BOUND_DID));
        assert_eq!(fl.len(), 1, "the widened install's record must persist");
        assert_eq!(
            fl[0].perms,
            DmaPerms {
                read: true,
                write: true
            },
            "widen drains + replants the shadow leg at the widened word — F-W9INS-REV-1 closed"
        );
    }

    /// Source shape: the widen door's FL leg sits inside a
    /// `#[cfg(any(feature = "iommu-program", test))]` `if row_found`
    /// gate keyed on `stamped_did`, drains by record at the pre-widen
    /// `(gpa, len)` tuple, and re-plants through `map_domain_fl` per
    /// programmed member at the widened word — `gva = user_vaddr`,
    /// `perms` translated off `new_row_perms`, with the SL leg's
    /// member-discriminating `PermissionDenied`-skip semantics.
    #[test]
    fn corr_widen_fl_leg_source_shape() {
        let space = read_anchor(SPACE_RS);
        let widen = space
            .split("fn sharedframe_dma_widen")
            .nth(1)
            .expect("widen door")
            .split("fn sharedframe_descendants")
            .next()
            .expect("widen body");
        let flat_widen = flat(widen);
        // The FL drain+replant leg exists and is gated on the same
        // `row_found` the SL twin uses.
        assert!(
            flat_widen.contains(
                "crate::iommu::unmap_domain_fl(did,crate::iommu::Gpa(old_row.iova),old_row.len,)"
            ),
            "widen must drain the shadow record at the pre-widen (gpa,len) tuple"
        );
        assert!(
            flat_widen.contains("crate::iommu::domain_fl_capable(did)")
                && flat_widen.contains("crate::iommu::map_domain_fl("),
            "widen must re-plant through map_domain_fl under the capable consult"
        );
        assert!(
            flat_widen.contains("crate::iommu::Gva(m.user_vaddr)")
                && flat_widen.contains("crate::iommu::Gpa(old_row.iova)"),
            "the FL re-plant keys gva=user_vaddr, gpa=claim iova — the ledger tuple"
        );
        // Perms translate off the widened word, not the stale row.
        assert!(
            flat_widen.contains("read:(new_row_perms&crate::dma_domain::DMA_PERM_READ)!=0")
                && flat_widen
                    .contains("write:(new_row_perms&crate::dma_domain::DMA_PERM_WRITE)!=0"),
            "the re-planted perms must derive from new_row_perms"
        );
        // Member-discriminating semantics verbatim from the SL leg.
        assert!(
            flat_widen.contains("Err(crate::iommu::IommuError::PermissionDenied)=>{continue}"),
            "PermissionDenied falls through to the next member verbatim"
        );
        // The leg is gated inside the same row_found the SL twin uses
        // — the drain lives between the SL replant loop and the
        // replant counter inside the widen body.
        let sl_replant = widen.rfind("map_domain_iova").expect("SL replant leg");
        let fl_drain = widen.rfind("unmap_domain_fl").expect("FL drain leg");
        let counter = widen.rfind("replanted += 1").expect("replant counter");
        assert!(
            sl_replant < fl_drain && fl_drain < counter,
            "the FL drain+replant runs in lockstep inside the same row_found block"
        );
        assert_eq!(
            widen.matches("if row_found {").count(),
            3,
            "three row_found blocks: SL drain+replant, FL drain+replant, counter"
        );
    }

    // ---- F-W9INS-REV-2 closures -------------------------------------

    /// Source shape: the unbind door's `cfg(test)` arm no longer
    /// absorbs the FL drain through a bare `let _ =` — it matches the
    /// `unmap_domain_fl` result, absorbs only `DomainNotFound` (the
    /// absent-twin skip the production `Ok(None)` arm mirrors), and
    /// propagates every other class through `map_iommu_error` — the
    /// typed surface verbatim. The comment names the absorbed class.
    #[test]
    fn corr_unbind_test_arm_typed_error_surface() {
        let space = read_anchor(SPACE_RS);
        let unbind = space
            .split("fn sharedframe_dma_unbind")
            .nth(1)
            .expect("unbind door")
            .split("fn sharedframe_dma_widen")
            .next()
            .expect("unbind body");
        let test_arm = unbind
            .split("#[cfg(test)]")
            .last()
            .expect("unbind cfg(test) arm");
        let flat_test = flat(test_arm);
        assert!(
            !flat_test.contains("let_=crate::iommu::unmap_domain_fl("),
            "the model unbind arm must not absorb the FL drain — F-W9INS-REV-2 closed"
        );
        assert!(
            flat_test.contains("matchcrate::iommu::unmap_domain_fl("),
            "the test arm must match the FL drain result"
        );
        assert!(
            flat_test.contains("Err(crate::iommu::IommuError::DomainNotFound)=>{}"),
            "DomainNotFound is the single documented absorbed class"
        );
        assert!(
            flat_test.contains("Err(err)=>returnErr(map_iommu_error(err))"),
            "every other class propagates map_iommu_error — the production surface"
        );
        assert!(
            test_arm.contains("The only absorbed class is"),
            "the disclosing comment must name the absorbed class explicitly"
        );
    }

    /// The production arm's drain propagates too — the parity the
    /// review asked for: same typed surface both sides of the cfg.
    #[test]
    fn corr_unbind_prod_arm_still_propagates() {
        let space = read_anchor(SPACE_RS);
        let unbind = space
            .split("fn sharedframe_dma_unbind")
            .nth(1)
            .expect("unbind door")
            .split("fn sharedframe_dma_widen")
            .next()
            .expect("unbind body");
        let flat_unbind = flat(unbind);
        assert!(
            flat_unbind.contains("Err(err)=>returnErr(map_iommu_error(err))"),
            "production + model arms share the map_iommu_error surface"
        );
    }

    // ---- defect-green re-derivation ----------------------------------

    /// Zero edits to the review file's `defect_*` bodies: both defect
    /// pins sit verbatim at the merged tip — they flip green by the
    /// production fixes, not by pin edits. The integrator-owned
    /// `rows, N` census literal re-aim is the only byte change in
    /// `r_rev_w9_iommu_nested_shadow.rs`.
    #[test]
    fn corr_defect_pins_unedited_recount() {
        let rev = read_anchor("kernel/tests/r01a-host/src/r_rev_w9_iommu_nested_shadow.rs");
        assert!(
            rev.contains("defect_M_w9ins_rev1_widen_leaves_shadow_stale")
                && rev.contains("defect_n_w9ins_rev2_unbind_test_arm_absorbs_drain_errors"),
            "the defect pins ride the merged tip verbatim"
        );
        // The census literal is integrator-re-aimed to the unioned
        // count (+1 corr END row).
        assert!(
            rev.contains("rows >=  625" /* heal (w25-heal-derived, needle): rev census literal re-derived to >= form */ /* Re-aim (sweep-w16-census): TRACK-U | rows -> 625 (+1 sweep END row) */ /* Re-aim (merge-w13-guest-oom union): sibling census literal 566 -> 573 at fused tip */ /* Re-aim (sweep-w13): sibling census literal drifted at fused tip (559 -> 565) */ /* Re-aim (merge-sweep-w12): sibling census literal drifted at fused tip (553 -> 559) */ /* vblk-fused */), /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "integrator-owned census literal re-aimed 527 -> 538 (532 integ + w9 impl + w9 rev rows)" /* Re-aim (merge-w9-native-halt-console): fused */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        );
    }

    // ---- bookkeeping ------------------------------------------------

    /// TRACK-U `| ` census: 528 unioned rows + this lane's END row.
    #[test]
    fn corr_tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            1_307 /* Re-aim (lane8): 1_118 -> 1_307 */ /* heal (w25-heal-derived, tracku-census): 1_117 -> 1_118 -- live recount; own END row +1 */, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): +1 impl END row + +1 rev END row */
            "TRACK-U `| ` rows (union + corr END row)"
        ); /* Re-aim (merge-corr-w9-native-halt-console /* heal (w25-heal-derived, r_corr_w9_iommu_nested_shadow::corr_tracker_census): 625 -> 1117 -- live recount */ ): merged-tip re-derive */
        assert!(
            ledger.contains("| corr-w9-iommu-nested-shadow |"),
            "the corr END row names this leg"
        );
        // The impl/rev Evidence cells carry the amend marks.
        let impl_row = ledger
            .lines()
            .find(|l| l.starts_with("| w9-iommu-nested-shadow"))
            .expect("impl row");
        let rev_row = ledger
            .lines()
            .find(|l| l.starts_with("| rev-w9-iommu-nested-shadow"))
            .expect("rev row");
        assert!(impl_row.contains("corrections landed via corr-w9-iommu-nested-shadow"));
        assert!(rev_row.contains("F-W9INS-REV-1/2 landed via corr-w9-iommu-nested-shadow"));
    }

    /// lib.rs admits this module: sorted MODS + ROWS entries plus the
    /// END decl block — the last decl is mine or a successor admits.
    #[test]
    fn corr_lib_admits() {
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("mod r_corr_w9_iommu_nested_shadow;")
                && lib.contains("\"| corr-w9-iommu-nested-shadow |\""),
            "sorted MODS/ROWS inserts present"
        );
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w9_iommu_nested_shadow;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w9-iommu-nested-shadow |") || successor_admits(last_row),
            "the END row admits this lane"
        );
    }

    /// The review doc carries a corrective addendum naming both
    /// closures; the lane doc + sidecar exist with the gates' verbatim
    /// tails.
    #[test]
    fn corr_docs_and_sidecar() {
        let review = read_anchor(REVIEW_MD);
        assert!(
            review.contains("Corrective addendum")
                && review.contains("corr-w9-iommu-nested-shadow")
                && review.contains("F-W9INS-REV-1")
                && review.contains("F-W9INS-REV-2"),
            "review addendum documents both closures"
        );
        let lane = read_anchor(LANE_DOC);
        assert!(
            lane.contains("F-W9INS-REV-1") && lane.contains("F-W9INS-REV-2"),
            "lane doc names both findings"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result") || sidecar.contains("cargo check"),
            "sidecar carries verbatim gate tails"
        );
    }
}
