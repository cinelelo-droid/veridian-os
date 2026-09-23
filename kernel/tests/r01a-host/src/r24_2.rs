//! Phase 24.2 — `Authority` cap-type structural pins (R0.8 §6 /
//! R0_E1 §4 row 18).
//!
//! These are REAL behavioral tests over the production `CapabilitySpace`
//! (path-included into this harness) — not source pins. They prove the
//! ratified Authority properties at the gates that enforce them:
//!
//! - non-retypeable: `SYS_RETYPE` cannot produce type 18 —
//!   `parse_cap_type` does not decode it (abi_gates source pin) AND
//!   `validate_retype_request` falls through to the unsupported-type
//!   arm (exercised here directly).
//! - non-delegable: COPY/MINT reject via `resolve_source_grantable`,
//!   MOVE rejects unconditionally, IPC deposit rejects pre-commit.
//! - fixed R|W: the `insert_cap_slot` funnel rejects any wider stamp.
//! - non-registry: `object_gen == GEN_NONE`, no registry slot named.
//!
//! Mutation criteria: removing any single check fails the matching test
//! with the OTHER check's error text (e.g. dropping the Authority arm in
//! `resolve_source_grantable` yields "missing GRANT right" instead).
//!
//! NOTE: the claim op that ISSUES Authority caps is Phase 24.3 — tests
//! insert them through the test funnel (which is the same
//! `insert_cap_slot` the claim path uses).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, GEN_NONE};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::pmm::PMM;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// Grant class payload for `object_ref` — VM_HOSTING (contract §6).
    const VM_HOSTING: u64 = 1;

    fn setup_usable_ram() {
        unsafe {
            crate::BOOT_INFO = None;
        }
        let info = Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        });
        let info: &'static mut crate::BootInfo = Box::leak(info);
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xA0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Single-root layout: root CNode (radix 6) + self-cap at slot 0.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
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

    /// Insert an `Authority` cap carrying the fixed `R|W` issuance mask.
    fn install_authority(space: &mut CapabilitySpace, root: u64, slot: usize) {
        space
            .test_insert_cap(
                root,
                slot,
                Capability::new(CapType::Authority, CapRights::RW, VM_HOSTING),
            )
            .expect("Authority cap with fixed R|W must insert");
    }

    /// The funnel admits exactly R|W — the contract's fixed issuance mask.
    #[test]
    fn authority_inserts_with_fixed_rw_rights() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_authority(&mut space, root, 1);
        let cap = space.test_slot_cap(root, 1).expect("authority cap");
        assert_eq!(cap.cap_type, CapType::Authority);
        assert_eq!(cap.object_ref, VM_HOSTING);
        // Non-registry type: no object generation is ever stamped.
        assert_eq!(cap.object_gen, GEN_NONE);
    }

    /// The funnel fails closed on ANY wider stamp — GRANT on an
    /// Authority cap is a forgery, not a rights negotiation.
    #[test]
    fn authority_rejects_rights_beyond_fixed_rw() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        for illegal in [
            CapRights::RW | CapRights::GRANT,
            CapRights::RW | CapRights::EXECUTE,
            CapRights::RW | CapRights::REVOKE,
            CapRights::ALL,
        ] {
            let result = space.test_insert_cap(
                root,
                1,
                Capability::new(CapType::Authority, illegal, VM_HOSTING),
            );
            assert_eq!(
                result,
                Err("Authority capability rights exceed the fixed R|W mask"),
                "rights {illegal:?} must be rejected at the insert funnel"
            );
        }
    }

    /// COPY and MINT both funnel through `resolve_source_grantable` —
    /// the unconditional type check fires before the GRANT check, so the
    /// Authority-specific error text is what proves the gate (a bare
    /// missing-GRANT rejection would mean the type check is absent).
    #[test]
    fn authority_copy_and_mint_are_unconditionally_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_authority(&mut space, root, 1);

        let copy = space.copy_cap_to_cnode_slot(root, 1, 0, 2);
        assert_eq!(copy, Err("Authority capabilities are not delegable"));

        let mint = space.mint_cap_to_cnode_slot(root, 1, 0, 2, CapRights::RW, 0);
        assert_eq!(mint, Err("Authority capabilities are not delegable"));

        assert!(space.test_slot_cap(root, 2).is_none(), "no child may exist");
    }

    /// MOVE does not consult GRANT — the type check is explicit there.
    #[test]
    fn authority_move_is_unconditionally_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_authority(&mut space, root, 1);

        let moved = space.move_cap_between_slots(root, 1, 0, 2);
        assert_eq!(moved, Err("Authority capabilities are not delegable"));
        // The source cap must still be in place — rejection is pre-move.
        assert_eq!(
            space.test_slot_cap(root, 1).map(|c| c.cap_type),
            Some(CapType::Authority)
        );
    }

    /// IPC deposit (the F-23-01 channel): an Authority in the transfer
    /// set is rejected inside the pre-commit validation loop — before
    /// the GRANT check, so the typed message proves the gate.
    #[test]
    fn authority_ipc_deposit_is_unconditionally_rejected() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_authority(&mut space, root, 1);
        let authority = space.test_slot_cap(root, 1).expect("authority cap");
        let receiver = space.test_create_cnode(4).expect("receiver cnode");
        let receiver_root = space
            .test_handle_for(CapType::CNode, receiver)
            .expect("receiver handle");

        let result = space.deposit_ipc_caps_transactional(
            receiver_root,
            &[Some(authority), None, None],
            1,
            false,
        );
        assert_eq!(
            result,
            Err("Authority capabilities are not transferable over IPC")
        );
    }

    /// The claim-installed Authority is generation-exact through its CDT
    /// edge, not a registry slot — revoke the slot and the cap is gone.
    /// (The claim-generation binding itself is the 24.3 install path's
    /// job; here we pin that Authority rides the existing CDT machinery.)
    #[test]
    fn authority_revocation_uses_the_cdt_edge() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        install_authority(&mut space, root, 1);
        let cap = space.test_slot_cap(root, 1).expect("authority cap");
        assert_ne!(
            cap.cdt_node,
            crate::cap::capability::CDT_NODE_NONE,
            "an installed Authority cap must carry a CDT node"
        );
        space
            .revoke_cap_in_slot(root, 1)
            .expect("revoke authority slot");
        assert!(space.test_slot_cap(root, 1).is_none());
    }

    /// `Capability::mint` itself rejects Authority unconditionally — even
    /// a hypothetical full-rights cap object can never derive a child.
    #[test]
    fn authority_mint_helper_rejects_unconditionally() {
        let cap = Capability::new(CapType::Authority, CapRights::RW, VM_HOSTING);
        assert!(cap.mint(CapRights::RW, 0).is_none());
        assert!(cap.mint(CapRights::READ, 0).is_none());
    }

    /// `SYS_RETYPE` can never produce an `Authority` — the validator's
    /// catch-all arm is the fail-closed enforcement (the raw type-18
    /// decode rejection in `parse_cap_type` is the abi_gates pin).
    #[test]
    fn authority_is_not_retypeable() {
        let result = CapabilitySpace::validate_retype_request(CapType::Authority, 6, 1);
        assert_eq!(result, Err("object type not supported by SYS_RETYPE"));
    }
}
