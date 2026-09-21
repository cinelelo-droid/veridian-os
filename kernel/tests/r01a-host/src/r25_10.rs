//! Phase 25.10 / R0.7 (GAP-25-13, P25-R4/R5): host pins for the Intel
//! VT-d attach/detach production path.
//!
//! The MMIO writers (`program_device_context`, `unprogram_device_context`,
//! `program_device_irte`, `unprogram_device_irte`) are hardware-gated and
//! never run on host — what is pinned here is everything reachable:
//!
//!   - **DID materialization**: `DmaDomainObject::bind_iommu_did` stamps
//!     the allocated VT-d domain id; `dma_domain_by_iommu_did` resolves
//!     it. The stamp is idempotent for the same DID, refuses a
//!     conflicting rebind, and — the detach-window guarantee — OUTLIVES
//!     the `attached_devices` record so a mid-detach fault still
//!     resolves a live DID→domain binding.
//!   - **Detach ordering** (source-pinned): `unprogram_device_context`
//!     runs CE-clear (`quarantine_device_context`) → IRTE drop
//!     (`unprogram_device_irte`) → `run_invalidate_plan` strictly before
//!     the manager re-keys the assignment (`set_blocked_domain`); the
//!     cap layer keeps `dma_detach_repoint_proven` strictly before
//!     `attached_devices.remove` and `clear_dma_attachment`.
//!   - **Attach ordering** (source-pinned): coverage/broker policy →
//!     §5.1 live IR gate (`attach_gate_program_irte`, 25.13b) →
//!     issuance → `attach_and_program_device` →
//!     bookkeeping (`bind_iommu_did` then `attached_devices.push`),
//!     with every post-gate failure unwinding the issuance AND the
//!     gate-programmed IRTE.
//!   - **Detach invalidation scope**: the covering unit's cached caps
//!     feed `InvalidatePlan::for_domain(Some(did))` — domain-scoped
//!     descriptors, named global fallbacks only.
//!   - **DID width**: `VtdUnitCaps::did_supported` gates the context
//!     program (source pin: the guard sits ahead of the volatile CE
//!     writes) — an ND-derived overflow DID is a typed refusal.
//!   - **Re-attach after detach**: issuance clears with an epoch bump
//!     (the re-minted token is distinct), the IR sid record drops with
//!     the IRTE (25.13b, F-11) and re-attach re-programs + re-records
//!     it, and the domain's stamped DID rebinds cleanly.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::space::CapabilitySpace;
    use crate::dma_domain::{DmaDomainError, DmaDomainObject};
    use crate::intel_caps::{VtdUnitCaps, probe};
    use crate::intel_invscope::{
        ContextScope, GlobalScopeReason, InvalidatePlan, IotlbScope,
    };
    use crate::platform::attributes::DeviceCapabilities;
    use crate::platform::broker::DeviceBroker;
    use crate::platform::device_tree::{
        AuthorityGrantClass, DeviceId, DeviceTree, DeviceType, IommuIrState, PlatformDevice,
    };
    use crate::platform::interrupt::{InterruptSource, PciBdf};
    use crate::source_pins::read_anchor;

    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    // ── fixtures (r25_9 / r06_iommu_b1 pattern) ─────────────────────────

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        crate::cap::cdt::CDT.lock().init(2048);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        let destination = space.test_create_cnode(5).expect("destination CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self capability");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::WRITE, destination),
            )
            .expect("destination CNode capability");
        (space, root)
    }

    const fn dest_cptr(slot: u64) -> u64 {
        2 | (slot << 6)
    }

    fn create_dma_domain(space: &mut CapabilitySpace, root: u64, dma_slot: usize) -> u64 {
        space
            .test_install_authority_cap(
                crate::cnode_h(space, root),
                2,
                4,
                AuthorityGrantClass::VmHosting,
            )
            .expect("authority install");
        space
            .dma_domain_create(crate::cnode_h(space, root), dest_cptr(4), 2, dma_slot)
            .expect("dma domain")
    }

    /// CAP as QEMU composes it: ND=6 (16-bit DID), MAMV=18, PSI=1, CM=0.
    const QEMU_CAP: u64 = 0x80D2_008C_222F_0606;
    const QEMU_ECAP: u64 = 0xF42;

    fn cap(nd: u8, sagaw: u8, mgaw: u8, psi: bool, cm: bool, mamv: u8) -> u64 {
        (nd as u64 & 0x7)
            | if cm { 1 << 7 } else { 0 }
            | ((sagaw as u64 & 0x1f) << 8)
            | (((mgaw as u64).max(1) - 1) << 16)
            | (0x22 << 24)
            | if psi { 1 << 39 } else { 0 }
            | ((mamv as u64 & 0x3f) << 48)
    }

    fn unit(nd: u8, psi: bool, cm: bool, mamv: u8) -> VtdUnitCaps {
        probe(cap(nd, 0b100, 48, psi, cm, mamv), QEMU_ECAP).expect("caps must probe")
    }

    fn broker_manifest_with(devices: &[DeviceId]) -> &'static DeviceTree<512> {
        let mut tree = DeviceTree::<512>::new();
        for &id in devices {
            tree.register_device(PlatformDevice::new(
                id,
                DeviceType::Generic(0),
                DeviceCapabilities::from_bits(0),
                match id {
                    DeviceId::Pci(bdf) => InterruptSource::PciMsi { bdf, message: 0 },
                    _ => InterruptSource::PciMsi {
                        bdf: PciBdf::new(0, 0, 0, 0).unwrap(),
                        message: 0,
                    },
                },
            ))
            .unwrap();
        }
        Box::leak(Box::new(tree))
    }

    /// Byte position of `needle` in `src`, for ordering assertions.
    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor missing: {needle:?}"))
    }

    // ── DID materialization + resolution roundtrip ──────────────────────

    #[test]
    fn did_stamp_resolves_and_outlives_attachment_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let domain_id = create_dma_domain(&mut space, root, 5);

        // The attach lane materializes the DID after
        // `program_device_context` succeeds.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .bind_iommu_did(0x2a)
            .unwrap();
        assert_eq!(space.dma_domain_by_iommu_did(0x2a), Some(domain_id));
        assert_eq!(space.dma_domain_by_iommu_did(0x2b), None);

        // Record a live attachment against the domain (the real broker
        // mint), then drop the record the way the detach arm does.
        let id = DeviceId::Pci(PciBdf::new(0, 0, 8, 1).unwrap());
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();
        let (token, domain_token) = {
            let domain = space.dma_domain_object(domain_id).unwrap();
            let token = broker
                .issue_dma_attachment(id, domain, domain.broker_token())
                .unwrap();
            (token, domain.broker_token())
        };
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .push(token)
            .map_err(|_| ())
            .expect("attachment record");

        // Detach bookkeeping order: record removed, issuance cleared —
        // and the DID stamp must STILL resolve so a fault landing inside
        // the invalidate window names a live domain.
        space
            .dma_domain_object_mut(domain_id)
            .unwrap()
            .attached_devices
            .remove(0);
        broker.clear_dma_attachment(id, domain_token).unwrap();
        assert_eq!(
            space.dma_domain_by_iommu_did(0x2a),
            Some(domain_id),
            "the DID stamp outlives the attachment record"
        );
        broker.release_provisioned(session);
    }

    #[test]
    fn bind_iommu_did_is_idempotent_and_refuses_conflicting_rebind() {
        let mut domain = DmaDomainObject::new(1).unwrap();
        domain.bind_iommu_did(7).unwrap();
        // Same-DID rebind (re-attach) is a no-op.
        domain.bind_iommu_did(7).unwrap();
        assert_eq!(domain.iommu_domain, Some(7));
        // A different DID is a typed refusal — the domain's hardware
        // identity can never silently migrate.
        assert!(matches!(
            domain.bind_iommu_did(9),
            Err(DmaDomainError::InvalidState(_))
        ));
        assert_eq!(domain.iommu_domain, Some(7));
    }

    // ── detach invalidation scope on the covering unit ──────────────────

    #[test]
    fn detach_plan_scopes_to_the_bound_did() {
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        // The detach leg flushes the stamped DID on the covering unit.
        let plan = InvalidatePlan::for_domain(Some(0x2a), &caps);
        assert_eq!(plan.context, ContextScope::Domain(0x2a));
        assert_eq!(
            plan.iotlb,
            IotlbScope::Domain {
                did: 0x2a,
                psi: None
            }
        );
    }

    #[test]
    fn detach_plan_falls_back_globally_only_for_named_reasons() {
        // CE already absent → quarantine yields no live DID → the detach
        // leg falls back to the record's domain.0 — still domain-scoped.
        // The only global plans are the named §5.5 fallbacks.
        let cm_unit = unit(6, true, true, 18);
        let plan = InvalidatePlan::for_domain(Some(7), &cm_unit);
        assert_eq!(
            plan.context,
            ContextScope::Global(GlobalScopeReason::CachingMode)
        );
        // No DID to scope (absent domain binding) → the NoDomain global.
        let caps = probe(QEMU_CAP, QEMU_ECAP).expect("qemu");
        assert_eq!(
            InvalidatePlan::for_domain(None, &caps).context,
            ContextScope::Global(GlobalScopeReason::NoDomain)
        );
    }

    // ── DID-width refusal ───────────────────────────────────────────────

    #[test]
    fn did_width_overflow_is_a_typed_refusal() {
        // ND=1 → 6-bit DID width → did 64 cannot be encoded.
        let narrow = unit(1, true, false, 9);
        assert!(!narrow.did_supported(64));
        assert!(narrow.did_supported(63));
        // The invalidation plan degrades to the named global fallback —
        // the program guard refuses instead (ProgramGuardFailed), pinned
        // below to sit ahead of the CE writes.
        assert_eq!(
            InvalidatePlan::for_domain(Some(64), &narrow).context,
            ContextScope::Global(GlobalScopeReason::DidWidthExceeded)
        );
    }

    #[test]
    fn program_guard_checks_did_width_before_any_ce_write() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let fn_start = pos(&src, "fn program_device_context");
        let tail = &src[fn_start..];
        let guard = pos(tail, "if !caps.did_supported(did)");
        let refused = guard + pos(&tail[guard..], "IommuError::ProgramGuardFailed");
        let write = pos(tail, "core::ptr::write_volatile(ce_base");
        assert!(
            guard < refused && refused < write,
            "DID-width refusal must precede the volatile CE writes"
        );
    }

    // ── detach ordering (source-pinned) ─────────────────────────────────

    #[test]
    fn unprogram_context_orders_clear_irte_invalidate() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        // Inside unprogram_device_context: quiesce (CE clear) → IRTE drop
        // → domain-scoped invalidate.
        let fn_start = pos(&src, "pub fn unprogram_device_context");
        let tail = &src[fn_start..];
        let clear = pos(tail, "quarantine_device_context");
        let irte = pos(tail, "unprogram_device_irte(manager");
        let flush = pos(tail, "run_invalidate_plan(");
        let scoped = pos(tail, "InvalidatePlan::for_domain(Some(");
        assert!(
            clear < irte && irte < flush && flush < scoped,
            "detach order must be CE-clear → IRTE drop → scoped invalidate"
        );
    }

    #[test]
    fn unprogram_irte_clears_present_first_and_drops_the_sid_record() {
        let src = read_anchor("kernel/src/iommu/intel_vtd.rs");
        let fn_start = pos(&src, "fn unprogram_device_irte");
        // Slice to the next pub fn so a later definition cannot satisfy
        // the anchors.
        let tail = &src[fn_start..];
        let end = pos(tail, "\n#[cfg(feature = \"iommu-program\")]\npub fn");
        let body = &tail[..end];
        // Present bit (lo) clears before the hi half — a torn IRTE must
        // never observe a bound entry without present.
        let lo = pos(body, "index as usize * 2), 0");
        let hi = pos(body, "index as usize * 2 + 1), 0");
        assert!(lo < hi, "IRTE lo (present) must clear before hi");
        // 25.13b (F-11): the sid record DROPS with the slot — a kept
        // record reads as a programmed claim for hardware that no longer
        // carries it. Re-attach re-programs + re-records via the gate leg.
        let forget = pos(body, "forget_sid(sid)");
        assert!(
            hi < forget,
            "the sid record drops after the slot clears"
        );
    }

    #[test]
    fn manager_rekey_is_last_in_detach() {
        let src = read_anchor("kernel/src/iommu/mod.rs");
        // 34.1: the detach sequence lives on `IommuManager::detach_and_deprogram`
        // — the shared tail `detach_and_deprogram_device` and
        // `release_held_binding` both call.
        let fn_start = pos(&src, "fn detach_and_deprogram(&mut self,");
        let tail = &src[fn_start..];
        let deprogram = pos(tail, "unprogram_device_context");
        let rekey = pos(tail, "set_blocked_domain");
        assert!(
            deprogram < rekey,
            "hardware de-program must precede the blocked-domain re-key"
        );
    }

    #[test]
    fn cap_detach_orders_hardware_before_bookkeeping() {
        let src = read_anchor("kernel/src/cap/space.rs");
        let fn_start = pos(&src, "pub(crate) fn dma_domain_detach_device");
        let tail = &src[fn_start..];
        let repoint = pos(tail, "dma_detach_repoint_proven(bdf, iommu_did)?");
        let remove = pos(tail, "attached_devices.remove(pos)");
        let clear = pos(tail, "clear_dma_attachment(device_id, domain_token)");
        assert!(
            repoint < remove && remove < clear,
            "detach must run hardware → record removal → issuance clear"
        );
    }

    // ── attach ordering (source-pinned) ─────────────────────────────────

    #[test]
    fn cap_attach_orders_gate_then_hardware_then_bookkeeping() {
        let src = read_anchor("kernel/src/cap/space.rs");
        let fn_start = pos(&src, "pub(crate) fn dma_domain_attach_device");
        let tail = &src[fn_start..];
        // coverage → broker policy → §5.1 live IR gate → issuance →
        // program_device_context → bookkeeping (25.13b, F-5: the gate
        // leg programs+records the IRTE on the unit's live `ir` state,
        // then runs the verdict — the frozen tree is never consulted).
        let policy = pos(tail, "broker.may_be_assigned(&input)");
        let ir_gate = pos(tail, "crate::iommu::attach_gate_program_irte(bdf)");
        let issuance = pos(tail, "issue_dma_attachment(device_id, domain, domain_token)");
        let program = pos(tail, "crate::iommu::attach_and_program_device(iommu_did, bdf)");
        let stamp = pos(tail, "domain.bind_iommu_did(iommu_did.0)");
        let record = pos(tail, "push(attachment_token)");
        assert!(
            policy < ir_gate && ir_gate < issuance && issuance < program,
            "attach gate order must be policy → live IR gate → issuance → program"
        );
        assert!(
            program < stamp && stamp < record,
            "the DID stamp and attachment record trail the hardware leg"
        );
        // Every post-issuance failure unwinds the minted token AND the
        // gate-programmed IRTE (a denied attach leaves no route behind).
        assert!(tail.contains("unwind_issuance(device_id, domain_token)"));
        assert!(tail.contains("crate::iommu::unprogram_irte_for_attach(irte_lease)"));
    }

    // ── re-attach after detach ──────────────────────────────────────────

    #[test]
    fn reattach_after_detach_reissues_with_bumped_epoch_and_same_did() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let id = DeviceId::Pci(PciBdf::new(0, 0, 9, 2).unwrap());
        let manifest = broker_manifest_with(&[id]);
        let mut broker = DeviceBroker::new(manifest);
        let session = broker.provision_device::<16>(id).unwrap();
        let domain = DmaDomainObject::new(1).unwrap();
        let domain_token = domain.broker_token();

        let first = broker
            .issue_dma_attachment(id, &domain, domain_token)
            .unwrap();
        broker.clear_dma_attachment(id, domain_token).unwrap();
        let second = broker
            .issue_dma_attachment(id, &domain, domain_token)
            .unwrap();
        // Epoch bump keeps a stale first token distinguishable forever.
        assert!(second.attachment_epoch().get() > first.attachment_epoch().get());
        assert_ne!(first, second);

        // The domain's stamped DID rebinds — the same DID is legal.
        let mut object = DmaDomainObject::new(2).unwrap();
        object.bind_iommu_did(4).unwrap();
        object.bind_iommu_did(4).unwrap(); // detach → re-attach on the same DID
        assert_eq!(object.iommu_domain, Some(4));

        broker.release_provisioned(session);
    }

    #[test]
    fn sid_record_drops_on_unprogram_and_reattach_reprograms() {
        // 25.13b (F-11): unprogram now drops `ir.sids` with the slot —
        // the §5.1 verdict refuses the cleared sid until a re-attach
        // re-programs it (program→record→verdict), so no stale
        // "programmed" claim survives.
        let sid: u16 = (0 << 8) | (9 << 3) | 2;
        let mut state = IommuIrState::enabled(&[sid]).unwrap();
        assert!(state.attach_verdict(sid).is_ok());
        // Simulated detach: the record drops with the slot.
        state.forget_sid(sid);
        assert!(!state.sid_programmed(sid));
        assert!(state.attach_verdict(sid).is_err());
        // Simulated re-attach: program→record restores the pass.
        state.note_sid(sid).unwrap();
        assert!(state.attach_verdict(sid).is_ok());
    }
}
