//! LANE 8 — security regression & targeted verification.
//!
//! Independent, *behavioural* pins for capability-revocation /
//! isolation properties the demonstrated native path depends on and
//! which the existing host suite does not exercise (it covers them
//! textually, or covers only neighbouring legs):
//!
//! **R1 — a revoked IoPort grant must actually be withdrawn.**
//! `SYS_CNODE_REVOKE` (`kernel/src/syscall/mod.rs`) recomputes every
//! thread's `allowed_io_ranges` **iff** `revoke_cap_in_slot` reports
//! `removed_ioport`; the derivation that recompute stamps is
//! `CapabilitySpace::ioport_ranges_for_root`. A dead port grant left in
//! `allowed_io_ranges` is port authority without a capability — the
//! primitive the native UART claim and the driver grants ride.
//!
//! Inventory note (why this and not the buried-cap leg): the
//! *container-buried* `removed_ioport` propagation is already
//! behavioural — `r_exp_revoke::revoke_cascades_through_dead_containers`
//! (ADR EXP-REVOKE-CDT §5) asserts the flag for an IoPort buried in a
//! depth-2 CNode cascade. What is **not** covered anywhere is (a) the
//! flag for a plain top-level IoPort revoke, (b) the *derived
//! privilege* — `ioport_ranges_for_root` after the revoke. R1 closes
//! both on the REVOKE arm.
//!
//! **R2 — `CNODE_REVOKE` decodes the full CPtr path (F-CL-4), total
//! over the subtree, and scoped to it.**
//! A delegated subtree anchored inside a child CNode is revocable, the
//! anchor slot inside that child goes with it, every derived descendant
//! in every CNode dies, the CNode capability that merely *addresses*
//! the child is untouched, and an independently installed cap on the
//! same object in another CSpace root still grants. The pre-F-CL-4 flat
//! root-slot decode cannot express the first three. Today only a
//! textual pin stands there — `r_audit_cap_lifecycle::defect_cl4_move_
//! revoke_flat_decode` asserts the string `lookup_slot_cap` appears in
//! a 3,500-char window of the function — plus
//! `r_fix_w25_cap_lifecycle::fix_cl4_move_revoke_full_cptr` (same
//! window, text).
//!
//! **R3 — the DECLARED-WINDOW IoMem retype gate, on the boot's own
//! record shape, with the positive control.**
//! Boot evidence at baseline 3ccab05b9 (lane 2 `serial-l2.log:25553`):
//! the bootcheck gauntlet reports
//! `[init] ERROR: unowned declared-window retype minted a cap!` — an
//! unowned retype over the slot-20 reserved page MINTS. The host
//! predicate is `CapabilitySpace::retype_into_slot`'s IoMem arm and it
//! *is* host-reachable, but every existing host pin drives a synthetic
//! record (`r24_4`/`r24_6a` use dev0, ns=1 id=0, `0xFE80_0000`), never
//! the reserved-page record (`ns=1 id=2`, `Generic(0x20)`,
//! `DeviceCapabilities::from_bits(0)`) nor the boot's memory map. R3
//! drives that shape and asserts BOTH legs, so a gate that merely
//! refuses everything cannot pass.
//!
//! Software-model evidence only (host harness, no hardware claim). All
//! tests take the single `HARNESS_TEST_LOCK` and leave the global claim
//! tables clean.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DECLARED_DEVICE_NAMESPACE, DeviceId, DeviceTree, DeviceType, PlatformDevice,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership;
    use crate::sched::tcb::MAX_IO_RANGES;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// COM1's port span — the range the native console/shell path holds
    /// through `SYS_IOPORT_ENABLE`.
    const COM1: (u16, u16) = (0x3F8, 0x3FF);
    const NO_RANGES: [Option<(u16, u16)>; MAX_IO_RANGES] = [None; MAX_IO_RANGES];

    /// An IoPort capability over `[start, end]` — the `object_ref`
    /// encoding is `start | (end << 16)` (F-CNODE-1-8).
    fn ioport_cap(start: u16, end: u16) -> Capability {
        Capability::new(
            CapType::IoPort,
            CapRights::ALL,
            (start as u64) | ((end as u64) << 16),
        )
    }

    /// A CNode (radix 6 → 64 slots) carrying its self capability at slot
    /// 0, so CPtr 0 addresses the root itself.
    fn new_root_cnode(space: &mut CapabilitySpace) -> u64 {
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self capability");
        root
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        CDT.lock().init(2048);
        // Materialize from a const: `Box::new(CapabilitySpace::new())`
        // builds a ~1.9 MiB stack temporary and overflows the test thread.
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = new_root_cnode(&mut space);
        (space, root)
    }

    /// Derive a capability under `source`'s exact CDT edge and install it
    /// at `cnode_id`/`slot` — the edge primitive COPY uses, through the
    /// insert seam so the fixture stays off the ownership binding table
    /// (order-independent under the shared harness lock).
    fn install_derived(
        space: &mut CapabilitySpace,
        source: &Capability,
        cnode_id: u64,
        slot: usize,
    ) -> Capability {
        let mut child = source.mint(CapRights::ALL, 0).expect("mint derived cap");
        let (node, edge_gen) =
            CapabilitySpace::test_derive_cdt_node(source.cdt_node, source.cdt_gen)
                .expect("derive the child edge");
        child.cdt_node = node;
        child.cdt_gen = edge_gen;
        space
            .test_insert_cap(cnode_id, slot, child)
            .expect("install the derived cap");
        space.test_slot_cap(cnode_id, slot).expect("derived cap")
    }

    /// R1 — the sole IoPort capability of a CSpace root, revoked through
    /// the same `revoke_cap_in_slot` the `SYS_CNODE_REVOKE` arm calls.
    ///
    /// Mutation criteria (each assert is a separate break):
    ///  * the top-level dead-edge sweep stops flagging `removed_ioport`
    ///    for the target's own slot → the dispatcher skips
    ///    `recompute_ioport_ranges` and the withdrawn grant survives in
    ///    every `allowed_io_ranges` entry;
    ///  * the sweep stops removing IoPort corpses → the slot stays
    ///    occupied and `ioport_ranges_for_root` keeps granting from it;
    ///  * the revoke stops being total → the same CPtr still resolves.
    #[test]
    fn revoke_of_the_sole_ioport_cap_withdraws_the_grant_and_reports_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();

        space
            .test_insert_cap(root, 5, ioport_cap(COM1.0, COM1.1))
            .expect("grant COM1 at root slot 5");

        // The privilege the grant confers, derived exactly as
        // `recompute_ioport_ranges` derives it.
        assert_eq!(
            space.ioport_ranges_for_root(root)[0],
            Some(COM1),
            "precondition: a live IoPort cap must grant its range"
        );

        let (removed_ioport, retained) = space
            .revoke_cap_in_slot(root, 5)
            .expect("CNODE_REVOKE of the IoPort cap");

        assert!(
            removed_ioport,
            "R1: a revoked IoPort grant must report `removed_ioport` — \
             without it SYS_CNODE_REVOKE never calls recompute_ioport_ranges \
             and the withdrawn grant survives in allowed_io_ranges"
        );
        // An IoPort cap names no registry object: nothing to reclaim.
        assert_eq!(retained, 0, "an IoPort cap is not a reclaimable object");

        assert!(
            space.test_slot_cap(root, 5).is_none(),
            "R1: the revoked capability must leave its slot"
        );
        assert_eq!(
            space.ioport_ranges_for_root(root),
            NO_RANGES,
            "R1: no port range may survive the revocation of its capability"
        );
        assert!(
            space.revoke_cap_in_slot(root, 5).is_err(),
            "R1: the authority removal is total — the CPtr no longer resolves"
        );
    }

    /// R2 — nested-anchor revocation (the F-CL-4 property), total over
    /// the subtree and scoped to it.
    ///
    /// CPtr layout: the root CNode is radix 6 with a zero-width guard, so
    /// the full path to `child[5]` — where `child` is addressed by root
    /// slot 3 — is `3 | (5 << 6)` = 323.
    ///
    /// Mutation criteria:
    ///  * a flat root-slot decode (the F-CL-4 defect) never reaches
    ///    `child[5]`: it either refuses CPtr 323 outright or resolves it
    ///    to root slot 3, so the delegated authority survives (first
    ///    assert) and/or the addressing CNode capability is destroyed
    ///    (fourth assert);
    ///  * a revoke that kills the edge but misses the sweep leaves the
    ///    anchor slot occupied and the descendants installed (first,
    ///    second and third asserts);
    ///  * a revoke that sweeps beyond the subtree takes the addressing
    ///    CNode capability, or the independent cap in another root, with
    ///    it (fourth and fifth asserts).
    #[test]
    fn nested_anchor_revoke_is_total_over_the_subtree_and_scoped_to_it() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let child = space.test_create_cnode(6).expect("child CNode");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, child),
            )
            .expect("root slot 3 addresses the child CNode");

        // The anchor: a delegated port grant inside the child CNode.
        space
            .test_insert_cap(child, 5, ioport_cap(COM1.0, COM1.1))
            .expect("anchor at child slot 5");
        let anchor = space.test_slot_cap(child, 5).expect("anchor cap");

        // Two derived descendants: one back at the top level, one still
        // inside the child — "every slot of the revoked subtree".
        const NESTED_CPTR: u64 = 3 | (5 << 6);
        install_derived(&mut space, &anchor, root, 10);
        install_derived(&mut space, &anchor, child, 7);

        // An independently installed grant on the same port span in a
        // second CSpace root: a fresh CDT root edge, NOT in the subtree.
        let other = new_root_cnode(&mut space);
        space
            .test_insert_cap(other, 1, ioport_cap(COM1.0, COM1.1))
            .expect("independent grant in the second root");

        assert_eq!(
            space.ioport_ranges_for_root(root)[0],
            Some(COM1),
            "precondition: the top-level descendant grants"
        );

        let (removed_ioport, _retained) = space
            .revoke_cap_in_slot(root, NESTED_CPTR)
            .expect("CNODE_REVOKE addressed by a full CPtr path");

        assert!(
            space.test_slot_cap(child, 5).is_none(),
            "R2: a nested-anchor revoke must remove the anchor slot INSIDE \
             the child CNode — a flat root-slot decode never reaches it and \
             the delegated authority survives"
        );
        assert!(
            space.test_slot_cap(root, 10).is_none(),
            "R2: a descendant in the caller's own root dies with the anchor"
        );
        assert!(
            space.test_slot_cap(child, 7).is_none(),
            "R2: a descendant that stayed inside the delegated CNode dies too"
        );
        assert!(
            space.test_slot_cap(root, 3).is_some(),
            "R2: the CNode capability that ADDRESSES the child is not in the \
             revoked subtree — revoking it is the wrong-capability hit"
        );
        assert_eq!(
            space.ioport_ranges_for_root(other)[0],
            Some(COM1),
            "R2: CNODE_REVOKE is subtree-scoped, never an object-global kill \
             — another root's independent grant must survive"
        );
        assert!(
            removed_ioport,
            "R2: the revoked subtree carried IoPort grants"
        );
        assert_eq!(
            space.ioport_ranges_for_root(root),
            NO_RANGES,
            "R2: the top-level derived grant is gone with the anchor"
        );
        assert!(
            space.test_slot_cap(root, 0).is_some(),
            "R2: the root self capability is untouched"
        );
    }

    // ── R3 — the DECLARED-WINDOW IOMEM retype gate ──────────────────
    //
    // Runtime evidence (lane 2 boot log, serial-l2.log:25553, baseline
    // 3ccab05b9): bootcheck's Phase 7 Part 4 declares
    // `[init] ERROR: unowned declared-window retype minted a cap!` — the
    // gauntlet's non-owner retype over the slot-20 reserved page
    // (`[CAP] Created MMIO/Reserved Untyped at slot 20 for phys
    // 0x800000`) MINTS instead of refusing.
    //
    // The host predicate (`CapabilitySpace::retype_into_slot`, IoMem
    // arm): every device in `claim_inventory_tree()` whose
    // `resources().mmio_windows()` overlaps the retype window must have
    // `ownership::owner_of(id) == Some((gen, pack_owner_root(caller)))`,
    // else `Err("IoMem retype over a declared device window requires
    // ownership")`. It is host-reachable: `retype_into_slot` is
    // pub(crate) and `CLAIM_TEST_DEVICE_TREE` is the cfg(test) seam.
    //
    // Existing host tests pin the gate on a SYNTHETIC record (dev0,
    // ns=1 id=0, `0xFE80_0000`, capabilities INTERRUPT): r24_4
    // `retype_iomem_over_declared_window_{rejected_for_non_owner,
    // allowed_for_owner}` and r24_6a. The boot's record is a DIFFERENT
    // shape — `author_declared_resources`'s reserved-page entry: ns=1,
    // id=2, `Generic(0x20)`, `DeviceCapabilities::from_bits(0)`, window
    // `(hints.reserved_page, 0x1000)`. R3 drives the production shape
    // and the boot's memory map, with the positive control in the same
    // test: the gate must DISCRIMINATE, not merely refuse.

    /// The reserved page the boot hands the SystemManager as slot-20
    /// MMIO (`[CAP] Created MMIO/Reserved Untyped at slot 20 for phys
    /// 0x800000`); the same log's usable-RAM ceiling is
    /// `[PMM init] region: 0x100000 - 0x800000`.
    const RESERVED_PAGE: u64 = 0x0080_0000;
    /// `DECLARED_RESERVED_PAGE_DEVICE_ID` in `platform::wiring`.
    const RESERVED_PAGE_DEVICE_ID: u64 = 2;
    /// The gauntlet's retype destination (its contract: slot 22; 40
    /// keeps this fixture clear of the claim's window at 10..).
    const RETYPE_DEST_SLOT: u64 = 40;

    /// Residue guard: claim/ownership records and the synthetic
    /// inventory are process-global — a later fixture must never observe
    /// them. Declared after the harness lock so it drops while the lock
    /// is still held, even on panic.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
        }
    }

    /// The reserved-page record exactly as `author_declared_resources`
    /// (kernel/src/platform/wiring.rs) authors it: `Generic(0x20)`, no
    /// capability bits, one 4 KiB window at `hints.reserved_page`.
    fn reserved_page_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                DeviceId::platform(DECLARED_DEVICE_NAMESPACE, RESERVED_PAGE_DEVICE_ID),
                DeviceType::Generic(0x20),
                DeviceCapabilities::from_bits(0),
                InterruptSource::LegacyIsaLine { line: 0 },
            )
            .try_with_mmio_window(RESERVED_PAGE, 0x1000)
            .expect("declared window"),
        )
        .expect("reserved-page record registers");
        Box::leak(Box::new(tree))
    }

    /// Boot-shaped fixture: usable RAM below the reserved page (so the
    /// retype window lies outside usable RAM and reaches the ownership
    /// gate), a SystemManager caller root, the reserved-page inventory
    /// installed, and a foreign untyped over the reserved page.
    fn reserved_page_space() -> (Box<CapabilitySpace>, u64, Capability, u64) {
        unsafe { crate::BOOT_INFO = None }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0x10_0000,
            size: 0x70_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe { crate::BOOT_INFO = Some(info) }

        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(reserved_page_tree());

        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("caller root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("caller handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("SystemManager profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("caller self cap");

        // The slot-20 foreign untyped over the declared page.
        let ut = space
            .alloc_untyped(UntypedMemory::new_foreign(
                PhysAddr::new(RESERVED_PAGE),
                12,
            ))
            .expect("alloc foreign untyped");
        space
            .test_insert_cap(
                root,
                30,
                Capability::for_object(CapType::Untyped, CapRights::ALL, ut),
            )
            .expect("slot-20 untyped cap");
        (space, root, caller_cap, ut.id)
    }

    /// R3 — the boot's own declared-window geometry: refusal AND the
    /// positive control in one test.
    ///
    /// Mutation criteria:
    ///  * the gate stops consulting the claim inventory, the record's
    ///    window stops reaching `resources().mmio_windows()`
    ///    (`try_with_mmio_window`), or the IoMem arm loses its
    ///    `owner_of` comparison → leg 1 MINTS: the exact fail-open the
    ///    boot log reports;
    ///  * the gate stops discriminating (a refusal that is not
    ///    ownership-driven) → leg 2 fails to mint after the owner claim;
    ///  * the refusal consumes the untyped → leg 2 has no watermark left
    ///    and fails.
    #[test]
    fn declared_window_iomem_retype_gates_on_ownership_with_positive_control() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap, ut) = reserved_page_space();
        let root_handle = crate::cnode_h(&space, root);

        // ── Leg 1: an UNOWNED declared window must never mint. ──────
        let unowned = space.retype_into_slot(
            root_handle,
            crate::untyped_h(&space, ut),
            CapRights::ALL,
            RETYPE_DEST_SLOT,
            CapType::IoMem,
            12,
            1,
            space.test_untyped_cap_edge(ut),
        );
        match unowned {
            Err(err) => assert!(
                err.contains("declared device window"),
                "R3: the refusal must be the ownership gate, not an \
                 incidental error; got: {err}"
            ),
            Ok(_) => panic!(
                "R3 FAIL-OPEN REPRODUCED: an unowned retype over the declared \
                 reserved page (ns=1 id={RESERVED_PAGE_DEVICE_ID}, \
                 Generic(0x20), phys {RESERVED_PAGE:#x}) MINTED slot \
                 {RETYPE_DEST_SLOT} — the same fail-open the boot reports as \
                 '[init] ERROR: unowned declared-window retype minted a cap!'"
            ),
        }
        assert!(
            space
                .test_slot_cap(root, RETYPE_DEST_SLOT as usize)
                .is_none(),
            "R3: a refused retype installs nothing"
        );

        // ── Leg 2: the positive control — the owner mints. ──────────
        // The claim is what makes the caller the OwningRoot; the SAME
        // retype must then succeed, which proves the gate discriminates
        // on ownership rather than refusing the window unconditionally.
        space
            .device_claim(
                &caller_cap,
                ((DECLARED_DEVICE_NAMESPACE as u64) << 56) | RESERVED_PAGE_DEVICE_ID,
                0,
                10,
                0,
                5,
            )
            .expect("claim the reserved page into the caller root");

        space
            .retype_into_slot(
                root_handle,
                crate::untyped_h(&space, ut),
                CapRights::ALL,
                RETYPE_DEST_SLOT,
                CapType::IoMem,
                12,
                1,
                space.test_untyped_cap_edge(ut),
            )
            .expect("R3: the OwningRoot must mint over its declared window");

        let minted = space
            .test_slot_cap(root, RETYPE_DEST_SLOT as usize)
            .expect("R3: the owner's retype installs the cap");
        assert_eq!(
            minted.cap_type,
            CapType::IoMem,
            "R3: the minted cap is the IoMem window the gate admitted"
        );
    }
}
