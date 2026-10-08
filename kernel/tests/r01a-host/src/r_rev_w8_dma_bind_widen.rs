//! Review lane `rev-w8-dma-bind-widen` — hostile independent
//! review pins for lane `w8-dma-bind-widen` @`633957636` (PR #98,
//! A-D1-12 — `SYS_SHAREDFRAME_DMA_WIDEN`, row 86: widen a live bound
//! window's domain-visibility ceiling on its live binding; review
//! doc `docs/reviews/REVIEW_W8_DMA_BIND_WIDEN.md`). Read-only on
//! production files and on the lane's own pins: every committed
//! claim was re-derived first-hand — the `rev_*` legs are
//! independent re-executions through the `cfg(test)` model door and
//! the source pins assert the reviewed shapes directly.
//!
//! Verdict SOUND — 0c/0M/0m/1n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-W8DBW-REV-1 (n): `sharedframe_dma_widen`'s out-count
//!   (`replanted += 1`, space.rs ~8979) increments per collected
//!   install unconditionally — including the `row_found == false`
//!   path where the domain ledger lacks the install's recorded
//!   claim tuple (`find(|row| **row == old_row)` miss, or the
//!   domain object itself absent). On that path no ledger row
//!   moved and the SLPT twin never ran, yet RDX claims a replant —
//!   and the window-side `SharedDmaInstall` record already
//!   re-stamped at ~8903 past the absent row, widening the
//!   divergence the exact-tuple release keys on. Unreachable under
//!   the ledger↔install lockstep invariant (the door's own legs
//!   are the only writers); model-constructible by dropping the
//!   ledger row out-of-band — `widen` returns `Ok(1)` with zero
//!   rows moved.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::PhysAddr;
    use crate::mm::vmm;
    use crate::platform::device_tree::AuthorityGrantClass;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vm::{GmemBackendState, VmBackendState, VmmBackend, VmmError};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const AMENDMENT: &str = "docs/ring0/decisions/A-D1-12-SHAREDFRAME-DMA-WIDEN.md";
    const LANE_DOC: &str = "docs/tracku/W8_DMA_BIND_WIDEN.md";
    const LANE_PINS: &str = "kernel/tests/r01a-host/src/r_w8_dma_bind_widen.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W8_DMA_BIND_WIDEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w8-dma-bind-widen.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

    const VSPACE_ROOT: u64 = 0x0300_0000;
    const USER_VA: u64 = 0x0000_0040_0000;
    const GPA_BASE: u64 = 0x1000;
    const FRAME_SLOT: usize = 1;
    const DMA_R: u8 = crate::dma_domain::DMA_PERM_READ;
    const DMA_W: u8 = crate::dma_domain::DMA_PERM_WRITE;

    fn fresh_space() -> (Box<CapabilitySpace>, u64, u64) {
        CDT.lock().init(2048);
        CapabilitySpace::test_clear_pending_reclaim();
        vmm::reset_vspaces();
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

    /// Vm + vCPU + derived GuestMemory through the production cap
    /// path: authority 4, vm 5, vcpu 7, gmem 8.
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

    /// A backed gmem: one 4 KiB frame in `root` slot `FRAME_SLOT`,
    /// committed at `GPA_BASE`.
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

    /// Derive a 1-page window over the backed gmem into
    /// `destination` slot `slot`; returns (window id, window cptr).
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

    /// Mint a DmaDomain through the production door into
    /// `destination` slot `slot`; returns (domain id, domain cptr).
    fn minted_domain(
        space: &mut CapabilitySpace,
        root: u64,
        destination: u64,
        slot: u64,
    ) -> (u64, u64) {
        let root_h = crate::cnode_h(&*space, root);
        let domain_id = space
            .dma_domain_create(root_h, dest_cptr(4), 2, slot as usize)
            .expect("dma domain create");
        let cap = space
            .test_slot_cap(destination, slot as usize)
            .expect("domain cap");
        assert_eq!(cap.cap_type, CapType::DmaDomain);
        assert!(cap.has_right(CapRights::WRITE));
        (domain_id, dest_cptr(slot))
    }

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// (a) Gate battery re-executed independently — the row-79 cap
    /// alphabet verbatim (root live → SharedFrame + WRITE → CDT →
    /// named live), the mask check before any binding state, the
    /// reserved-in word, then the binding consults.
    #[test]
    fn rev_gate_battery_and_arg_ordering() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");

        // Dead root → CapSpace before anything else.
        let dead_root = ObjectHandle {
            id: root_h.id + 10_000,
            generation: 0,
        };
        assert!(matches!(
            space.sharedframe_dma_widen(dead_root, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // Wrong-typed cap (the domain cap is not a SharedFrame).
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, dom_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // Missing cap slot.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, dest_cptr(63), (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::CapSpace(_))
        ));
        // Out-of-mask perms → InvalidArgument before the binding is
        // consulted (proved by running it against an unbound window
        // too — the mask refusal wins).
        let (sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        let _ = sf2_id;
        for bad in [4u64, 8, u64::MAX] {
            assert!(matches!(
                space.sharedframe_dma_widen(root_h, sf_cptr, bad, 0),
                Err(VmmError::InvalidArgument(_))
            ));
            assert!(matches!(
                space.sharedframe_dma_widen(root_h, sf2_cptr, bad, 0),
                Err(VmmError::InvalidArgument(_))
            ));
        }
        // reserved != 0 → InvalidArgument.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 7),
            Err(VmmError::InvalidArgument(_))
        ));
        // Unbound window → InvalidMapping.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Dead/recycled bound domain → InvalidMapping (generation-exact).
        space.test_free_dma_domain(dom_id);
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        // Nothing moved through the refusals.
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R
        );
    }

    /// (b) Effective-mask compare re-executed: identical ⇒ `Ok(0)`
    /// without a re-stamp; a word dropping a held bit refuses
    /// records-first (narrowing + disjoint); only a strict widening
    /// commits. `0` and `R|W` are the same effective ceiling.
    #[test]
    fn rev_effective_mask_compare() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (_dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        // Bind ceiling 0 ≡ R|W — every word is a narrowing or
        // identical, never a widening.
        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, 0)
            .expect("bind 0");
        assert_eq!(space.sharedframe_dma_widen(root_h, sf_cptr, 0, 0), Ok(0));
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        for narrow in [DMA_R as u64, DMA_W as u64] {
            assert!(matches!(
                space.sharedframe_dma_widen(root_h, sf_cptr, narrow, 0),
                Err(VmmError::InvalidMapping(_))
            ));
        }

        // Disjoint words refuse: R-bound window widened to W drops R.
        let (sf2_id, sf2_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 11);
        let (_d2, dom2_cptr) = minted_domain(&mut space, root, destination, 12);
        space
            .sharedframe_dma_bind(root_h, sf2_cptr, dom2_cptr, DMA_R as u64)
            .expect("bind R");
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, DMA_W as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        assert_eq!(
            space.sharedframe_object(sf2_id).unwrap().dma_bind_perms(),
            DMA_R | DMA_W
        );
        // Narrowing back stays refused — row 79's discipline.
        assert!(matches!(
            space.sharedframe_dma_widen(root_h, sf2_cptr, DMA_R as u64, 0),
            Err(VmmError::InvalidMapping(_))
        ));
        let _ = sf_id;
    }

    /// (c) Lockstep replant re-executed: the ceiling re-stamps and
    /// the install's claim row + `SharedDmaInstall` record move to
    /// `install_perms & widen_perms` in the same commit; row 79's
    /// re-bind stays refused on the live window.
    #[test]
    fn rev_lockstep_replant() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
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
        // R ceiling plants the row at R even though the install
        // carries W.
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
        // Row-79 re-bind to R|W still refuses — widening is row 86.
        assert!(matches!(
            space.sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, (DMA_R | DMA_W) as u64),
            Err(VmmError::InvalidMapping(_))
        ));

        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R | DMA_W
        );
        // Ledger row and install record moved in lockstep — same
        // tuple, widened perms word.
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| {
                m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == (DMA_R | DMA_W)
            }));
        let dma = space
            .sharedframe_object(sf_id)
            .unwrap()
            .installed()
            .iter()
            .flatten()
            .next()
            .unwrap()
            .dma
            .unwrap();
        assert_eq!(dma.mapping.perms, DMA_R | DMA_W);
        // Idempotent: nothing moves again.
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
    }

    /// (d) The install's own rights cap the row: an R-only install
    /// under a widened R|W ceiling gains nothing — ceiling commits,
    /// zero rows replant.
    #[test]
    fn rev_install_rights_cap_the_row() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
        // Read-only install: no FRAME_MAP_WRITE.
        space
            .sharedframe_map(root_h, sf_cptr, PhysAddr::new(VSPACE_ROOT), USER_VA, 0, 0)
            .expect("map ro");
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(0)
        );
        assert_eq!(
            space.sharedframe_object(sf_id).unwrap().dma_bind_perms(),
            DMA_R | DMA_W
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
    }

    /// (e) Widen → demote → release re-executed end-to-end: the
    /// demote narrows the widened row in lockstep (install_perms
    /// re-derives from the post-demote map_flags — the widened W
    /// cannot be resurrected), and the unmap sweep releases the
    /// moved row by exact tuple, refcount included.
    #[test]
    fn rev_widen_then_demote_and_release() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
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
        assert_eq!(
            space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0),
            Ok(1)
        );
        // Demote W → R under the widened ceiling: the row narrows to
        // the install's own post-demote rights.
        assert_eq!(
            space
                .sharedframe_protect(root_h, sf_cptr, GPA_BASE, 0)
                .unwrap(),
            1
        );
        assert!(space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .any(|m| { m.iova == GPA_BASE && m.frame_ref == frame_id && m.perms == DMA_R }));
        // Release still matches the (moved) tuple exactly.
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 1);
        assert_eq!(space.sharedframe_unmap(root_h, sf_cptr).unwrap(), 1);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());
        assert_eq!(space.frame_object(frame_id).unwrap().dma_ref_count(), 0);
    }

    /// (f) Wire surface + mechanism shapes re-asserted at source:
    /// the door's gate order (cap battery → mask → reserved →
    /// binding), the effective-mask compare, the records-first
    /// re-stamp, the `if row_found`-gated discriminated twin legs,
    /// the dispatch arm's `frame.rdx` in/out, and the abi-twin
    /// const + register-map + libveridian rows.
    #[test]
    fn rev_source_shapes() {
        let space_rs = flat(&read_anchor(SPACE_RS));
        let at = space_rs
            .find(&flat("fn sharedframe_dma_widen"))
            .expect("widen door");
        let door = &space_rs[at..(at + 22000).min(space_rs.len())];
        // Battery before mask before reserved before binding consult.
        let cap_gate = door
            .find(&flat("shared-frame dma widen requires WRITE"))
            .unwrap();
        let cdt_gate = door.find(&flat("cdt_node == CDT_NODE_NONE")).unwrap();
        let live_gate = door
            .find(&flat("shared-frame cap names a dead object"))
            .unwrap();
        let mask_gate = door.find(&flat("perms outside the DMA_PERM mask")).unwrap();
        let reserved_gate = door.find(&flat("reserved arg must be zero")).unwrap();
        let binding_gate = door.find(&flat("window is not dma-bound")).unwrap();
        let domain_gate = door
            .find(&flat("bound dma domain is dead or recycled"))
            .unwrap();
        let lifecycle_gate = door.find(&flat("not in a mappable lifecycle")).unwrap();
        assert!(
            cap_gate < cdt_gate
                && cdt_gate < live_gate
                && live_gate < mask_gate
                && mask_gate < reserved_gate
                && reserved_gate < binding_gate
                && binding_gate < domain_gate
                && domain_gate < lifecycle_gate,
            "widen gate ordering drifted"
        );
        // Widen-only compare: identical → Ok(0) before any collect;
        // a dropped bit refuses.
        assert!(
            door.contains(&flat("if new_eff == current_eff { return Ok(0); }"))
                && door.contains(&flat("may only widen bound perms")),
            "effective-mask compare shape drifted"
        );
        // Records-first: bind_dma_domain re-stamp precedes the row loop.
        let restamp = door
            .find(&flat("bind_dma_domain(domain_handle, new_perms_u8)"))
            .unwrap();
        let collect = door.find(&flat("let mut targets")).unwrap();
        let rowloop = door.find(&flat("for &m in targets.iter()")).unwrap();
        assert!(
            collect < restamp && restamp < rowloop,
            "records-first ordering drifted (collect → re-stamp → rows)"
        );
        // Twin legs gated on the found row + discriminated replant.
        assert!(
            door.contains(&flat("if row_found"))
                && door.contains(&flat("Err(crate::iommu::IommuError::PermissionDenied)",))
                && door.contains(&flat("unmap_domain_iova")),
            "SLPT-twin drain/replant shape drifted"
        );
        // The install record re-stamp precedes the ledger consult.
        let rec = door
            .find(&flat(
                "update_install_dma_perms(m, m.map_flags, new_row_perms)",
            ))
            .unwrap();
        let ledger = door.find(&flat("find(|row| **row == old_row)")).unwrap();
        assert!(
            rec < ledger,
            "install record must re-stamp before the row consult"
        );

        let mod_rs = flat(&read_anchor(MOD_RS));
        // Dispatch arm passes frame.rdx in and writes it out on Ok.
        let arm_at = mod_rs
            .find(&flat("abi::SYS_SHAREDFRAME_DMA_WIDEN =>"))
            .unwrap();
        let arm = &mod_rs[arm_at..(arm_at + 4000).min(mod_rs.len())];
        assert!(
            arm.contains(&flat("frame.rdi, frame.rsi, frame.rdx")),
            "dispatch arm must pass the reserved word into the door"
        );
        assert!(
            arm.contains(&flat("frame.rdx = replanted")),
            "dispatch arm must write installs-replanted to RDX on Ok"
        );

        for twin in [ABI_RS, SHARED_ABI_RS] {
            let s = flat(&read_anchor(twin));
            assert!(
                s.contains(&flat("pub const SYS_SHAREDFRAME_DMA_WIDEN: u64 = 86;")),
                "{twin} missing the row-86 const"
            );
            assert!(
                s.contains(&flat("SYS_SHAREDFRAME_DMA_WIDEN")),
                "{twin} missing the register-map row"
            );
        }
        let wrapper = flat(&read_anchor(LIBVERIDIAN_RS));
        assert!(
            wrapper.contains(&flat("fn sharedframe_dma_widen"))
                && wrapper.contains(&flat("widen_perms")),
            "libveridian wrapper missing"
        );
    }

    /// (g) Dispatch census + manifest cells re-counted on this head.
    #[test]
    fn rev_dispatch_census_and_wire_shape() {
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("arms = 85") && manifest.contains("members = 87"), /* Re-aim (corr-w8-dma-bind-widen): merged dense 0…86 dispatch surface */
            "manifest census cells drifted"
        );
        let abi = read_anchor(ABI_RS);
        let names = abi
            .lines()
            .filter(|l| l.trim_start().starts_with("pub const SYS_"))
            .filter(|l| !l.contains("SYS_ERR_"))
            .count();
        /* Re-aim (corr-w8-dma-bind-widen) */
        /* Re-aim (corr-w8-dma-bind-widen) */
        assert_eq!(
            names,
            102, /* Re-aim (merge-w13-guest-oom union): +SYS_TCB_BIND_NOTIFICATION row 92 */
            /* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */ /* Re-aim (merge-corr-ipc-fase2): fused-tip census — 98 + 2 NBSEND/NBRECV names */ /* Re-aim (ipc-fase2): +2 — NBSEND/NBRECV */ /* Re-aim (merge-corr-ipc-fase1): +1 SYS_TCB_SET_IPC_BUFFER */ /* Re-aim (merge-exp-irq): +1 SYS_IRQ_CONTROL */
            "SYS_* name census drifted"
        ); /* Re-aim (corr-w8-dma-bind-widen) */
        let shared = read_anchor(SHARED_ABI_RS);
        let shared_names = shared
            .lines()
            .filter(|l| l.trim_start().starts_with("pub const SYS_"))
            .filter(|l| !l.contains("SYS_ERR_"))
            .count();
        assert_eq!(
            shared_names,
            102, /* Re-aim (merge-w13-guest-oom union): +1 SYS_TCB_BIND_NOTIFICATION twin *//* Re-aim (merge-corr-ipc-fase3): fase-3 consolidated the reply_recv arms — verbatim plan_leg delivery */
            /* Re-aim (merge-corr-ipc-fase2): fused-tip census — 98 + 2 NBSEND/NBRECV shared twins */ /* Re-aim (ipc-fase2): +2 */ /* Re-aim (merge-corr-ipc-fase1): +1 SET_IPC_BUFFER twin */ /* Re-aim (merge-exp-irq): +1 SYS_IRQ_CONTROL twin */
            "shared twin SYS_* census drifted"
        ); /* Re-aim (corr-w8-dma-bind-widen) */
        // The lane's own pin module must pin the door's end-to-end
        // contract (it does — re-executed green on this head).
        let lane = read_anchor(LANE_PINS);
        assert!(
            lane.contains("widen_replants_claim_rows")
                && lane.contains("widen_then_demote_lockstep")
                && lane.contains("widened_rows_release_on_unmap"),
            "lane pin file lost its mechanism legs"
        );
    }

    /// F-W8DBW-REV-1: RDX = "installs replanted" must count only
    /// rows actually moved — on the `row_found == false` path (the
    /// ledger lacks the install's recorded claim tuple) nothing
    /// replants, so the door must answer `Ok(0)` or refuse.
    ///
    /// RED today: `replanted += 1` is unconditional — the door
    /// returns `Ok(1)` over a diverged ledger while the window-side
    /// record has already re-stamped past the absent row.
    #[test]
    fn defect_n_w8dbw_rev1_replanted_count_counts_only_found_rows() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root, destination) = fresh_space();
        let (_gmem_id, gmem_cptr) = model_vm_family(&mut space, root, destination);
        let frame_id = backed_gmem(&mut space, root, gmem_cptr);
        let root_h = crate::cnode_h(&*space, root);
        vmm::register_vspace(PhysAddr::new(VSPACE_ROOT), root_h);
        let (_sf_id, sf_cptr) = derived_window(&mut space, root, destination, gmem_cptr, 9);
        let (dom_id, dom_cptr) = minted_domain(&mut space, root, destination, 10);

        space
            .sharedframe_dma_bind(root_h, sf_cptr, dom_cptr, DMA_R as u64)
            .expect("bind R");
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
        // Diverged state, constructed out-of-band (the model can
        // express it — production's lockstep keeps it unreachable):
        // drop the install's ledger row, leaving the window-side
        // `SharedDmaInstall` record claiming it.
        let pos = space
            .dma_domain_object(dom_id)
            .unwrap()
            .mappings
            .iter()
            .position(|m| m.iova == GPA_BASE && m.frame_ref == frame_id)
            .expect("claim row planted");
        space
            .dma_domain_object_mut(dom_id)
            .unwrap()
            .mappings
            .remove(pos);
        assert!(space.dma_domain_object(dom_id).unwrap().mappings.is_empty());

        let result = space.sharedframe_dma_widen(root_h, sf_cptr, (DMA_R | DMA_W) as u64, 0);
        assert!(
            matches!(result, Ok(0) | Err(_)),
            "F-W8DBW-REV-1: widen reported replants over a ledger row \
             that never existed — Ok(1) claimed with zero rows moved \
             ({result:?})"
        );
    }

    /// Bookkeeping: the TRACK-U ledger carries this review's END
    /// row (511 + 1 = 512), the lib.rs admits sit sorted with the
    /// END decl, and the review artifacts exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): +3 sparse-init END rows */ /* Re-aim (merge-corr-w8-dma-bind-widen): +3 widen-chain END rows */
            "TRACK-U `| ` census drifted"
        ); /* Re-aim (corr-w8-dma-bind-widen): union tip 518 +1 corr END row */ /* heal (w25-heal-derived, r_rev_w8_dma_bind_widen::tracker_census_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| rev-w8-dma-bind-widen |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_w8_dma_bind_widen\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-w8-dma-bind-widen |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_rev_w8_dma_bind_widen;" || successor_admits(last_mod),
            "the review mod decl is not at lib.rs END: {last_mod}"
        );
        for path in [REVIEW_DOC, SIDECAR, AMENDMENT, LANE_DOC] {
            assert!(anchor_path(path).exists(), "missing {path}");
        }
    }
}
