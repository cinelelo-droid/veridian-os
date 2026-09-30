//! Phase 26 J — revoked→re-claimed IRQ lifecycle pins (the
//! `gen2 irq_ack arm` defect lane).
//!
//! The defect surfaced in the `--with-registry` TCG run as
//! `SYS_IRQ_ACK: IRQ 11 is not bound` at the gen-2 stage: the
//! tcg_driver fixture assumed a `BOUND_INTERRUPTS` entry survives
//! claim-generation turnover ("the bound object is ours, not a claim
//! cap — no re-bind is needed or legal"). That was pre-24.8b truth.
//! 24.8b/F-2 keyed every binding to the claim it was minted under and
//! swept the dead claim's lines out of `kill_claim_edges` — so after
//! anchor-revoke the line is back in circulation and the gen-2 stage
//! MUST re-bind through the fresh Interrupt singleton before
//! re-arming. The notification object survives (it is the driver's
//! own); the claim-keyed binding does not.
//!
//! These pins drive the REAL `device_claim`/`revoke_cap_in_slot`
//! paths (r24_5c fixture shape — dev0 mirrors the TCG test device's
//! MMIO + ISA-11 declaration):
//!
//! * the gen-1 binding is evicted by the claim sweep itself (not by
//!   test-side cleanup), and a gen-1 cap can never arm the line again
//!   — neither on the swept entry nor on a kept one (dead edge +
//!   stale claim key both fail `irq_ack_allowed`);
//! * a gen-2 re-claim mints a fresh Interrupt singleton whose binding
//!   key is the new generation, the re-bound line acks under gen-2
//!   ownership, and a second revoke sweeps the gen-2 binding too;
//! * a source pin keeps the fixture honest: the gen-2 stage re-binds
//!   (`interrupt_bind`) before it re-arms (`irq_ack`).

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, RootCspaceProfile, CLAIM_TEST_DEVICE_TREE};
    use crate::mm::pmm::PMM;
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::device_tree::{
        DeviceId, DeviceTree, DeviceType, PlatformDevice, DECLARED_DEVICE_NAMESPACE,
    };
    use crate::platform::interrupt::InterruptSource;
    use crate::platform::ownership;
    use crate::source_pins::read_anchor;
    use crate::syscall::{irq_ack_allowed, BoundInterrupt, BOUND_INTERRUPTS};

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    /// dev0 mirrors the TCG test device: one MMIO window + one ISA
    /// line, no DMA scope — the claim window is
    /// `[IoMem@0, Interrupt@1, VirtioDevice@2]`.
    const DEV0_MMIO_PHYS: u64 = 0xFE80_0000;
    const DEV0_IRQ: u16 = 11;
    const IRQ_BADGE: u64 = 0x246B;

    /// Window layout inside the target root (claim `base_slot = 0`).
    const IRQ_CAP_SLOT: usize = 1;
    /// Driver-local slots: the bound notification and the driver's
    /// self cap sit outside the claim window, like the fixture's
    /// IRQ_NOTIF_SLOT.
    const NOTIF_SLOT: usize = 8;
    const ANCHOR_SLOT: u64 = 5;
    const GEN2_ANCHOR_SLOT: u64 = 6;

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

    fn authored_tree() -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        tree.register_device(
            PlatformDevice::new(
                device0(),
                DeviceType::Generic(0x10),
                DeviceCapabilities::from_bits(DeviceCapabilities::INTERRUPT),
                InterruptSource::LegacyIsaLine { line: DEV0_IRQ },
            )
            .try_with_mmio_window(DEV0_MMIO_PHYS, 0x1000)
            .expect("mmio window")
            .try_with_irq_source(InterruptSource::LegacyIsaLine { line: DEV0_IRQ })
            .expect("irq source"),
        )
        .expect("dev0 registers");
        Box::leak(Box::new(tree))
    }

    /// Claim-installed bindings, ownership records, the test
    /// inventory, the bound-IRQ registry, and any deferred domain
    /// reclaim are residue no later test may observe.
    /// Declared after the harness lock so it drops while the lock
    /// is still held, even on panic.
    struct ClaimTablesCleanup;
    impl Drop for ClaimTablesCleanup {
        fn drop(&mut self) {
            ownership::reset_ownership();
            *CLAIM_TEST_DEVICE_TREE.lock() = None;
            *BOUND_INTERRUPTS.lock() = [const { None }; 16];
            CapabilitySpace::test_clear_pending_reclaim();
        }
    }

    fn packed(ns: u64, id: u64) -> u64 {
        (ns << 56) | id
    }

    fn device0() -> DeviceId {
        DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 0)
    }

    /// SystemManager caller root (self cap at slot 0), reset claim
    /// tables, authored inventory, empty bound-IRQ registry, clear
    /// reclaim queue.
    fn fresh_space() -> (Box<CapabilitySpace>, u64, Capability) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        CapabilitySpace::test_clear_pending_reclaim();
        *CLAIM_TEST_DEVICE_TREE.lock() = Some(authored_tree());
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let root_handle = space
            .test_handle_for(CapType::CNode, root)
            .expect("root handle");
        space
            .register_root_profile(root_handle, RootCspaceProfile::SystemManager)
            .expect("profile registers");
        let caller_cap = Capability::for_object(CapType::CNode, CapRights::ALL, root_handle);
        space
            .test_insert_cap(root, 0, caller_cap.clone())
            .expect("root self cap");
        (space, root, caller_cap)
    }

    /// A Minimal-profile driver-domain root reachable from
    /// `caller_root` at `cptr`.
    fn add_root(
        space: &mut CapabilitySpace,
        caller_root: u64,
        cptr: usize,
    ) -> (u64, u64, crate::cap::capability::ObjectHandle) {
        let target = space.test_create_cnode(6).expect("target CNode");
        let target_handle = space
            .test_handle_for(CapType::CNode, target)
            .expect("target handle");
        space
            .register_root_profile(target_handle, RootCspaceProfile::Minimal)
            .expect("target profile registers");
        space
            .test_insert_cap(
                caller_root,
                cptr,
                Capability::for_object(CapType::CNode, CapRights::ALL, target_handle),
            )
            .expect("target CNode cap in caller root");
        (target, cptr as u64, target_handle)
    }

    fn claim_dev0(
        space: &mut CapabilitySpace,
        caller_cap: &Capability,
        cptr: u64,
        anchor_slot: u64,
    ) -> u32 {
        space
            .device_claim(caller_cap, packed(1, 0), cptr, 0, 0, anchor_slot)
            .expect("claim dev0")
    }

    /// Mirror of the SYS_INTERRUPT_BIND arm: record the line under the
    /// claim key the presented Interrupt cap's binding carries
    /// (`ownership::binding_of` — the arm's exact source), retaining
    /// the driver's own live Notification cap.
    fn bind_line(
        space: &CapabilitySpace,
        target: u64,
        notif: &Capability,
    ) -> BoundInterrupt {
        let irq_cap = space
            .test_slot_cap(target, IRQ_CAP_SLOT)
            .expect("delivered Interrupt singleton");
        let claim = ownership::binding_of(irq_cap.cdt_node, irq_cap.cdt_gen);
        let bound = BoundInterrupt {
            irq: DEV0_IRQ,
            notification: notif.clone(),
            badge: IRQ_BADGE,
            claim,
                msi: None,
                handler: None,
        };
        let mut registry = BOUND_INTERRUPTS.lock();
        let slot = registry
            .iter_mut()
            .find(|slot| slot.is_none())
            .expect("registry slot");
        *slot = Some(bound.clone());
        bound
    }

    fn registry_has(irq: u16) -> bool {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .any(|bound| bound.irq == irq)
    }

    fn registry_get(irq: u16) -> Option<BoundInterrupt> {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .find(|bound| bound.irq == irq)
            .cloned()
    }

    /// The fixture's failing transition, end to end: gen-1 claim →
    /// bind → anchor revoke must evict the line through the claim
    /// sweep itself, and a gen-2 re-claim re-binds it under the new
    /// generation — the gen-2 ack then satisfies `irq_ack_allowed`
    /// while the stale gen-1 cap never can.
    #[test]
    fn r26_j_revoked_claim_line_dies_and_gen2_reclaim_rebinds() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let gen1 = claim_dev0(&mut space, &caller_cap, cptr, ANCHOR_SLOT);

        // Driver-local notification + the delivered gen-1 Interrupt
        // singleton — the fixture's bind pair.
        space
            .test_create_notification(target, NOTIF_SLOT)
            .expect("notification");
        let notif = space.test_slot_cap(target, NOTIF_SLOT).expect("notif cap");
        let irq_cap_gen1 = space
            .test_slot_cap(target, IRQ_CAP_SLOT)
            .expect("gen-1 Interrupt cap");

        let gen1_bound = bind_line(&space, target, &notif);
        assert_eq!(
            gen1_bound.claim,
            Some((device0(), gen1)),
            "BIND records the claim key the Interrupt cap carries"
        );
        assert!(
            irq_ack_allowed(&gen1_bound, &irq_cap_gen1),
            "precondition: the gen-1 cap arms its own generation's line"
        );

        // Anchor revoke — the sweep must evict the claim's bound line
        // itself (24.8b/F-2 → kill_claim_edges →
        // unbind_irq_lines_for_claim). This is the eviction the doomed
        // fixture never observed because it predates the lifecycle.
        space
            .revoke_cap_in_slot(root, ANCHOR_SLOT)
            .expect("anchor revoke");
        assert!(
            !registry_has(DEV0_IRQ),
            "claim death unbinds its lines — the registry no longer holds IRQ {DEV0_IRQ}"
        );
        assert_eq!(
            ownership::claim_state(&device0()),
            None,
            "cap-death + vacuous containment → released (re-claimable)"
        );

        // Gen-1 behaviour is NOT weakened: even if a stale entry had
        // survived the sweep, the dead-edge/stale-claim key can never
        // arm the line again.
        let stale_entry = BoundInterrupt {
            irq: DEV0_IRQ,
            notification: notif.clone(),
            badge: IRQ_BADGE,
            claim: Some((device0(), gen1)),
            msi: None,
            handler: None,
        };
        assert!(
            !irq_ack_allowed(&stale_entry, &irq_cap_gen1),
            "the gen-1 cap's dead edge can never ack again"
        );

        // Re-claim: a fresh generation mints the window again —
        // Interrupt singleton at the same slot, keyed to gen2.
        let gen2 = claim_dev0(&mut space, &caller_cap, cptr, GEN2_ANCHOR_SLOT);
        assert!(gen2 != gen1, "re-claim mints a fresh generation");
        let irq_cap_gen2 = space
            .test_slot_cap(target, IRQ_CAP_SLOT)
            .expect("gen-2 Interrupt cap re-minted at the same window slot");
        assert!(
            irq_cap_gen2.cdt_node != irq_cap_gen1.cdt_node
                || irq_cap_gen2.cdt_gen != irq_cap_gen1.cdt_gen,
            "the gen-2 cap is a fresh CDT edge, not the dead one"
        );

        // The gen-2 stage re-binds: same notification object (ours —
        // it survived), fresh claim key from the new Interrupt cap.
        let gen2_bound = bind_line(&space, target, &notif);
        assert_eq!(gen2_bound.claim, Some((device0(), gen2)));

        // Gen-2 ownership: the fresh cap arms the line...
        assert!(
            irq_ack_allowed(&gen2_bound, &irq_cap_gen2),
            "re-bound line acks under gen-2 ownership"
        );
        // ...the swept gen-1 cap can never arm it (dead edge AND
        // stale claim key)...
        assert!(
            !irq_ack_allowed(&gen2_bound, &irq_cap_gen1),
            "gen-1 cap stays dead across the turnover"
        );
        // ...and a stale gen-1 binding, had it survived, would reject
        // the gen-2 cap too — generation-exactness cuts both ways.
        assert!(
            !irq_ack_allowed(&stale_entry, &irq_cap_gen2),
            "a stale binding cannot be armed by the next generation"
        );

        // Second revoke: the re-bound line dies with ITS claim — the
        // lifecycle is per-generation, not per-device.
        space
            .revoke_cap_in_slot(root, GEN2_ANCHOR_SLOT)
            .expect("gen-2 anchor revoke");
        assert!(
            !registry_has(DEV0_IRQ),
            "the gen-2 binding is swept with the gen-2 claim"
        );
        assert!(
            !irq_ack_allowed(&gen2_bound, &irq_cap_gen2),
            "the gen-2 cap is dead after the second revoke"
        );
    }

    /// The defect's exact shape: a binding whose claim died is gone
    /// from the registry, so ACK finds "not bound" — and the line
    /// stays unbound until a live generation binds it again. A
    /// different device's claim never reaches this line.
    #[test]
    fn r26_j_no_binding_survives_without_a_live_claim() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _cleanup = ClaimTablesCleanup;
        let (mut space, root, caller_cap) = fresh_space();
        let (target, cptr, _th) = add_root(&mut space, root, 10);
        let gen1 = claim_dev0(&mut space, &caller_cap, cptr, ANCHOR_SLOT);
        space
            .test_create_notification(target, NOTIF_SLOT)
            .expect("notification");
        let notif = space.test_slot_cap(target, NOTIF_SLOT).expect("notif cap");
        let gen1_bound = bind_line(&space, target, &notif);

        space
            .revoke_cap_in_slot(root, ANCHOR_SLOT)
            .expect("anchor revoke");

        // The registry lookup the ACK arm runs: `find(b.irq == 11)`
        // — the failure the fixture hit verbatim.
        assert!(
            registry_get(DEV0_IRQ).is_none(),
            "ACK's registry view: IRQ {DEV0_IRQ} is not bound"
        );
        // A foreign claim key never matches — the sweep only names
        // the dead generation.
        let foreign = BoundInterrupt {
            irq: DEV0_IRQ,
            notification: notif.clone(),
            badge: IRQ_BADGE,
            claim: Some((DeviceId::platform(DECLARED_DEVICE_NAMESPACE, 9), 1)),
            msi: None,
            handler: None,
        };
        let gen2 = claim_dev0(&mut space, &caller_cap, cptr, GEN2_ANCHOR_SLOT);
        let irq_cap_gen2 = space
            .test_slot_cap(target, IRQ_CAP_SLOT)
            .expect("gen-2 Interrupt cap");
        assert!(!irq_ack_allowed(&foreign, &irq_cap_gen2));
        assert!(!irq_ack_allowed(&gen1_bound, &irq_cap_gen2));
        assert_eq!(
            ownership::binding_of(irq_cap_gen2.cdt_node, irq_cap_gen2.cdt_gen),
            Some((device0(), gen2)),
            "the fresh cap's binding key is the new generation"
        );
    }

    /// Source pin — the fixture's gen-2 stage must re-bind the line
    /// before re-arming it. Keeps the contract honest: if the driver
    /// ever drops the re-bind (or an earlier one stops landing before
    /// `irq_ack`), this fails where the TCG log can only stall.
    #[test]
    fn r26_j_tcg_driver_gen2_rebinds_before_ack() {
        let src = read_anchor("tcg_driver/src/main.rs");
        let reclaim = src
            .find("re-claim gen=")
            .expect("gen-2 stage follows the re-claim marker");
        let tail = &src[reclaim..];
        let bind = tail
            .find("interrupt_bind(IRQ_SLOT, IRQ_NOTIF_SLOT, IRQ_BADGE)")
            .expect("gen-2 stage re-binds IRQ 11 through the fresh cap");
        let ack = tail
            .find("irq_ack(IRQ_SLOT)")
            .expect("gen-2 stage still re-arms the line");
        assert!(
            bind < ack,
            "the gen-2 interrupt_bind must precede the gen-2 irq_ack"
        );
        // The dead-contract comment that licensed the defect is gone:
        // a claim-keyed binding never survives its claim's revoke.
        assert!(
            !tail.contains("no re-bind is needed or legal"),
            "the stale 'no re-bind' claim must not return"
        );
    }
}
