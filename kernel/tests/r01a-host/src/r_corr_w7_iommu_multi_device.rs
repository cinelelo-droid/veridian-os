//! CORRECTIVE leg — lane `w7-iommu-multi-device` (A-D1-11,
//! `SYS_SHAREDFRAME_DMA_PROGRAM` row 84's bound device-set record).
//! Closes the four note-class findings of `rev/w7-iommu-multi-device` @
//! `61854fb1` (rev PR → `wave1/integration`, verdict SOUND 0c/0M/0m/4n),
//! landed on the merged head where the w6-dma-bind-perms chain's
//! `bind_perms` ceiling fuses into the A-D1-11 surface:
//!   * F-W7IMD-REV-1 (n): `narrow_shared_dma_claim`'s re-plant fell
//!     through to the next recorded member on ANY error. Fixed shape:
//!     the commit leg's match — `Ok(()) => break`,
//!     `Err(IommuError::PermissionDenied) => continue` (a detached
//!     member falls through to the next member), `Err(_) => break`
//!     (fail-closed verbatim).
//!   * F-W7IMD-REV-2 (n): the `cfg(test)` door arm silently truncated
//!     an over-bound set (`!packed_devices.is_full()`). Fixed shape:
//!     a records-first
//!     `InvalidState("bound device-set exceeds the program record
//!     bound")` refusal — the truncation is gone.
//!   * F-W7IMD-REV-3 (n): the model pushed the anchor unconditionally.
//!     Fixed shape: the anchor's own `entry.iommu_domain == Some(did)`
//!     stamp is consulted (production's `assignment_domain`
//!     membership mirror); an unstamped or other-DID anchor refuses
//!     `InvalidState("device is not attached to the window's bound
//!     dma domain")` before any record mints.
//!   * F-W7IMD-REV-4 (n): `MAX_DMA_PROGRAMMED_DEVICES` duplicated
//!     `MAX_VIRTIO_DEVICES` by comment only. Fixed shape: the
//!     machine tie `const _: () = assert!(
//!     crate::virtio::handoff::MAX_VIRTIO_DEVICES <=
//!     MAX_DMA_PROGRAMMED_DEVICES)` under
//!     `#[cfg(any(feature = "virtio", test))]`.
//! All four `defect_n_w7imd_rev*` pins flip green with no edits to the
//! review file's defect tests; this module re-derives each fix at
//! source AND on the host model.
//!
//! Software-model evidence only — the recorded set is kernel
//! bookkeeping; IOMMU-programmed domains keep refusing the door on
//! the model.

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
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W7_IOMMU_MULTI_DEVICE.md";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w7_iommu_multi_device.rs";
    const LANE_DOC: &str = "docs/tracku/CORR_W7_IOMMU_MULTI_DEVICE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w7-iommu-multi-device.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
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
    /// Fourth member — device 9 → 0x48 (the table-full boundary leg).
    const DEV4_BDF: Bdf = Bdf {
        segment: 0,
        bus: 0,
        device: 9,
        function: 0,
    };
    const DEV4_PACKED: u32 = 0x48;
    /// The bound IOMMU domain id the fixtures stamp.
    const DID_A: u16 = 3;
    /// A second DID — the other-domain anchor leg stamps this.
    const DID_B: u16 = 9;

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
    /// `destination` slot `slot` (the lane's fixture shape).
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

    /// DID stamper — parameterized (the re-DID leg needs the bound
    /// domain on a different DID).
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

    /// A bound SharedFrame + stamped DmaDomain + anchor device cap —
    /// every fixture that reaches the door's model arm.
    fn bound_fixture() -> (Box<CapabilitySpace>, ObjectHandle, u64, u64, u64, u64, u64) {
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr, _dh) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind");
        stamp_did(&mut space, dom_id, DID_A);
        let dev_cptr = device_cap(&mut space, destination, 11, DEV_BDF);
        (space, root_h, destination, sf_id, sf_cptr, dev_cptr, dom_id)
    }

    /// F-W7IMD-REV-1 — source leg: `narrow_shared_dma_claim`'s
    /// re-plant carries the commit leg's discrimination — `Ok(()) =>
    /// break`, `PermissionDenied => continue`, `Err(_) => break` —
    /// and the commit leg keeps its identical shape (member-invariant
    /// parity the docs claim).
    #[test]
    fn f1_narrow_replant_discriminates_permission_denied() {
        let s = read_anchor(SPACE_RS);
        let narrow = flat(fn_body(&s, "fn narrow_shared_dma_claim"));
        let loop_at = narrow
            .find("for member in members.iter().flatten()")
            .expect("narrow member loop");
        let leg = &narrow[loop_at..];
        for needle in [
            "match crate::iommu::map_domain_iova",
            "Ok(()) => break",
            "Err(crate::iommu::IommuError::PermissionDenied) => continue",
            "Err(_) => break",
        ] {
            assert!(leg.contains(needle), "narrow re-plant missing {needle}");
        }
        // Parity: the commit leg (inside `sharedframe_map`'s install
        // sweep) carries the same three-arm match — the
        // member-invariant discrimination the docs claim.
        let commit = flat(fn_body(&s, "pub(crate) fn sharedframe_map"));
        assert!(
            commit.contains("Err(crate::iommu::IommuError::PermissionDenied) => continue"),
            "commit leg lost its PermissionDenied arm"
        );
    }

    /// F-W7IMD-REV-2 — source leg: the `cfg(test)` arm's sweep refuses
    /// an over-bound set records-first; the silent-truncation guard is
    /// gone.
    #[test]
    fn f2_records_first_over_bound_refusal() {
        let s = read_anchor(SPACE_RS);
        let at = s
            .find("A-D1-11's set sweep, modeled")
            .expect("model-arm sweep comment");
        let end = s[at..]
            .find("mark_dma_programmed(&packed_devices)")
            .expect("record commit");
        let region = &s[at..at + end];
        assert!(
            region.contains("bound device-set exceeds the program record bound"),
            "model arm lost the records-first over-bound refusal"
        );
        assert!(
            !region.contains("!packed_devices.is_full()"),
            "the silent-truncation guard is back"
        );
    }

    /// F-W7IMD-REV-2 — behavioral leg: the boundary the machine tie
    /// makes the only reachable one — a table-full 4-member set mints
    /// whole (anchor + 3 DID-exact members land; nothing past the
    /// bound exists to truncate). The over-bound refusal itself is
    /// unreachable by construction (F-W7IMD-REV-4 ties the table's
    /// bound ≤ the record bound) — its guard is the source leg above.
    #[test]
    fn f2_table_full_set_mints_whole() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root_h, destination, sf_id, sf_cptr, dev_cptr, _dom_id) = bound_fixture();
        stamp_member(DEV_BDF, DID_A);
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamp_member(DEV2_BDF, DID_A);
        device_cap(&mut space, destination, 16, DEV3_BDF);
        stamp_member(DEV3_BDF, DID_A);
        device_cap(&mut space, destination, 17, DEV4_BDF);
        stamp_member(DEV4_BDF, DID_A);

        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(
            sf.dma_programmed_devices(),
            [
                Some(DEV_PACKED),
                Some(DEV2_PACKED),
                Some(DEV3_PACKED),
                Some(DEV4_PACKED),
            ]
        );
    }

    /// F-W7IMD-REV-3 — behavioral leg: an unstamped anchor (membership
    /// never planted) refuses the door before any record mints — the
    /// unconditional push is gone.
    #[test]
    fn f3_unstamped_anchor_refuses() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root_h, destination, sf_id, sf_cptr, dev_cptr, _dom_id) = bound_fixture();
        // Member stamped, anchor not — the anchor consult refuses first.
        device_cap(&mut space, destination, 15, DEV2_BDF);
        stamp_member(DEV2_BDF, DID_A);
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert!(!sf.has_dma_program());
        assert_eq!(sf.dma_programmed_devices(), [None, None, None, None]);
    }

    /// F-W7IMD-REV-3 — behavioral leg: an anchor stamped to a
    /// DIFFERENT DID refuses exactly like the unstamped one; a
    /// re-stamp to the bound DID mints `{anchor}`.
    #[test]
    fn f3_other_did_anchor_refuses_then_restamp() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root_h, _destination, sf_id, sf_cptr, dev_cptr, _dom_id) = bound_fixture();
        stamp_member(DEV_BDF, DID_B);
        assert!(matches!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Err(DmaDomainError::InvalidState(_))
        ));
        stamp_member(DEV_BDF, DID_A);
        assert_eq!(
            space.sharedframe_dma_program(root_h, sf_cptr, dev_cptr, 0),
            Ok(0)
        );
        let sf = space.sharedframe_object(sf_id).expect("sharedframe");
        assert_eq!(
            sf.dma_programmed_devices(),
            [Some(DEV_PACKED), None, None, None]
        );
    }

    /// F-W7IMD-REV-4 — source leg: the record bound is machine-tied to
    /// the VirtIO table's membership bound — a compile-time assert,
    /// not a comment.
    #[test]
    fn f4_record_bound_machine_tied() {
        let flat_space = flat(&read_anchor(SPACE_RS));
        for needle in [
            "crate::virtio::handoff::MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES",
            "const _: () = assert!",
        ] {
            assert!(flat_space.contains(needle), "machine tie missing {needle}");
        }
    }

    /// Defect-green re-derivation: the review file still carries all
    /// four `defect_n_w7imd_rev*` tests, and each needle they check
    /// holds green on the merged tree.
    #[test]
    fn defect_pins_flip_green() {
        let rev = read_anchor(REV_PIN);
        for name in [
            "defect_n_w7imd_rev1_narrow_replant_discriminates_permission_denied",
            "defect_n_w7imd_rev2_model_arm_refuses_over_bound_set",
            "defect_n_w7imd_rev3_model_arm_checks_anchor_membership",
            "defect_n_w7imd_rev4_record_bound_machine_tied",
        ] {
            assert!(rev.contains(name), "review file lost {name}");
        }
        let s = read_anchor(SPACE_RS);
        // F-1's needle region: the narrow-leg comment → member loop →
        // PermissionDenied inside the loop's 2200 chars.
        let at = s
            .find("the re-plant runs through the first still-assigned")
            .expect("narrow-leg comment");
        let region = &s[at..at + 4000];
        let leg_at = region
            .find("for member in members.iter().flatten()")
            .unwrap();
        assert!(region[leg_at..leg_at + 2200].contains("PermissionDenied"));
        // F-2 + F-3's region: the model sweep → the record commit.
        let at = s.find("A-D1-11's set sweep, modeled").unwrap();
        let end = s[at..]
            .find("mark_dma_programmed(&packed_devices)")
            .unwrap();
        let region = &s[at..at + end];
        assert!(region.contains("exceeds the program record bound"));
        let stripped: String = region
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        assert!(stripped.contains(".iommu_domain"));
        // F-4's tie.
        assert!(flat(&s).contains("MAX_VIRTIO_DEVICES <= MAX_DMA_PROGRAMMED_DEVICES"));
    }

    /// The review doc's corrective addendum records all four closures.
    #[test]
    fn review_addendum_records_closure() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr/w7-iommu-multi-device",
            "F-W7IMD-REV-1",
            "F-W7IMD-REV-2",
            "F-W7IMD-REV-3",
            "F-W7IMD-REV-4",
            "Closed",
        ] {
            assert!(doc.contains(needle), "review addendum missing {needle}");
        }
    }

    /// Evidence: lane doc, sidecar, TRACK-U END row, lib.rs admits,
    /// R0_14 live recounts.
    #[test]
    fn evidence_and_bookkeeping() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "F-W7IMD-REV-1",
            "F-W7IMD-REV-4",
            "corr/w7-iommu-multi-device",
            "bound device-set",
            "anchor",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w7-iommu-multi-device", "GATES:"] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let tcb = read_anchor(R0_14);
        for needle in [
            "16,660",  /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip cap census */
            "158,670", /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip total */
            "corr-w7-iommu-multi-device",
        ] {
            assert!(tcb.contains(needle), "R0_14 missing {needle}");
        }
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_corr_w7_iommu_multi_device\""));
        assert!(lib.contains("\"| corr-w7-iommu-multi-device |\""));
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w7_iommu_multi_device;" || successor_admits(last_mod),
            "the corr mod decl is not at lib.rs END: {last_mod}"
        );
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| corr-w7-iommu-multi-device |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        for path in [REVIEW_DOC, LANE_DOC, SIDECAR, REV_PIN] {
            assert!(
                crate::source_pins::repo_root().join(path).exists(),
                "missing {path}"
            );
        }
    }

    /// Bookkeeping: the TRACK-U ledger carries this corrective's END
    /// row (509 merged + 1 = 510), and the impl/rev Evidence cells
    /// carry the closure pointer.
    #[test]
    fn tracker_census() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): merged-tip ledger census */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U `| ` census drifted (+1: this lane's END row)"
         /* heal (w25-heal-derived, r_corr_w7_iommu_multi_device::tracker_census): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);
        for needle in [
            "| w7-iommu-multi-device |",
            "| rev-w7-iommu-multi-device |",
            "| w7-linux-guest-init |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| rev-w7-linux-guest-init |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| corr-w7-linux-guest-init |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| w8-dma-bind-widen |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| rev-w8-dma-bind-widen |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| corr-w8-dma-bind-widen |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| ipc-fase0 |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| rev-ipc-fase0 |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "| corr-ipc-fase0 |", /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane rows admitted */
            "correction landed via corr-w7-iommu-multi-device",
        ] {
            assert!(ledger.contains(needle), "ledger missing {needle}");
        }
    }
}
