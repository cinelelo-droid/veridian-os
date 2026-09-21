//! Phase 34.1 — the boot-held-binding release primitive (P34-R2,
//! DQ-34-2(a)).
//!
//! Live `IommuManager` fixtures over the REAL mounted
//! `kernel/src/iommu/mod.rs` — 34.1 replaced the `intel_encoding`/
//! `intel_ir` re-export shim with the full module (cfg(test) mount), so
//! `crate::iommu::IommuManager` here is the production type running the
//! production `release_held_binding` refusal lattice.
//!
//! The DID-2 "capless" story these pins encode: PHASE4's
//! `open_authorized_domain` populates a real `DmaDomain` record for the
//! boot-held domain — caplessness is the absent CSpace
//! `DmaDomainObject`, not an absent record, so `mappings` is honestly
//! readable at manager level and the liveness gate lives there
//! (`mappings` empty AND the handoff entry's `queue_armed` false — a
//! live binding refuses typed, never approximates).
//!
//! Under the host crate `iommu-program` is off, so `detach_and_deprogram`
//! runs its `cfg(all(test, not(iommu-program)))` arm — the assignment
//! check + `set_blocked_domain` bookkeeping alone, exactly the
//! production AMD-Vi shape (no DTE writer; the blocked re-point still
//! lands). The covering-unit resolve is program-gated
//! (`device_backend`), so host fixtures need no `IommuUnit`; the
//! ECAM-seeded enumeration proves the fixture BDFs are real shadow
//! devices.

#[cfg(test)]
mod tests {
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;
    use crate::acpi::mcfg::{McfgEntry, McfgTable};
    use crate::iommu::{
        DmaDomain, DmaDomainId, DmaDomainState, DmaMapping, DmaPerms, Hpa, IommuError,
        IommuManager, Iova,
    };
    use crate::pci::{device::Bdf, ecam, topology::PciTopology};
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{mark_queue_armed, register_device, reset_devices};
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";

    /// PHASE4's private-broker domain (DQ-34-2(a) §5.2 special binding
    /// kind) — capless but a real `DmaDomain` record.
    const CAPLESS: u16 = 2;
    /// A DID the caller did not prove capless — release must refuse.
    const FOREIGN: u16 = 7;
    /// The claiming domain the device re-attaches under.
    const CLAIM: u16 = 9;

    const ECAM_BASE: u64 = 0xE000_0000;
    const VENDOR: u32 = 0x8086;

