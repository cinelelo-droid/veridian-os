//! Phase 34.6 — the 34-rev corrective (p34/6-corrective).
//!
//! M-34-1 (sever-by-refusal): the post-gate unwind used to drop the
//! sid's IRTE whenever `sid_programmed`, with no provenance check — on a
//! refused release of a live boot-held binding (the `UnsafeToEnable`
//! arm) it destroyed the device's MSI route while the DMA binding stayed
//! live, contradicting the byte-identical refusal invariant. The fix
//! threads a `GateIrteLease` — captured BEFORE `program_device_irte`'s
//! `note_sid` would erase the distinction — from
//! `attach_gate_program_irte` into `unprogram_irte_for_attach`: a slot
//! that pre-dated the gate is preserved (same sid ⇒ identical encoded
//! slot ⇒ preserve = restore), a gate-created slot is still torn down.
//!
//! m-34-1: the released-then-failed park arm un-stamps the handoff
//! entry's `iommu_domain` (`clear_iommu_domain_for_bdf`, gated on
//! `released_held`) — parked = denied to `dma_map_and_record`'s
//! `Some`-check. m-34-2: `create_authorized_domain` reclaims the orphan
//! `GuestCandidate` record a post-open refusal leaves, keyed on the
//! domain token (the retired attachment token is dead — rebind).
//! n-34-3: a mid-sequence release refusal journals
//! `[P34-RELEASE-FAIL]` — a name chosen to stay outside the runner's
//! `grep -cF '[P34-RELEASE]'` count. n-34-4: `unwind_issuance`'s
//! `let _ =` now carries the token-equality invariant as a comment.
//!
//! The gate/unwind pair is `#[cfg(feature = "iommu-program")]` — its
//! hardware legs do not compile on host — so the pins split per the
//! phase convention: the lease's capture semantics, the refused-release
//! record outcome, the orphan reclaim, and the handoff unstamp run live
//! on the real `IommuIrState`/`IommuManager`/`VIRTIO_DEVICES` surfaces;
//! the program-only sequencing is pinned on source (`read_anchor`).

