//! Phase 35.1 (p35/1-manager): the live-domain quiesce primitive +
//! the claim-authorized held-binding drain (manager side). Live pins
//! run on real `IommuManager` fixtures + the mounted `VIRTIO_DEVICES`
//! table (the mounted real `kernel/src/iommu/mod.rs` +
//! `kernel/src/virtio/handoff.rs`); program-only sequencing (CE clear,
//! flush, the fault-probe legs) pins on source anchors — the host build
//! has no MMIO surface, so drain/quiesce run their bookkeeping arms
//! (the `detach_and_deprogram` precedent: the host arm IS the
//! production AMD-Vi fail-safe shape).

#[cfg(test)]
mod tests {
    use crate::iommu::intel_encoding;
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa,
        IommuBackendKind, IommuError, IommuManager, IommuUnit, Iova,
    };
    use crate::mm::address::PhysAddr;
    use crate::pci::device::Bdf;
    use crate::platform::device_tree::IommuIrState;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{
        disarm_queue_for_bdf, mark_queue_armed, register_device, reset_devices, with_entry,
        VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";

    /// The PHASE4 boot-held domain — capless (the 34.x convention).
    const CAPLESS: u16 = 2;
    /// The claim-side domain a re-attach targets.
    const CLAIM: u16 = 9;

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

    /// PHASE4's provisioned posture: an Intel-VTd covering unit
    /// (`include_all` claims `target`) with a programmed root table and
    /// IR enabled with `target`'s sid noted — the boot's provisioning —
    /// over a held binding whose non-empty `mappings` arm the liveness
    /// gate's live arm (the r34_6 fixture shape + the intel_root the
    /// quiesce count mirrors).
    fn provisioned_held_binding(target: Bdf) -> IommuManager {
        let mut manager = IommuManager::new();
        let mut unit = IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, true);
        let sid = intel_encoding::vtd_source_id(target.bus, target.device, target.function);
        unit.ir = IommuIrState::enabled(&[sid]).expect("ir enabled");
        unit.tables.intel_root = Some(PhysAddr::new(0x4000_0000));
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

    /// An ACTIVE, armed handoff entry naming `bdf` — `queue_armed` +
    /// `queue_notify_offset` via the real writer, the `iommu_domain`
    /// stamp seeded (the stamp leg `set_iommu_domain_for_bdf` is
    /// program-only, mirroring r34_6's seeding convention).
    fn armed_entry(bdf: Bdf, domain: DmaDomainId) -> u64 {
        let mut fixture = create_mock_device();
        fixture.bdf = bdf;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            bdf,
        )
        .expect("register virtio device");
        mark_queue_armed(handle, 0x44).expect("arm queue");
        {
            let mut table = VIRTIO_DEVICES.lock();
            table[handle as usize]
                .as_mut()
                .expect("entry")
                .iommu_domain = Some(domain);
        }
        handle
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

    fn mappings_len(manager: &IommuManager, domain: DmaDomainId) -> usize {
        manager
            .domains
            .iter()
            .find(|d| d.id == domain)
            .expect("domain")
            .mappings
            .len()
    }

    // ── quiesce: the transient posture over quarantine's sequence ─────

    /// Live: quiesce on an attached+mapped domain returns Ok with the
    /// covered-Intel count — and stays TRANSIENT: the assignment still
    /// names the domain, the domain keeps its lifecycle state + mappings,
    /// and the release lattice still reads the binding live
    /// (`UnsafeToEnable`) — the proof detach-side legs still resolve.
    #[test]
    fn quiesce_on_attached_mapped_domain_is_transient() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(3);
        let mut manager = provisioned_held_binding(target);

        assert_eq!(
            manager.quiesce_domain_devices(DmaDomainId(CAPLESS)),
            Ok(1),
            "one Intel-covered assignment naming the domain clears"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "the assignment still names the domain — quiesce is transient, not quarantine"
        );
        assert_eq!(
            mappings_len(&manager, DmaDomainId(CAPLESS)),
            1,
            "mappings stay — detach/revoke still resolve them"
        );
        assert_eq!(
            manager.release_held_binding(target, DmaDomainId(CAPLESS)),
            Err(IommuError::UnsafeToEnable),
            "post-quiesce the binding still reads live — the door-side drain is its own leg"
        );
    }

    /// The shared-inner gate: a domain that doesn't resolve refuses
    /// `DomainNotFound` before any leg — no vacuous Ok(0) + flush
    /// (honest-or-absent both ways: quarantine gains the same check).
    #[test]
    fn quiesce_refuses_an_absent_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let manager = provisioned_held_binding(bdf(3));
        assert_eq!(
            manager.quiesce_domain_devices(DmaDomainId(99)),
            Err(IommuError::DomainNotFound)
        );
    }

    /// The m-2/26.9 fail-safe mirror on the bookkeeping arm: an AMD-Vi
    /// -covered device has no context writer — skipped, not counted —
    /// and an Intel unit without a programmed root holds no CE. Only an
    /// Intel-covered assignment with `intel_root` counts.
    #[test]
    fn quiesce_bookkeeping_counts_only_intel_cleared() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // AMD-covered attachment: skipped (cleared=0).
        let mut amd_manager = IommuManager::new();
        amd_manager
            .units
            .push(IommuUnit::new(IommuBackendKind::AmdVi, 0, 0xFEC0_0000, true))
            .expect("amd unit slot");
        amd_manager
            .domains
            .push(DmaDomain::new(
                DmaDomainId(CAPLESS),
                DmaDomainState::GuestCandidate,
                None,
            ))
            .expect("domain slot");
        amd_manager
            .attach_device(DmaDomainId(CAPLESS), bdf(4))
            .expect("boot attach");
        assert_eq!(
            amd_manager.quiesce_domain_devices(DmaDomainId(CAPLESS)),
            Ok(0),
            "m-2: an AMD-covered device has no CE to clear — skipped, not counted"
        );
        assert_eq!(
            record_state(&amd_manager, bdf(4)),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "the AMD device keeps its record naming the domain"
        );

        // Intel-covered without a programmed root: no CE exists to clear.
        let mut no_root = IommuManager::new();
        no_root
            .units
            .push(IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, true))
            .expect("intel unit slot");
        no_root
            .domains
            .push(DmaDomain::new(
                DmaDomainId(CAPLESS),
                DmaDomainState::GuestCandidate,
                None,
            ))
            .expect("domain slot");
        no_root
            .attach_device(DmaDomainId(CAPLESS), bdf(5))
            .expect("boot attach");
        assert_eq!(
            no_root.quiesce_domain_devices(DmaDomainId(CAPLESS)),
            Ok(0),
            "no programmed root — no CE could exist to clear"
        );
    }

    /// One sequence, two postures — pinned on source: `quiesce_domain_devices`
    /// calls the shared `clear_domain_contexts` (per-device CE clear → the
    /// 25.5 `flush_domain`) and commits nothing itself but the
    /// `[P35-QUIESCE]` journal; `quarantine_domain` delegates to the same
    /// inner — a parameterization, never two sequences.
    #[test]
    fn quiesce_is_one_parameterization_of_quarantine() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        let inner = pos(&flat_src, "fnclear_domain_contexts(&self,domain:DmaDomainId)");
        let inner_tail = &flat_src[inner..inner + 4000.min(flat_src.len() - inner)];
        let domain_check = pos(inner_tail, "let_=self.domain(domain)?;");
        let ce_clear = pos(inner_tail, "intel_vtd::quarantine_device_context(root,sid);");
        let flush = pos(inner_tail, "intel_vtd::flush_domain(self,domain,None)?;");
        assert!(
            domain_check < ce_clear && ce_clear < flush,
            "inner order: domain resolves → per-device CE clear → domain-scoped flush"
        );
        let inner_body_end = flush;
        assert!(
            !inner_tail[..inner_body_end].contains("set_blocked_domain"),
            "the inner never re-points assignments — quiesce is transient"
        );

        assert!(
            flat_src.contains(
                "fnquarantine_domain(&self,domain:DmaDomainId)->Result<usize,IommuError>{self.clear_domain_contexts(domain)}"
            ),
            "quarantine_domain delegates to the shared inner"
        );
        let quiesce = pos(&flat_src, "fnquiesce_domain_devices(&self,domain:DmaDomainId)");
        let quiesce_tail = &flat_src[quiesce..quiesce + 1200.min(flat_src.len() - quiesce)];
        let call = pos(quiesce_tail, "self.clear_domain_contexts(domain)?");
        let journal = pos(quiesce_tail, "[P35-QUIESCE]did={}cleared={}");
        assert!(
            call < journal,
            "the journal lands only after the whole sequence proved"
        );
    }

    // ── the held drain: the release lattice's live arm ────────────────

    /// THE e2e pin: an armed entry + a mapped held domain drain — disarm
    /// (`queue_armed` cleared + `iommu_domain` cut), mappings revoked,
    /// the shared detach tail re-points blocked — then the binding reads
    /// released (a `release_held_binding` is the blocked no-op) and a
    /// re-attach out of blocked is legal (the P34 re-attach shape).
    #[test]
    fn live_held_binding_drains_and_releases() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(6);
        let mut manager = provisioned_held_binding(target);
        let handle = armed_entry(target, DmaDomainId(CAPLESS));

        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CAPLESS)),
            Ok(()),
            "armed + mapped held binding drains"
        );
        // The disarm handshake landed — both writes the reader gates on.
        assert_eq!(
            with_entry(handle, |e| e.queue_armed),
            Some(false),
            "queue disarmed"
        );
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(None),
            "the dma_map_and_record reader's stamp is cut"
        );
        assert_eq!(
            mappings_len(&manager, DmaDomainId(CAPLESS)),
            0,
            "the recorded mappings cleared (the host revoke leg)"
        );
        let (blocked_did, state) = record_state(&manager, target);
        assert_eq!(
            state,
            DmaDomainState::Blocked,
            "the detach tail re-pointed the record to the blocked domain"
        );
        // Released: the blocked re-point makes release a no-op Ok.
        assert_eq!(
            manager.release_held_binding(target, blocked_did),
            Ok(()),
            "a drained binding releases — the blocked no-op arm"
        );
        // Re-attach legal: a fresh claim domain takes the device out of
        // blocked (the P34-R2 post-release attach shape).
        manager
            .domains
            .push(DmaDomain::new(
                DmaDomainId(CLAIM),
                DmaDomainState::GuestCandidate,
                None,
            ))
            .expect("claim domain slot");
        assert_eq!(
            manager.attach_device(DmaDomainId(CLAIM), target),
            Ok(()),
            "re-attach out of blocked is legal"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CLAIM), DmaDomainState::GuestCandidate),
            "the assignment re-points to the claim domain"
        );
        reset_devices();
    }

    /// A live binding whose liveness is mappings-only (the queue was
    /// never armed — the armed-queue leg absent) still drains: revoke +
    /// detach, no disarm, no probe.
    #[test]
    fn drain_on_mapped_binding_without_an_armed_queue() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(7);
        let mut manager = provisioned_held_binding(target);

        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CAPLESS)),
            Ok(()),
            "mappings make it live — the armed-queue leg is absent"
        );
        assert_eq!(mappings_len(&manager, DmaDomainId(CAPLESS)), 0);
        assert_eq!(
            record_state(&manager, target).1,
            DmaDomainState::Blocked,
            "record re-pointed blocked"
        );
    }

    /// An idle binding (no mappings, nothing armed) delegates to the
    /// release lattice — the drain lands the same detach tail.
    #[test]
    fn drain_on_an_idle_binding_is_the_release_lattice() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(8);
        let mut manager = IommuManager::new();
        manager
            .units
            .push(IommuUnit::new(IommuBackendKind::IntelVtd, 0, 0xFED9_0000, true))
            .expect("unit slot");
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

        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CAPLESS)),
            Ok(()),
            "idle — the release lattice's own case"
        );
        assert_eq!(
            record_state(&manager, target).1,
            DmaDomainState::Blocked,
            "the shared detach tail landed"
        );
    }

    /// The unarmable-consumer refusal keeps the P34-R2 shape byte-
    /// identical: an armed queue with NO notify surface can never be
    /// probed — `UnsafeToEnable` types out BEFORE any leg (the armed
    /// state, the stamp, the mappings, and the assignment record all
    /// untouched — a corrupt-armed entry `mark_queue_armed` can't
    /// produce, seeded directly on the table).
    #[test]
    fn drain_refuses_an_armed_entry_without_notify_surface() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(5);
        let mut manager = provisioned_held_binding(target);
        let mut fixture = create_mock_device();
        fixture.bdf = target;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");
        {
            // Armed WITHOUT the doorbell surface — a state the real
            // writer never produces.
            let mut table = VIRTIO_DEVICES.lock();
            let entry = table[handle as usize].as_mut().expect("entry");
            entry.queue_armed = true;
            entry.queue_notify_offset = None;
            entry.iommu_domain = Some(DmaDomainId(CAPLESS));
        }

        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CAPLESS)),
            Err(IommuError::UnsafeToEnable),
            "P35-R3: unprovable → typed refusal before any irreversible leg"
        );
        // Byte-identical — nothing ran.
        assert_eq!(with_entry(handle, |e| e.queue_armed), Some(true));
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(Some(DmaDomainId(CAPLESS)))
        );
        assert_eq!(mappings_len(&manager, DmaDomainId(CAPLESS)), 1);
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "the refusal left every record untouched"
        );
        reset_devices();
    }

    /// The gate prefix is verbatim release's: absent → DomainNotFound,
    /// foreign live DID → PermissionDenied, already-blocked → no-op Ok —
    /// each side-effect-free.
    #[test]
    fn drain_gate_prefix_mirrors_the_release_lattice() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(4);
        let mut manager = provisioned_held_binding(target);

        assert_eq!(
            manager.drain_held_binding(bdf(9), DmaDomainId(CAPLESS)),
            Err(IommuError::DomainNotFound),
            "absent — DomainNotFound"
        );
        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(CLAIM)),
            Err(IommuError::PermissionDenied),
            "foreign — PermissionDenied"
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate),
            "the foreign refusal left the record byte-identical"
        );
        assert_eq!(mappings_len(&manager, DmaDomainId(CAPLESS)), 1);

        // Land the device blocked, then drain is the no-op arm.
        manager
            .set_blocked_domain(target)
            .expect("block the device");
        assert_eq!(
            manager.drain_held_binding(target, DmaDomainId(1)),
            Ok(()),
            "already-blocked — the no-op arm (did = the blocked domain)"
        );
    }

    /// The drain's program-arm ordering, pinned on source: liveness read
    /// → provability gate (`UnsafeToEnable` BEFORE the disarm leg) →
    /// disarm → revoke → probe (`notify_queue` doorbell →
    /// `nonzero_fault_snapshot` poll → `drain_faults`, the revoke_device
    /// shape verbatim) → shared `detach_and_deprogram` tail →
    /// `[P35-DRAIN]` journal. A probe that observes nothing still runs
    /// the tail (denied-but-intact) then types `HardwareTimeout`.
    #[test]
    fn drain_leg_order_and_failure_shape_on_source() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        let drain = pos(
            &flat_src,
            "pub(crate)fndrain_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,space:&mutcrate::cap::space::CapabilitySpace",
        );
        let drain_tail = &flat_src[drain..];

        // Gate prefix verbatim release's lattice.
        let absent = pos(drain_tail, "ok_or(IommuError::DomainNotFound)?");
        let blocked = pos(drain_tail, "ifSome(live_did)==self.blocked_domain{returnOk(());}");
        let foreign = pos(drain_tail, "iflive_did!=expected_did{returnErr(IommuError::PermissionDenied);}");
        assert!(absent < blocked && blocked < foreign, "gate prefix order");

        // Provability gate BEFORE the disarm leg (a-virt-corr re-aim:
        // the armed read is a quad — `bar_len` rides the tuple).
        let refuse = pos(
            drain_tail,
            "Some((_bar,None,_,_))=>returnErr(IommuError::UnsafeToEnable),",
        );
        let disarm = pos(drain_tail, "crate::virtio::handoff::disarm_queue_for_bdf(bdf)");
        assert!(
            refuse < disarm,
            "the unprovable arm refuses before any leg runs"
        );

        // disarm → revoke → probe → detach → journal.
        // 39.2-corr re-aim: the revoke now threads the drain's
        // `space` hold — each retired record releases its frame
        // retention under the caller's CAP_SPACE hold.
        let revoke = pos(drain_tail, "self.revoke_domain_mappings(live_did,space)");
        let doorbell = pos(
            drain_tail,
            "crate::virtio::transport::mmio::notify_queue(bar,notify_off,queue_idx,bar_len)",
        );
        let poll = pos(
            drain_tail,
            "self.nonzero_fault_snapshot(Some(requester))",
        );
        let drain_pass = pos(drain_tail, "self.drain_faults(space)");
        let detach = pos(drain_tail, "self.detach_and_deprogram(live_did,bdf)");
        let journal = pos(drain_tail, "[P35-DRAIN]bdf={}old_did={}new_did={}");
        assert!(
            disarm < revoke && revoke < doorbell && doorbell < poll
                && poll < drain_pass && drain_pass < detach && detach < journal,
            "leg order: disarm → revoke → doorbell → poll → drain → detach tail → journal"
        );

        // Probe failure: the tail still runs (denied-but-intact), then
        // the typed refusal returns.
        let fail = pos(drain_tail, "leg=probetail_ok={}");
        let tail_run = pos(drain_tail, "tail?;");
        let timeout = pos(drain_tail, "returnErr(IommuError::HardwareTimeout);");
        assert!(
            fail < tail_run && tail_run < timeout,
            "a failed probe lands the device blocked, then HardwareTimeout"
        );

        // n-34-3 convention: [P35-DRAIN-FAIL] is substring-safe vs the
        // runner's '[P35-DRAIN]' count.
        assert!(flat_src.contains("[P35-DRAIN-FAIL]"));
    }

    /// The disarm leg is the second `queue_armed` writer — pinned: it
    /// fires on EVERY active entry naming `bdf` and clears both
    /// `queue_armed` and the `iommu_domain` stamp in one table-lock
    /// hold (m-35-2: the stamp cut is decoupled from `queue_armed` —
    /// an unarmed-but-stamped entry may not keep a map channel into a
    /// retired domain). Live: an unarmed STAMPED entry IS disarmed —
    /// the stamp is cut and the leg reports the change.
    #[test]
    fn disarm_is_the_second_queue_armed_writer() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(2);
        // An active entry, never armed, carrying a stamp.
        let mut fixture = create_mock_device();
        fixture.bdf = target;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register");
        {
            let mut table = VIRTIO_DEVICES.lock();
            table[handle as usize]
                .as_mut()
                .expect("entry")
                .iommu_domain = Some(DmaDomainId(CAPLESS));
        }
        assert!(
            disarm_queue_for_bdf(target),
            "unarmed-but-stamped — the stamp cut fires (m-35-2)"
        );
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(None),
            "the stale stamp is cut — no map channel into a retired DID"
        );

        // Re-stamp + arm it through the real writers → disarm fires.
        {
            let mut table = VIRTIO_DEVICES.lock();
            table[handle as usize]
                .as_mut()
                .expect("entry")
                .iommu_domain = Some(DmaDomainId(CAPLESS));
        }
        mark_queue_armed(handle, 0x50).expect("arm queue");
        assert!(disarm_queue_for_bdf(target));
        assert_eq!(with_entry(handle, |e| e.queue_armed), Some(false));
        assert_eq!(with_entry(handle, |e| e.iommu_domain), Some(None));
        assert!(
            !disarm_queue_for_bdf(target),
            "a second disarm is a no-op — nothing left to clear"
        );
        reset_devices();

        // The source shape: every active entry, both writes in one hold
        // — the gate never conjuncts `queue_armed` (m-35-2).
        let src = read_anchor(HANDOFF_RS);
        let flat_src = flat(&src);
        let f = pos(&flat_src, "fndisarm_queue_for_bdf(bdf:Bdf)->bool");
        let body = &flat_src[f..f + 1200.min(flat_src.len() - f)];
        let gate = pos(body, "slot.bdf==bdf&&slot.active{");
        let clear = pos(body, "slot.queue_armed=false;");
        let cut = pos(body, "slot.iommu_domain.take()");
        assert!(
            !body.contains("slot.active&&slot.queue_armed"),
            "the stamp cut is decoupled from queue_armed (m-35-2)"
        );
        assert!(gate < clear && clear < cut, "active-gate → clear → stamp cut");
    }

    /// The AMD-Vi arm stays bookkeeping-only via the shared tail —
    /// pinned on source: `drain_held_binding` ends on the same
    /// `detach_and_deprogram` the release lattice uses (its production
    /// AMD arm is the m-2/26.9 serial-log + bookkeeping fail-safe), so
    /// the drain's AMD shape is byte-for-byte the release's.
    #[test]
    fn amd_vi_drain_rides_the_shared_bookkeeping_tail() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        // The drain's only detach call is the shared tail.
        let drain = pos(&flat_src, "pub(crate)fndrain_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,space");
        let drain_tail = &flat_src[drain..];
        // The program arm's tail region — stop before the host arm's own
        // `pub(crate) fn drain_held_binding` header.
        let drain_arm_end = drain_tail[200..]
            // Re-aim (a-iommu-corr): the host arm's sig ends with a
            // trailing comma in flat form — without it the find misses
            // and the slice ran to EOF, catching `unwind_attached_device`'s
            // legitimate unprogram_device_context call.
            .find("fndrain_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,)")
            .map(|i| i + 200)
            .unwrap_or(drain_tail.len());
        let program_arm = &drain_tail[..drain_arm_end];
        assert!(program_arm.contains("self.detach_and_deprogram(live_did,bdf)"));
        assert!(
            !program_arm.contains("unprogram_device_context"),
            "the drain has no detach leg of its own — the shared tail alone"
        );

        // The shared tail's AMD arm is the bookkeeping fail-safe.
        let detach = pos(&flat_src, "fndetach_and_deprogram(&mutself,domain:DmaDomainId,bdf:Bdf)->Result<(),IommuError>{");
        let detach_tail = &flat_src[detach..];
        let amd = pos(detach_tail, "IommuBackendKind::AmdVi=>{");
        let amd_arm = &detach_tail[amd..amd + 900.min(detach_tail.len() - amd)];
        assert!(
            amd_arm.contains("AMD-Vi") || amd_arm.contains("Amd"),
            "the AMD arm journals its bookkeeping posture"
        );
        assert!(
            !amd_arm.contains("quarantine_device_context") && !amd_arm.contains("unprogram_device_context"),
            "no AMD context writer this phase — bookkeeping only"
        );
    }
}