    fn bdf(device: u8, function: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device,
            function,
        }
    }

    fn guest_domain(id: u16) -> DmaDomain {
        DmaDomain::new(DmaDomainId(id), DmaDomainState::GuestCandidate, None)
    }

    // ── ECAM shadow fixtures (the r33_1 convention) ────────────────

    fn ecam_phys(bdf: Bdf, offset: u16) -> u64 {
        ECAM_BASE
            + ((bdf.bus as u64) << 20)
            + ((bdf.device as u64) << 15)
            + ((bdf.function as u64) << 12)
            + offset as u64
    }

    fn seed(bdf: Bdf, offset: u16, value: u32) {
        let mut shadow = ecam::ECAM_TEST_SHADOW.lock();
        let phys = ecam_phys(bdf, offset);
        if let Some(entry) = shadow.iter_mut().find(|e| e.0 == phys) {
            entry.1 = value;
        } else {
            shadow.push((phys, value)).expect("shadow slot");
        }
    }

    /// A conventional-PCI type-0 endpoint (vendor + status + header).
    fn seed_endpoint(bdf: Bdf) {
        seed(bdf, 0x00, 0x1234_0000 | VENDOR);
        seed(bdf, 0x04, 0);
        seed(bdf, 0x08, 0);
        seed(bdf, 0x0C, 0);
    }

    /// Enumerate the seeded shadow and pin that `bdf` really exists —
    /// the fixture device is a shadow-backed endpoint, not an invented
    /// address.
    fn enumerated(bdf: Bdf) -> PciTopology {
        let mcfg = McfgTable {
            entries: {
                let mut entries = heapless::Vec::new();
                entries
                    .push(McfgEntry {
                        base_address: ECAM_BASE,
                        segment_group: 0,
                        start_bus: 0,
                        end_bus: 0xff,
                    })
                    .expect("mcfg entry");
                entries
            },
        };
        let mut topology = PciTopology::new();
        ecam::enumerate_into(&mcfg, &mut topology).expect("enumerate");
        assert!(
            topology.devices.iter().any(|d| d.bdf == bdf),
            "seeded endpoint must enumerate"
        );
        topology
    }

    /// The PHASE4 posture: a fresh manager carrying the capless
    /// boot-held GuestCandidate domain with `bdf` attached (the
    /// `attach_device` → `assign_device` bookkeeping leg — the same
    /// legality lattice every attach runs).
    fn held_binding(bdf: Bdf) -> IommuManager {
        let mut manager = IommuManager::new();
        manager
            .domains
            .push(guest_domain(CAPLESS))
            .expect("domain push");
        manager
            .attach_device(DmaDomainId(CAPLESS), bdf)
            .expect("boot attach");
        manager
    }

    /// (DID, state) the live assignment record currently names.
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

    /// P34-R2 happy path: a proven-capless held binding releases — the
    /// record re-points to the blocked domain (tracked, now denied —
    /// never dropped), and `assignment_domain` reads the new DID.
    #[test]
    fn release_repoints_record_to_blocked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(3, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        assert_eq!(
            manager.assignment_domain(target),
            Some(DmaDomainId(CAPLESS))
        );

        manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect("release");

        let (did, state) = record_state(&manager, target);
        assert_ne!(did, DmaDomainId(CAPLESS));
        assert_eq!(state, DmaDomainState::Blocked);
        assert_eq!(manager.assignment_domain(target), Some(did));
    }

    /// Out-of-blocked re-points are the legal lattice arm
    /// (`assign_device`: same-domain OR out-of-blocked OR into-blocked) —
    /// the released device attaches under the claiming domain through
    /// the same `attach_device` path, no special casing.
    #[test]
    fn reattach_out_of_blocked_is_legal() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(4, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect("release");
        manager
            .domains
            .push(guest_domain(CLAIM))
            .expect("claim domain push");

        manager
            .attach_device(DmaDomainId(CLAIM), target)
            .expect("re-attach out of blocked");

        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CLAIM), DmaDomainState::GuestCandidate)
        );
    }

    /// Absent assignment → typed `DomainNotFound` (never a silent Ok).
    #[test]
    fn release_refuses_absent_assignment() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let mut manager = IommuManager::new();
        assert_eq!(
            manager.release_held_binding(bdf(5, 0), DmaDomainId(CAPLESS)),
            Err(IommuError::DomainNotFound)
        );
    }

    /// Already-detached is a no-op `Ok` — the blocked-domain check lands
    /// before `expected_did` matching, so a second release (even naming
    /// the pre-release DID) is idempotent and touches nothing.
    #[test]
    fn release_already_blocked_is_noop_ok() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(6, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect("release");
        let blocked = manager.assignment_domain(target).expect("record");

        // Second release naming the ORIGINAL did still no-ops — the
        // record already names the blocked domain.
        assert_eq!(
            manager.release_held_binding(target, DmaDomainId(CAPLESS)),
            Ok(())
        );
        assert_eq!(manager.assignment_domain(target), Some(blocked));
        assert_eq!(
            record_state(&manager, target).1,
            DmaDomainState::Blocked
        );
    }

    /// Foreign-domain refusal: the live DID is not the `expected_did`
    /// the caller proved capless → `PermissionDenied`, record untouched.
    #[test]
    fn release_refuses_foreign_domain() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(7, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        assert_eq!(
            manager.release_held_binding(target, DmaDomainId(FOREIGN)),
            Err(IommuError::PermissionDenied)
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate)
        );
    }

    /// Liveness gate leg 1: a non-empty `mappings` table on the manager-
    /// side domain makes the binding live → `UnsafeToEnable` typed
    /// refusal, record untouched (no blocked re-point, no domain churn).
    #[test]
    fn release_refuses_nonempty_mappings() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(8, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        let domain = manager
            .domains
            .iter_mut()
            .find(|d| d.id == DmaDomainId(CAPLESS))
            .expect("capless domain");
        domain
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

        assert_eq!(
            manager.release_held_binding(target, DmaDomainId(CAPLESS)),
            Err(IommuError::UnsafeToEnable)
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate)
        );
    }

    /// Liveness gate leg 2: the handoff entry naming the device has
    /// `queue_armed` set → `UnsafeToEnable`, record untouched. The gate
    /// consults `entry_index_for_bdf` + `with_entry` — the production
    /// read path.
    #[test]
    fn release_refuses_armed_queue() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(9, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        let mut dev = create_mock_device();
        dev.bdf = target;
        let handle = register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");
        mark_queue_armed(handle, 0x0).expect("arm queue");

        assert_eq!(
            manager.release_held_binding(target, DmaDomainId(CAPLESS)),
            Err(IommuError::UnsafeToEnable)
        );
        assert_eq!(
            record_state(&manager, target),
            (DmaDomainId(CAPLESS), DmaDomainState::GuestCandidate)
        );
    }

    /// A registered-but-not-armed entry is NOT live — the queue leg
    /// reads `queue_armed` only, so provisioning alone doesn't block
    /// release.
    #[test]
    fn release_passes_unarmed_entry() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        ecam::ECAM_TEST_SHADOW.lock().clear();
        let target = bdf(10, 0);
        seed_endpoint(target);
        let _topology = enumerated(target);

        let mut manager = held_binding(target);
        let mut dev = create_mock_device();
        dev.bdf = target;
        register_device(
            dev,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");

        manager
            .release_held_binding(target, DmaDomainId(CAPLESS))
            .expect("release");
        assert_eq!(
            record_state(&manager, target).1,
            DmaDomainState::Blocked
        );
    }

    /// Structural pins on the production source: the release path and
    /// the detach tail keep their ratified shape —
    /// - `release_held_binding` gates absent → blocked → foreign → live
    ///   in that order, then runs `detach_and_deprogram` and journals
    ///   `[P34-RELEASE]` carrying bdf/old_did/new_did;
    /// - `detach_and_deprogram` (the program arm) resolves the covering
    ///   unit, requires the assignment name `domain`, runs
    ///   `unprogram_device_context` BEFORE `set_blocked_domain`, and the
    ///   AMD-Vi arm is the bookkeeping-only fail-safe (serial marker +
    ///   re-point, no DTE writer);
    /// - `detach_and_deprogram_device` stays a thin SMOKE_MANAGER
    ///   delegate of the same tail.
    #[test]
    fn release_and_detach_tail_source_shape() {
        let src = read_anchor(IOMMU_MOD);
        let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();

        // Accessor + release entry exist with the ratified signatures.
        assert!(
            flat.contains("pubfnassignment_domain(&self,bdf:Bdf)->Option<DmaDomainId>"),
            "assignment_domain accessor missing"
        );
        assert!(
            flat.contains(
                "pubfnrelease_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,)->Result<(),IommuError>"
            ),
            "release_held_binding signature missing"
        );

        // Refusal lattice order: absent → blocked no-op → foreign → live.
        let release_at = flat
            .find("pubfnrelease_held_binding")
            .expect("release entry");
        let tail = &flat[release_at..];
        let absent = tail.find("ok_or(IommuError::DomainNotFound)").unwrap();
        let blocked = tail.find("==self.blocked_domain").unwrap();
        let foreign = tail.find("IommuError::PermissionDenied").unwrap();
        let live = tail.find("IommuError::UnsafeToEnable").unwrap();
        let detach = tail.find("self.detach_and_deprogram(live_did,bdf)?;").unwrap();
        let marker = tail.find("\"[P34-RELEASE]").unwrap();
        assert!(
            absent < blocked && blocked < foreign && foreign < live && live < detach && detach < marker,
            "release lattice order: absent→blocked→foreign→live→detach→journal"
        );

        // The detach tail keeps hardware-before-bookkeeping on the
        // program arm and the AMD-Vi fail-safe shape.
        let program_arm = tail
            .find("fndetach_and_deprogram(&mutself,domain:DmaDomainId,bdf:Bdf)")
            .expect("program detach tail");
        let program_tail = &tail[program_arm..];
        let resolve = program_tail.find("self.device_backend(bdf)?;").unwrap();
        let name_check = program_tail
            .find("Some(assignment)ifassignment.domain==domain")
            .unwrap();
        let hw = program_tail
            .find("intel_vtd::unprogram_device_context")
            .unwrap();
        let amd = program_tail
            .find("[IOMMU]detachonAMD-Viunitbdf={}")
            .unwrap();
        let repoint = program_tail.find("self.set_blocked_domain(bdf)").unwrap();
        assert!(
            resolve < name_check && name_check < hw && hw < amd && amd < repoint,
            "detach tail order: resolve → assignment-names-domain → unprogram → amd log → blocked re-point"
        );

        // The legacy entry delegates to the same tail under the
        // singleton lock — one sequence, two callers.
        assert!(
            flat.contains(
                "SMOKE_MANAGER.lock().detach_and_deprogram(domain,bdf)"
            ),
            "detach_and_deprogram_device must delegate to the shared tail"
        );
    }
}