#[cfg(test)]
mod tests {
    use crate::iommu::intel_encoding;
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, GateIrteLease, Hpa,
        IommuBackendKind, IommuError, IommuManager, IommuUnit, Iova, MAX_AUTHORITY_RANGES,
    };
    use crate::pci::device::Bdf;
    use crate::platform::broker::authority::{
        DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
        DmaDomainAuthority, DmaDomainGeneration, DmaDomainId as AuthorityDomainId, DmaDomainToken,
        MemoryDomainId,
    };
    use crate::platform::device_tree::IommuIrState;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{
        clear_iommu_domain_for_bdf, register_device, reset_devices, with_entry, VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_MOD: &str = "kernel/src/syscall/mod.rs";

    /// The PHASE4 boot-held domain — capless (the 34.2 convention).
    const CAPLESS: u16 = 2;

    fn bdf(device: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device,
            function: 0,
        }
    }

    fn pos(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("anchor {needle:?} not found"))
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// A `MAX_AUTHORITY_RANGES`-sized authority bound to `domain_id`'s
    /// domain token via attachment `attachment_id` (fresh issuance).
    fn authority(domain_id: u64, attachment_id: u64) -> DmaDomainAuthority<MAX_AUTHORITY_RANGES> {
        let token = DmaDomainToken::new(
            AuthorityDomainId::new(domain_id).expect("domain id"),
            DmaDomainGeneration::initial(),
        );
        let attachment_gen = DeviceAttachmentGeneration::initial();
        let attachment = DeviceAttachmentToken::new(
            DeviceAttachmentId::new(attachment_id).expect("attachment id"),
            attachment_gen,
            attachment_gen,
            token,
            DeviceIdentity::new(1, attachment_id).expect("device identity"),
        );
        DmaDomainAuthority::new_for_test(
            MemoryDomainId::allocate().expect("memory domain"),
            token,
            attachment,
        )
        .expect("authority binds")
    }

    /// PHASE4's provisioned posture: an Intel-VTd covering unit
    /// (`include_all` claims `target`) with IR enabled and `target`'s
    /// sid already noted — the boot's `note_sid` provisioning — over a
    /// held binding whose non-empty `mappings` arm the liveness gate's
    /// `UnsafeToEnable` arm.
    fn provisioned_held_binding(target: Bdf) -> IommuManager {
        let mut manager = IommuManager::new();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, true);
        let sid = intel_encoding::vtd_source_id(target.bus, target.device, target.function);
        unit.ir = IommuIrState::enabled(&[sid]).expect("ir enabled");
        manager.units.push(unit).expect("unit slot");
        manager
            .domains
            .push(DmaDomain::new(
                DmaDomainId(CAPLESS),
                DmaDomainState::GuestCandidate,
                None,
            ))
            .expect("domain slot");
        manager
            .attach_device(DmaDomainId(CAPLESS), target)
            .expect("boot attach");
        manager
            .domains
            .iter_mut()
            .find(|d| d.id == DmaDomainId(CAPLESS))
            .expect("capless domain")
            .mappings
            .push(DmaMapping {
                iova: Iova(0x4000_0000),
                hpa: Hpa(0x0810_0000),
                len: 0x1000,
                perms: DmaPerms {
                    read: true,
                    write: false,
                },
            })
            .expect("mapping slot");
        manager
    }

    fn record_state(manager: &IommuManager, bdf: Bdf) -> (DmaDomainId, DmaDomainState) {
        let record = manager
            .assignments
            .iter()
            .find(|a| a.bdf == bdf)
            .expect("assignment record");
        let state = manager
            .domains
            .iter()
            .find(|d| d.id == record.domain)
            .expect("assigned domain")
            .state;
        (record.domain, state)
    }

    // ── M-34-1: the lease + the preserved-slot refusal ───────────

    /// `GateIrteLease::capture` reads `sid_programmed` at gate entry:
    /// true only when the sid's slot already carried a claim (the
    /// boot-provisioned posture); false on an IR-enabled unit where the
    /// gate itself would create the slot (the tear-down leg's
    /// precondition) and when a *different* sid is provisioned.
    #[test]
    fn lease_capture_marks_a_preexisting_slot_and_only_that() {
        let target = bdf(3);
        let sid = intel_encoding::vtd_source_id(0, 3, 0);

        let provisioned = IommuIrState::enabled(&[sid]).expect("ir enabled");
        let lease = GateIrteLease::capture(&provisioned, target);
        assert!(
            lease.slot_preexisted(),
            "boot-provisioned slot must read pre-existing"
        );
        assert_eq!(lease.bdf(), target);

        let unprovisioned = IommuIrState::enabled(&[]).expect("ir enabled empty");
        assert!(
            !GateIrteLease::capture(&unprovisioned, target).slot_preexisted(),
            "a gate-created slot must read non-pre-existing — the unwind tears it down"
        );

        let other_sid = intel_encoding::vtd_source_id(0, 9, 0);
        let other = IommuIrState::enabled(&[other_sid]).expect("other sid provisioned");
        assert!(
            !GateIrteLease::capture(&other, target).slot_preexisted(),
            "a different sid's slot grants no provenance to this bdf"
        );
    }

    /// THE M-34-1 record-level pin: a refused release on a live
    /// boot-held binding leaves `sid_programmed` true (the IRTE survives
    /// — the record-level face of "MSI route intact") AND the assignment
    /// record byte-identical. "Refused clean" — not "refused with the
    /// IRTE destroyed".
    #[test]
    fn refused_release_on_held_binding_leaves_irte_record_intact() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let target = bdf(7);
        let sid = intel_encoding::vtd_source_id(0, 7, 0);
        let mut manager = provisioned_held_binding(target);

        // Single covering unit (`include_all`) — its `ir` record is the
        // PHASE4 provisioned posture the gate reads.
        assert!(manager.units[0].ir.sid_programmed(sid));

        let live_did = manager.assignment_domain(target).expect("live assignment");
        assert_eq!(
            manager.release_held_binding(target, live_did),
            Err(IommuError::UnsafeToEnable),
            "live binding refuses the release"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "refusal leaves the assignment record byte-identical"
        );
        assert!(
            manager.units[0].ir.sid_programmed(sid),
            "M-34-1: refused release on a held binding leaves the sid programmed"
        );
    }

    /// The program-only sequencing, pinned on source: inside the gate
    /// the lease is captured BEFORE `program_device_irte` (whose
    /// `note_sid` would erase the distinction), and the internal refusal
    /// arm tears down only when `!lease.slot_preexisted()`. Inside the
    /// unwind the pre-existing-slot early return precedes the teardown
    /// call and carries the "refused clean" journal marker.
    #[test]
    fn gate_and_unwind_carry_the_lease_provenance() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        let gate_start = pos(&flat_src, "fnattach_gate_program_irte(");
        let gate_tail = &flat_src[gate_start..];
        let capture = pos(
            gate_tail,
            "GateIrteLease::capture(&manager.units[unit_index].ir,bdf)",
        );
        let program = pos(
            gate_tail,
            "intel_vtd::program_device_irte(&mutmanager,bdf)?",
        );
        let guarded = pos(gate_tail, "if!lease.slot_preexisted(){");
        let teardown = pos(gate_tail, "ifletErr(err)=intel_vtd::unprogram_device_irte") /* Re-aim (merge-corr-w25-io-irte): let_= discard -> ifletErr(err)= residue-logged teardown */;
        assert!(
            capture < program && program < guarded && guarded < teardown,
            "gate order: lease capture → program → refusal arm teardown \
             conditioned on !slot_preexisted"
        );

        let unwind_start = pos(&flat_src, "fnunprogram_irte_for_attach(");
        let unwind_tail = &flat_src[unwind_start..];
        let skip = pos(unwind_tail, "iflease.slot_preexisted(){");
        let marker = pos(unwind_tail, "IRTEpreservedbdf={}");
        let clear = pos(
            unwind_tail,
            "intel_vtd::unprogram_device_irte(&mutmanager,unit_index,bdf)",
        );
        assert!(
            skip < marker && marker < clear,
            "unwind preserves a pre-existing slot before any teardown"
        );
    }

    /// Regression pin — a NEW slot the gate created IS still torn down:
    /// the guard negates (`!slot_preexisted`), not removes, the teardown
    /// on both the gate's internal refusal arm and the post-gate unwind
    /// (the guard's `else` fall-through still calls
    /// `unprogram_device_irte`).
    #[test]
    fn gate_created_slot_still_tears_down_on_refusal() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);
        let gate_start = pos(&flat_src, "fnattach_gate_program_irte(");
        let gate_tail = &flat_src[gate_start..];
        let gate_end = pos(gate_tail, "fnunprogram_irte_for_attach(");
        let gate_body = &gate_tail[..gate_end];
        assert!(
            gate_body.contains("if!lease.slot_preexisted(){ifletErr(err)=intel_vtd::unprogram_device_irte(&mutmanager,unit_index,bdf){crate::serial_println!(") /* Re-aim (merge-corr-w25-io-irte): refusal arm now logs teardown residue before Err(UnsafeToEnable) */,
            "the gate's refusal arm still tears down a slot the gate created"
        );
        let unwind_tail = &gate_tail[gate_end..];
        let detach_fn = pos(unwind_tail, "fndetach_and_deprogram_device(");
        let unwind_body = &unwind_tail[..detach_fn];
        assert!(
            unwind_body.contains(
                "ifletErr(err)=intel_vtd::unprogram_device_irte(&mutmanager,unit_index,bdf){crate::serial_println!(\"[IOMMU][VT-d]attachunwindresidue" /* Re-aim (merge-corr-w25-io-irte): unwind else leg logs teardown residue (comments sit between return; and ifletErr) */
            ),
            "the unwind's else leg still drops a gate-created IRTE"
        );
    }

    /// The door threads the lease: the gate call binds `irte_lease` and
    /// all three post-gate unwind sites consume it (open-fail, release
    /// refusal, attach-fail) — no `(bdf)` call form survives.
    #[test]
    fn door_threads_the_lease_through_all_post_gate_unwinds() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        assert_eq!(
            flat_src
                .matches("unprogram_irte_for_attach(irte_lease)")
                .count(),
            3,
            "all three post-gate unwind sites consume the lease"
        );
        assert!(
            !flat_src.contains("unprogram_irte_for_attach(bdf)"),
            "no provenance-free unwind call survives"
        );
        assert!(
            flat_src.contains("letirte_lease=matchcrate::iommu::attach_gate_program_irte(bdf)"),
            "the gate's return binds the lease"
        );
    }

    // ── m-34-1: the released-then-failed park un-stamps the handoff ──

    /// Live: a stamped entry (`iommu_domain = Some`) clears to `None`
    /// via `clear_iommu_domain_for_bdf` — and `with_entry`'s read is the
    /// exact shape `dma_map_and_record`'s Some-check refuses on (`None`
    /// → `u64::MAX`). A second clear is a no-op (`false`).
    #[test]
    fn park_path_unstamp_clears_the_handoff_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(6);
        let mut fixture = create_mock_device();
        fixture.bdf = target;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");

        // The attach leg's stamp (mirroring `set_iommu_domain_for_bdf`
        // — program-only, so seeded on the shared table here).
        {
            let mut table = VIRTIO_DEVICES.lock();
            table[handle as usize].as_mut().expect("entry").iommu_domain = Some(DmaDomainId(5));
        }
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(Some(DmaDomainId(5)))
        );

        assert!(clear_iommu_domain_for_bdf(target));
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(None),
            "parked = denied: the Some-check in dma_map_and_record refuses on None"
        );
        assert!(
            !clear_iommu_domain_for_bdf(target),
            "second clear is a no-op"
        );
        reset_devices();
    }

    /// The door runs the unstamp ONLY on the released-then-failed arm —
    /// `released_held` gates it (an attach failure with no prior release
    /// kept the stamp's target live) and it lands between
    /// `unprogram_irte_for_attach` and `unwind_issuance`. The map door
    /// refuses on the cleared `None`.
    #[test]
    fn door_conditions_the_unstamp_on_released_held() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        let attach_fail = pos(
            &flat_src,
            "ifletErr(err)=crate::iommu::attach_and_program_device(iommu_did,bdf){",
        );
        let fail_arm = &flat_src[attach_fail..];
        let unprogram = pos(fail_arm, "unprogram_irte_for_attach(irte_lease);");
        let unstamp = pos(
            fail_arm,
            "ifreleased_held{let_=crate::virtio::handoff::clear_iommu_domain_for_bdf(bdf);}",
        );
        let unwind = pos(fail_arm, "unwind_issuance(device_id,domain_token);");
        assert!(
            unprogram < unstamp && unstamp < unwind,
            "park arm order: lease unwind → released_held-gated unstamp → issuance clear"
        );

        let syscall_src = read_anchor(SYSCALL_MOD);
        let flat_sys = flat(&syscall_src);
        assert!(
            flat_sys.contains("with_entry(handle,|e|{(e.iommu_domain,e.bdf,e.window.is_some())}){Some((Some(d),b,live))=>(d,b,live),_=>returnu64::MAX") /* Re-aim (merge-corr-w25-io-irte): entry read now carries window_live in the same hold */,
            "dma_map_and_record refuses on a cleared iommu_domain (m-35-2: stamp+bdf in one hold)"
        );
    }

    // ── m-34-2: refused-open orphans reclaim, never drain ────────────

    /// A post-open refusal's orphan (GuestCandidate, unmapped,
    /// unassigned, bound to this domain token) is REUSED by the next
    /// open under the same domain token — one domain record survives
    /// arbitrarily many refused attempts. A different domain token, an
    /// assigned domain, and a mapping-carrying domain are each NOT the
    /// orphan — they open fresh.
    #[test]
    fn refused_open_reclaims_the_orphan_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut manager = IommuManager::new();

        let first = manager
            .create_authorized_domain(authority(1, 1))
            .expect("first open");
        let before = manager.domains.len();
        // Re-open under the SAME domain token with a fresh attachment
        // token — the refused-attach retry shape.
        let second = manager
            .create_authorized_domain(authority(1, 2))
            .expect("reclaim");
        assert_eq!(first, second, "same domain token reclaims the orphan");
        assert_eq!(
            manager.domains.len(),
            before,
            "no new record — MAX_DMA_DOMAINS stays a live-domain ceiling"
        );
        // The reclaimed record carries the NEW authority (the retired
        // issuance's attachment token is dead — rebind).
        assert_eq!(
            manager.domains[first.0 as usize]
                .authority
                .map(|a| a.attachment_token()),
            Some(authority(1, 2).attachment_token()),
            "the orphan rebinds the fresh authority"
        );

        // A different domain token opens a NEW record.
        let third = manager
            .create_authorized_domain(authority(2, 1))
            .expect("new domain token opens fresh");
        assert_ne!(third, first);

        // An assigned domain is never the orphan.
        let target = bdf(10);
        manager.attach_device(first, target).expect("assign");
        let fourth = manager
            .create_authorized_domain(authority(1, 3))
            .expect("assigned domain not reclaimed");
        assert_ne!(fourth, first);
        assert_ne!(fourth, third);
    }

    // ── n-34-3: mid-sequence refusals are journalled distinctly ──────

    /// `release_held_binding` journalls `[P34-RELEASE-FAIL]` on the
    /// `detach_and_deprogram` error leg — between the detach call and
    /// the `[P34-RELEASE]` success journal — and the marker's own name
    /// stays outside the runner's `grep -cF '[P34-RELEASE]'` count
    /// (the literal requires `]` right after `RELEASE`).
    #[test]
    fn midsequence_release_refusal_journals_distinctly() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);
        let fn_start = pos(&flat_src, "fnrelease_held_binding(");
        let body = &flat_src[fn_start..];
        let detach = pos(body, "self.detach_and_deprogram(live_did,bdf)");
        let fail = pos(body, "[P34-RELEASE-FAIL]bdf={}");
        let success = pos(body, "[P34-RELEASE]bdf={}");
        assert!(
            detach < fail && fail < success,
            "FAIL journal sits between the detach leg and the success journal"
        );
        assert!(
            !"[P34-RELEASE-FAIL]".contains("[P34-RELEASE]"),
            "the marker name cannot inflate the runner's release count"
        );
    }

    // ── n-34-4: the unwind_issuance `let _ =` invariant is stated ────

    /// The `let _ =` on `clear_dma_attachment` relies on token equality
    /// being unfailable on this path (the same domain_token object was
    /// presented to `issue_dma_attachment`); the comment the corrective
    /// adds must sit inside the helper's body so a future drift in that
    /// invariant is flagged at the call.
    #[test]
    fn unwind_issuance_states_the_token_invariant() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);
        let helper = pos(&flat_src, "fnunwind_issuance(");
        let body = &flat_src[helper..];
        let comment = pos(body, "n-34-4:");
        let call = pos(
            body,
            "let_=broker.clear_dma_attachment(device_id,domain_token);",
        );
        assert!(
            comment < call,
            "the n-34-4 invariant comment precedes the `let _ =` it describes"
        );
    }
}
