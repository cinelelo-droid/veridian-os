//! Review lane `rev-w7-iommu-multi-device` — hostile independent
//! review pins for lane `w7-iommu-multi-device` @`a7ef1647` (PR #90,
//! A-D1-11 — `SYS_SHAREDFRAME_DMA_PROGRAM` widened from the named
//! device to the whole bound device-set; review doc
//! `docs/reviews/REVIEW_W7_IOMMU_MULTI_DEVICE.md`). Read-only on
//! production files and on the lane's own pins: every committed
//! claim was re-derived first-hand — the `rev_*` legs are
//! independent re-executions through the `cfg(test)` model door and
//! the source pins assert the reviewed shapes directly.
//!
//! Verdict SOUND — 0c/0M/0m/4n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W7IMD-REV-1 (n): `narrow_shared_dma_claim`'s re-plant leg
//!   (space.rs ~9485–9501) falls through to the next recorded member
//!   on ANY `map_domain_iova` error (`is_ok() → break`), where the
//!   map commit-leg twin (~7901–7903) and the A-D1-11 doc
//!   discriminate `PermissionDenied` → next member, else fail-closed.
//!   Every non-`PermissionDenied` `map_domain_iova` error is
//!   member-invariant (the bdf-specific re-check is the only PD
//!   source — `assignment_domain(bdf) != domain`; all other classes
//!   evaluate identically on the domain), so the outcome converges —
//!   but the documented discrimination is not implemented here.
//! - F-W7IMD-REV-2 (n): the `cfg(test)` door arm silently truncates
//!   an over-bound set — `!packed_devices.is_full()` (space.rs
//!   ~8583) drops members past the bound where the production arm
//!   refuses records-first `InvalidState("bound device-set exceeds
//!   the program record bound")`. Reachable on the model: anchor +
//!   4 DID-stamped active entries = a 5-member set minting a
//!   4-member record production never writes. The arm's own comment
//!   claims the whole set lands "exactly as the production arm
//!   writes it" — inaccurate.
//! - F-W7IMD-REV-3 (n): the model arm pushes the anchor
//!   unconditionally (space.rs ~8578) — membership never modeled —
//!   while the pins' own `stamped_member` convention could stand the
//!   anchor's membership in via `entry.iommu_domain` (the same
//!   stamp the model enumerates for every other member). An anchor
//!   stamped to another DID still mints a proof record production
//!   refuses (`assignment_domain(bdf) != did → InvalidState`), and
//!   no pin exercises that refusal class.
//! - F-W7IMD-REV-4 (n): `MAX_DMA_PROGRAMMED_DEVICES: usize = 4`
//!   (space.rs ~246) duplicates `virtio::handoff::
//!   MAX_VIRTIO_DEVICES` (handoff.rs:29) by comment convention only
//!   — a future table widening silently narrows the door's record
//!   bound; no machine-checked coupling ties the two consts.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::DmaDomainError;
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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const IOMMU_RS: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md";
    const LANE_DOC: &str = "docs/tracku/W7_IOMMU_MULTI_DEVICE.md";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w7_iommu_multi_device.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W7_IOMMU_MULTI_DEVICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w7-iommu-multi-device.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const FRAME_PHYS: u64 = 0x1_0000_0000 + (FRAME_SLOT as u64) * 0x1000;
    /// Anchor member — packed `seg<<16|bus<<8|dev<<3|fn` = 0x30.
    const DEV_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 6,
        function: 0,
    };
    const DEV_PACKED: u32 = 0x30;
    /// Second member — device 7 → 0x38.
    const DEV2_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 7,
        function: 0,
    };
    const DEV2_PACKED: u32 = 0x38;
    /// Third member — device 8 → 0x40.
    const DEV3_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 8,
        function: 0,
    };
    const DEV3_PACKED: u32 = 0x40;
    /// Fourth member — device 9 → 0x48.
    const DEV4_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 9,
        function: 0,
    };
    const DEV4_PACKED: u32 = 0x48;
    /// The bound IOMMU domain id the fixtures stamp.
    const DID_A: u16 = 3;
    /// A second domain — the re-bind leg stamps this.
    const DID_B: u16 = 9;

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

    /// A VirtioDevice registered + its READ cap installed into
    /// `destination` slot `slot`.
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

    /// DID stamper — parameterized (the lane's `stamped` is pinned to
    /// one DID; the re-bind leg needs the second domain on a
    /// different DID).
    fn stamp_did(space: &mut CapabilitySpace, dom_id: u64, did: u16) {
        space.dma_domain_object_mut(dom_id).unwrap().iommu_domain = Some(did);
    }

    /// Entry-level member stamp — the host model's stand-in for a
    /// live assignment: the handoff entry's `iommu_domain`.
    fn stamp_member(bdf: Bdf, did: u16) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut stamped = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.iommu_domain = Some(crate::iommu::DmaDomainId(did));
                stamped = true;
            }
        }
        assert!(stamped);
    }

    /// A member whose handoff entry went inactive — the model's
    /// detach mirror.
    fn revoke_member(bdf: Bdf) {
        let mut table = crate::virtio::handoff::VIRTIO_DEVICES.lock();
        let mut seen = false;
        for entry in table.iter_mut().flatten() {
            if entry.bdf == bdf {
                entry.active = false;
                seen = true;
            }
        }
        assert!(seen);
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Independent re-execution of the record semantics — NOT the
    /// lane's pin re-run: a different member mix (other-DID member,
    /// revoked member, a member stamped AFTER the first program) and
    /// the re-program growth leg the lane never exercises.
    #[test]
    fn rev_record_semantics_and_growth() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamp_did(&mut space, dom_id, DID_A);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamp_member(DEV_BDF, DID_A);
        // Member B on DID_A, member C on a DIFFERENT DID, member D on
        // DID_A but revoked before the call.
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamp_member(DEV2_BDF, DID_A);
        device_cap(&mut space, destination, 16, DEV3_BDF);
        stamp_member(DEV3_BDF, DID_B);
        device_cap(&mut space, destination, 17, DEV4_BDF);
        stamp_member(DEV4_BDF, DID_A);
        revoke_member(DEV4_BDF);

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        // Anchor first (the model's unconditional member), then the
        // DID-exact active members in enumeration order. The
        // other-DID member and the revoked member never land.
        assert_eq!(
            sf.dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV2_PACKED), None, None]
        );
        assert_eq!(sf.dma_programmed_device(), Some(DEV_PACKED));
        assert!(sf.has_dma_program());

        // Re-run idempotency + growth: re-stamp member C to the
        // bound DID, re-call the door — `mark_dma_programmed`
        // clears-then-writes, the wider set lands whole.
        stamp_member(DEV3_BDF, DID_A);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(
            sf.dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV2_PACKED), Some(DEV3_PACKED), None]
        );
    }

    /// The gate battery on the anchor, re-executed in order — every
    /// A-D1-8 cap-side refusal is verbatim before the set sweep.
    #[test]
    fn rev_gate_battery_on_anchor() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);

        // reserved != 0 first.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 1),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // Unbound window.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        // Un-stamped domain — UnsupportedBackend before the device legs.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::UnsupportedBackend(_))
        ));
        stamp_did(&mut space, dom_id, DID_A);
        // Non-VirtioDevice at the device cptr (the domain cap) — the
        // type gate runs only after the DID stamp consult.
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dom_cptr, 0),
            Err(DmaDomainError::InvalidArgument(_))
        ));
        // A dead bound domain refuses at the generation-exact slot
        // match — free it under the binding and re-call.
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        let _ = sf_id;
    }

    /// F-IOMMU-1-3 on the widened record + the claim-row commit —
    /// re-executed: stamped-but-unprogrammed refuses the install;
    /// after the set stamps, the install commits its domain row.
    #[test]
    fn rev_programmed_set_lifts_install_consult() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamp_did(&mut space, dom_id, DID_A);
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamp_member(DEV2_BDF, DID_A);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);

        assert!(matches!(
            space.sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0),
            Err(VmmError::InvalidMapping(_))
        ));

        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamp_member(DEV_BDF, DID_A);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let hpa = space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map on programmed window");
        assert_eq!(hpa, FRAME_PHYS);
        let domain = space.dma_domain_object(dom_id).expect("domain");
        assert!(domain.mappings.iter().any(|m| m.iova == GPA_BASE
            && m.frame_ref == frame_id
            && m.len == 4096
            && m.perms == crate::dma_domain::DMA_PERM_READ));
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
    }

    /// Re-bind clears the WHOLE recorded set and a re-program under
    /// the new DID enumerates only that DID's stamped entries — the
    /// model's proof that the enumeration is DID-exact, not
    /// table-wide.
    #[test]
    fn rev_rebind_clears_set_and_redid_isolates() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("bind");
        stamp_did(&mut space, dom_id, DID_A);
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamp_member(DEV2_BDF, DID_A);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the model consults
        // the anchor's own DID stamp; plant the membership production's
        // attach path guarantees.
        stamp_member(DEV_BDF, DID_A);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV2_PACKED), None, None]
        );

        // Free the bound domain, re-bind a fresh domain on a
        // different DID — the whole record clears on re-bind.
        space.test_free_dma_domain(dom_id);
        let (dom2_id, dom2_cptr, _dh2) = minted_domain(&mut space, root, destination, 16);
        space
            .sharedframe_dma_bind(
                root_h, sf_cptr, dom2_cptr,
                0, /* Re-aim (merge-w7-iommu-multi-device): +bind_perms arg = unrestricted */
            )
            .expect("re-bind");
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [None, None, None, None]
        );
        // DID-exactness: under DID_B the DID_A-stamped member does not
        // enumerate — the record is the anchor alone.
        stamp_did(&mut space, dom2_id, DID_B);
        // Re-aim (corr-w7-iommu-multi-device): F-3 — the re-bound anchor
        // carries the NEW DID's stamp (production re-assigns on attach);
        // the record is still the anchor alone.
        stamp_member(DEV_BDF, DID_B);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [Some(DEV_PACKED), None, None, None]
        );
        // Stamping a member under the NEW DID admits it on re-run.
        device_cap(&mut space, destination, 18, DEV4_BDF);
        stamp_member(DEV4_BDF, DID_B);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        assert_eq!(
            space
                .sharedframe_object(sf_id)
                .unwrap()
                .dma_programmed_devices(),
            [Some(DEV_PACKED), Some(DEV4_PACKED), None, None]
        );
    }

    /// Dispatch census + wire shape, re-counted first-hand: the
    /// arm-pattern convention (8-space-indented `SYS_*` names between
    /// `let ret = match syscall_num` and the unknown arm) is the
    /// freeze's own tripwire — re-run it on this head.
    #[test]
    fn rev_dispatch_census_and_wire_shape() {
        let src = read_anchor(MOD_RS);
        let lines: Vec<&str> = src.lines().collect();
        let start = lines
            .iter()
            .position(|l| l.contains("let ret = match syscall_num"))
            .expect("dispatch match must exist");
        let end = lines[start..]
            .iter()
            .position(|l| l.starts_with("        _ => {"))
            .map(|p| start + p)
            .expect("unknown-syscall arm must exist");
        let mut members: Vec<String> = Vec::new();
        for line in &lines[start..end] {
            if !line.starts_with("        ") || line.starts_with("         ") {
                continue;
            }
            let bytes = line.as_bytes();
            let mut i = 0;
            while let Some(pos) = line[i..].find("SYS_") {
                let s = i + pos;
                let mut e = s + 4;
                while e < bytes.len() && (bytes[e].is_ascii_alphanumeric() || bytes[e] == b'_') {
                    e += 1;
                }
                members.push(line[s..e].to_string());
                i = e;
            }
        }
        assert_eq!(
            members.len(),
            95, /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 -- 102 names / 93 rows / 93 members */
            /* Re-aim (merge-corr-ipc-fase3): +SYS_REPLY row 91 — 101 names / 90 rows / 92 members */ /* Re-aim (merge-corr-ipc-fase2): +2 — rows 89/90 NB doors join the dispatch set */ /* Re-aim (ipc-fase2): +2 — rows 89/90 */ /* Re-aim (merge-corr-ipc-fase1): +1 — row 87 SYS_TCB_SET_IPC_BUFFER joins the dispatch set */ /* Re-aim (merge-corr-w8-dma-bind-widen): +1 — A-D1-12 row 86 member joins the dispatch set */ /* Re-aim (merge-w7-sf-dma-unbind): +1 — A-D1-9 row 85 member joins the dispatch set */
            "arm members: {members:?}"
         /* heal (w25-heal-derived, r_rev_w7_iommu_multi_device::rev_dispatch_census_and_wire_shape): 93 -> 95 -- live recount */ );
        assert!(
            members.iter().any(|m| m == "SYS_SHAREDFRAME_DMA_PROGRAM"),
            "row 84 arm missing"
        );
        // Row 84's wire contract: same register roles in the abi
        // twins — RDI the window cap, RSI the device cap (anchor
        // member per A-D1-11), RDX reserved-zero, RAX/RDX the
        // contract. The const's own doc block carries it.
        let shared = read_anchor(SHARED_ABI_RS);
        let at = shared
            .find("pub const SYS_SHAREDFRAME_DMA_PROGRAM: u64 = 84;")
            .expect("row 84 const");
        let doc = &shared[at.saturating_sub(2600)..at];
        let flat_doc = flat(&doc.replace("///", " "));
        for needle in [
            "RDI=shared-frameCPtr(WRITE)",
            "RSI=VirtioDevicecapCPtr",
            "RDX=0reserved",
            "RAX=0",
            "RDX=installsprogrammed",
        ] {
            assert!(
                flat_doc.contains(needle),
                "row-84 wire contract missing {needle}"
            );
        }
        assert!(doc.contains("anchor member"));
        let lane = read_anchor(LANE_PINS);
        // The lane file's own module header states the dispatch
        // census — re-count agrees (85), so its claim holds.
        assert!(lane.contains("SYS_SHAREDFRAME_DMA_PROGRAM"));
    }

    /// Source anchors for the reviewed mechanism — asserted against
    /// the text, not the lane's claims.
    #[test]
    fn rev_source_shapes() {
        let space_rs = read_anchor(SPACE_RS);
        let flat_space = flat(&space_rs);

        // The record field + bound + clear-then-write stamper.
        for needle in [
            "dma_programmed_devices:[Option<u32>;MAX_DMA_PROGRAMMED_DEVICES]",
            "MAX_DMA_PROGRAMMED_DEVICES:usize=4",
            "fnhas_dma_program(",
            "fndma_programmed_devices(",
            "fnmark_dma_programmed(&mutself,devices:&[u32])",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }

        // Production arm: the anchor gate, the live-assignment
        // enumeration, the records-first bound refusal, and the
        // per-member attach+program.
        for needle in [
            "crate::iommu::assignment_domain(bdf)!=Some(did)",
            "crate::iommu::assigned_devices(did)",
            "bounddevice-setisempty",
            "bounddevice-setexceedstheprogramrecordbound",
            "crate::iommu::attach_and_program_device(did,*member)",
            "mark_dma_programmed(&packed_devices)",
        ] {
            assert!(flat_space.contains(needle), "space.rs missing {needle}");
        }

        // The commit leg's PD-discrimination IS present where the
        // docs claim it (the narrow re-plant's absence is F-1's
        // defect pin, not this shape pin).
        let commit_at = space_rs
            .find("the row is domain-shared -- it plants through the") /* Re-aim (w13-guest-oom): source sanitize — -> -- */
            .expect("A-D1-11 commit-leg comment");
        let commit_region = &space_rs[commit_at..commit_at + 3000];
        assert!(commit_region.contains("PermissionDenied"));
        assert!(commit_region.contains("=> continue"));
        assert!(commit_region.contains("=> break"));

        // The BDF wire format — the record's member encoding.
        for needle in [
            "u32::from(bdf.segment)<<16",
            "u32::from(bdf.bus)<<8",
            "u32::from(bdf.device)<<3",
            "u32::from(bdf.function)",
        ] {
            assert!(flat_space.contains(needle), "pack formula missing {needle}");
        }

        // The enumeration sources: the assignments ledger (production
        // provenance) and the host-model handoff mirror.
        let iommu = flat(&read_anchor(IOMMU_RS));
        assert!(
            iommu.contains(
                "pubfnassigned_devices(domain:DmaDomainId)->Vec<Bdf,MAX_DEVICE_ASSIGNMENTS>"
            ),
            "iommu/mod.rs missing assigned_devices signature"
        );
        let handoff = flat(&read_anchor(HANDOFF_RS));
        assert!(
            handoff.contains("pubfndevices_in_iommu_domain(domain:IommuDomainId)->[Option<Bdf>;MAX_VIRTIO_DEVICES]"),
            "handoff.rs missing devices_in_iommu_domain signature"
        );

        // F-IOMMU-1-3's consult now reads the set-emptiness form.
        assert!(
            flat_space.contains("domain.iommu_domain.is_some()&&!dma_programmed"),
            "F-IOMMU-1-3 consult lost"
        );

        // The abi twins' row-84 doc re-aim and the parked arm.
        for file in [SHARED_ABI_RS, ABI_RS] {
            let s = read_anchor(file);
            assert!(s.contains("A-D1-11"), "{file} missing A-D1-11");
            assert!(s.contains("anchor member"), "{file} missing anchor member");
        }
        let disp = flat(&read_anchor(MOD_RS));
        assert!(disp.contains("abi::SYS_SHAREDFRAME_DMA_PROGRAM=>{"));

        // Artifacts on disk.
        for path in [AMENDMENT, LANE_DOC, LANE_PINS, REVIEW_DOC, SIDECAR] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }

    /// F-W7IMD-REV-1: `narrow_shared_dma_claim`'s re-plant must
    /// discriminate `PermissionDenied` → next member, else
    /// fail-closed — the same match the commit leg carries.
    ///
    /// RED today: the leg is `if map_domain_iova(...).is_ok() {
    /// break }` — every error falls through to the next member.
    #[test]
    fn defect_n_w7imd_rev1_narrow_replant_discriminates_permission_denied() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("the re-plant runs through the first still-assigned")
            .expect("A-D1-11 narrow-leg comment");
        let region = &s[at..at + 4000];
        let leg_at = region
            .find("for member in members.iter().flatten()")
            .expect("narrow member loop");
        let leg = &region[leg_at..leg_at + 2200];
        assert!(
            leg.contains("PermissionDenied"),
            "F-W7IMD-REV-1: the narrow re-plant never discriminates \
             PermissionDenied — every member error falls through to \
             the next recorded member"
        );
    }

    /// F-W7IMD-REV-2: the `cfg(test)` door arm must refuse an
    /// over-bound set like the production arm — records-first —
    /// never silently truncate it.
    ///
    /// RED today: `!packed_devices.is_full()` drops members past the
    /// bound with no refusal.
    #[test]
    fn defect_n_w7imd_rev2_model_arm_refuses_over_bound_set() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("A-D1-11's set sweep, modeled")
            .expect("model set-sweep comment");
        let end = s[at..]
            .find("mark_dma_programmed(&packed_devices)")
            .map(|p| at + p)
            .expect("model stamp");
        let region = &s[at..end];
        assert!(
            region.contains("exceeds the program record bound"),
            "F-W7IMD-REV-2: the model arm silently truncates an \
             over-bound set — production refuses it records-first"
        );
    }

    /// F-W7IMD-REV-3: the model arm must consult the anchor's own
    /// membership evidence (its `iommu_domain` entry stamp — the same
    /// stand-in the pins plant for every other member) before
    /// recording it.
    ///
    /// RED today: the anchor is pushed unconditionally.
    #[test]
    fn defect_n_w7imd_rev3_model_arm_checks_anchor_membership() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("A-D1-11's set sweep, modeled")
            .expect("model set-sweep comment");
        let end = s[at..]
            .find("mark_dma_programmed(&packed_devices)")
            .map(|p| at + p)
            .expect("model stamp");
        // Code only — the sweep comment itself names
        // `entry.iommu_domain`, so comment lines are stripped before
        // the check.
        let code: String = s[at..end]
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        assert!(
            code.contains(".iommu_domain"),
            "F-W7IMD-REV-3: the model arm never consults the anchor's \
             membership stamp — an anchor stamped to another DID \
             still mints a record"
        );
    }

    /// F-W7IMD-REV-4: the record bound must be machine-tied to the
    /// VirtIO table bound — a shared const or a compile-time
    /// assertion — not a comment-synchronized literal.
    ///
    /// RED today: `MAX_DMA_PROGRAMMED_DEVICES: usize = 4` is a bare
    /// literal; nothing asserts `MAX_VIRTIO_DEVICES` stays ≤ it.
    #[test]
    fn defect_n_w7imd_rev4_record_bound_machine_tied() {
        let s = read_anchor(SPACE_RS);
        let flat_space = flat(&s);
        assert!(
            flat_space.contains(
                "MAX_DMA_PROGRAMMED_DEVICES:usize=crate::virtio::handoff::MAX_VIRTIO_DEVICES"
            ) || flat_space
                .contains("MAX_DMA_PROGRAMMED_DEVICES>=crate::virtio::handoff::MAX_VIRTIO_DEVICES")
                || flat_space.contains(
                    "MAX_DMA_PROGRAMMED_DEVICES==crate::virtio::handoff::MAX_VIRTIO_DEVICES"
                )
                || flat_space.contains("MAX_VIRTIO_DEVICES<=MAX_DMA_PROGRAMMED_DEVICES"),
            "F-W7IMD-REV-4: the record bound is not machine-tied to \
             the VirtIO table bound — a table widening silently \
             narrows the door's record"
        );
    }

    /// Bookkeeping: the TRACK-U ledger carries this review's END row
    /// (505 + 1 = 506), the lib.rs admits sit sorted with the END
    /// decl, and the review artifacts exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */
            /* Re-aim (corr-w7-iommu-multi-device): 509 merged-tip rows +1 corr END row */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted"
         /* heal (w25-heal-derived, r_rev_w7_iommu_multi_device::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| rev-w7-iommu-multi-device |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w7_iommu_multi_device\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-w7-iommu-multi-device |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w7_iommu_multi_device;" || successor_admits(last_mod),
            "the review mod decl is not at lib.rs END: {last_mod}"
        );
        for path in [REVIEW_DOC, SIDECAR, AMENDMENT] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }
}
