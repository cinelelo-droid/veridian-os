//! Phase 36.6 (p36/6-dispositions): the phase-35 minors land
//! (DQ-36-9(a)) + the flagged 36.x hygiene — host pins.
//!
//! (i) m-35-1 — `nonzero_fault_snapshot` gains requester scoping: a
//!   nonzero hit's FRCD hi-qword requester-id is filtered against
//!   `vtd_source_id(bdf)` at BOTH probe call sites (the held drain's
//!   bounded poll, the PHASE4 revoke probe) — a foreign or stale
//!   record is skipped and the poll keeps its budget instead of
//!   admitting any recorded fault.
//! (ii) m-35-2 — `disarm_queue_for_bdf` cuts `iommu_domain` on EVERY
//!   active entry naming `bdf`, armed or not (the stale-stamp map
//!   channel closes), and `map_domain_iova` re-validates `bdf`'s live
//!   assignment inside the manager hold — the split-read TOCTOU is
//!   closed on both halves. Live half drives the mounted
//!   `VIRTIO_DEVICES` table verbatim (the r35_1 fixture idiom).
//! (iii) m-35-3 — the P35-R2 closing `drain_faults` pass lands inside
//!   `quiesce_attached_hardware_leg`, door- and claim-side, over the
//!   caller's own CAP_SPACE hold via `drain_faults_for_space`; the
//!   door's post_* write-back is live_pre-guarded so a drain-delivered
//!   fault's verdict is never overwritten by the claim's post state.
//! (v) 36.x hygiene — the `cap@0x0x…` double-0x print in the vmm cap
//!   chain walk is excised (`cap@0x98:0x11` shape); the n-35-1..3 notes
//!   and the lanes' flagged minors are dispositioned in the r36-6
//!   sidecar (record-only — the covering-unit-absent cell stays
//!   host-pinned here per the r36-3 note).

#[cfg(test)]
mod tests {
    use crate::iommu::{
        DmaDomainId, DmaPerms, Hpa, IommuError, Iova,
    };
    use crate::pci::device::Bdf;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{
        disarm_queue_for_bdf, register_device, reset_devices, with_entry, VIRTIO_DEVICES,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const PT_LEG: &str = "vmm_smoke/src/pt_leg.rs";

    /// The PHASE4 boot-held domain — capless (the 34.x convention).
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

    // ── (i) m-35-1: requester-scoped fault snapshots ────────────────

    /// The snapshot's scoping arm on source: the `requester` param, the
    /// FRCD hi-qword `FRCD_SID_MASK` compare, and `continue` on a
    /// mismatch inside the nonzero-hit arm — a wrong-requester FRCD is
    /// skipped, never admitted. Both probe sites pass their own bdf's
    /// `vtd_source_id` (the held drain's bounded poll AND the PHASE4
    /// revoke probe), and the free wrapper threads it through.
    #[test]
    fn requester_scoped_snapshot_skips_foreign_records() {
        let src = read_anchor(IOMMU_MOD);
        let flat_src = flat(&src);

        // The method signature + the skip arm, inside the scan.
        let f = pos(
            &flat_src,
            "pub(crate)fnnonzero_fault_snapshot(&self,requester:Option<u16>,)",
        );
        let tail = &flat_src[f..f + 1800.min(flat_src.len() - f)];
        let hit = pos(tail, "iffsts!=0||lo!=0||hi!=0{");
        // The skip sequence verbatim: requester-id compare → continue on
        // mismatch → admit the record — anchored as one ordered anchor
        // (the scan's backend/caps `continue`s precede the hit arm).
        let seq = pos(
            tail,
            "hi&intel_encoding::FRCD_SID_MASK}){continue;}returnSome((fsts,lo,hi));",
        );
        assert!(
            hit < seq,
            "nonzero hit → requester compare → skip on mismatch → admit"
        );

        // The held drain's probe scopes to ITS bdf — sid computed
        // before the bounded poll, passed Some(requester).
        let drain = pos(
            &flat_src,
            "fndrain_held_binding(&mutself,bdf:Bdf,expected_did:DmaDomainId,space",
        );
        let drain_tail = &flat_src[drain..drain + 7000.min(flat_src.len() - drain)];
        let sid = pos(
            drain_tail,
            "intel_encoding::vtd_source_id(bdf.bus,bdf.device,bdf.function)",
        );
        let scoped = pos(drain_tail, "self.nonzero_fault_snapshot(Some(requester))");
        let drain_pass = pos(drain_tail, "self.drain_faults(space)");
        assert!(
            sid < scoped && scoped < drain_pass,
            "sid computed → requester-scoped poll → closing drain"
        );

        // The free wrapper threads `requester` through the manager hold.
        let free = pos(&flat_src, "pubfnnonzero_fault_snapshot(requester:Option<u16>)");
        assert!(
            flat_src[free..free + 400.min(flat_src.len() - free)]
                .contains("SMOKE_MANAGER.lock().nonzero_fault_snapshot(requester)"),
            "the free snapshot delegates the requester verbatim"
        );

        // The PHASE4 revoke probe is scoped to the entry's own bdf.
        let handoff = read_anchor(HANDOFF_RS);
        let flat_h = flat(&handoff);
        let h_sid = pos(
            &flat_h,
            "crate::iommu::intel_encoding::vtd_source_id(bdf.bus,bdf.device,bdf.function)",
        );
        let h_probe = pos(
            &flat_h,
            "crate::iommu::nonzero_fault_snapshot(Some(requester))",
        );
        assert!(h_sid < h_probe, "revoke_device's probe is requester-scoped");
    }

    // ── (ii) m-35-2: stamped-unarmed disarm + map re-validation ─────

    /// Live half on the mounted table: an active entry stamped but
    /// never armed is DISARMED — the stamp is cut and the leg reports
    /// the change; a clean unarmed entry is a no-op. The
    /// `map_domain_iova` hold re-validates `bdf`'s live assignment —
    /// an unattributed bdf→domain pair refuses `PermissionDenied`
    /// before any map leg runs.
    #[test]
    fn stamped_unarmed_entry_is_disarmed_and_map_revalidates() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(3);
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
            "stamped-but-unarmed — the stamp cut fires (m-35-2)"
        );
        assert_eq!(
            with_entry(handle, |e| e.iommu_domain),
            Some(None),
            "the stale stamp is cut — no map channel into a retired DID"
        );
        assert_eq!(
            with_entry(handle, |e| e.queue_armed),
            Some(false),
            "the queue was never armed — the flag reads true-of-record"
        );
        assert!(
            !disarm_queue_for_bdf(target),
            "a clean unarmed entry is a no-op — nothing left to disarm"
        );
        reset_devices();

        // `map_domain_iova` re-validates the stamped DID against the
        // live assignment INSIDE the manager hold — an unattributed
        // pair refuses before any map leg runs.
        assert_eq!(
            crate::iommu::map_domain_iova(
                target,
                DmaDomainId(7),
                Iova(0x1000),
                Hpa(0x2000),
                0x1000,
                DmaPerms {
                    read: true,
                    write: false
                },
            ),
            Err(IommuError::PermissionDenied),
            "a stamped-but-unassigned map refuses in the manager hold"
        );

        // Source half: stamp+bdf read in one table-lock hold; the map
        // threads `bdf`; the re-validation precedes the map leg.
        let sc = read_anchor(SYSCALL_RS);
        let flat_s = flat(&sc);
        assert!(
            flat_s.contains("(e.iommu_domain,e.bdf)"),
            "dma_map_and_record reads stamp+bdf in one hold"
        );
        assert!(
            flat_s.contains("crate::iommu::map_domain_iova(bdf,domain,"),
            "the map threads `bdf` for the in-hold re-validation"
        );
        let iommu = read_anchor(IOMMU_MOD);
        let flat_i = flat(&iommu);
        let mi = pos(&flat_i, "pubfnmap_domain_iova(bdf:Bdf,domain:DmaDomainId,");
        let mi_tail = &flat_i[mi..mi + 1400.min(flat_i.len() - mi)];
        let reval = pos(mi_tail, "manager.assignment_domain(bdf)!=Some(domain)");
        let deny = pos(mi_tail, "returnErr(IommuError::PermissionDenied);");
        let map = pos(mi_tail, "manager.map_iova(domain,iova,hpa,len,perms)");
        assert!(
            reval < deny && deny < map,
            "live-assignment re-validation strictly before the map leg"
        );
    }

    // ── (iii) m-35-3: the closing drain pass lands ──────────────────

    /// The ratified proof's third conjunct on source: `quiesce_-
    /// attached_hardware_leg` takes the caller's CAP_SPACE hold and
    /// runs `drain_faults_for_space(space)` strictly AFTER the
    /// `quiesce_domain_devices` leg and BEFORE the post_* writes;
    /// both call sites pass `self`; the door's write-back is
    /// live_pre-guarded (a drain-delivered fault's verdict wins); the
    /// space-param wrapper exists and delegates `SMOKE_MANAGER.
    /// lock().drain_faults(space)` — CAP_SPACE → SMOKE_MANAGER
    /// verbatim.
    #[test]
    fn closing_drain_pass_lands_inside_the_leg_hold() {
        let src = read_anchor(SPACE_RS);
        let flat_src = flat(&src);

        // The leg's signature gains the caller's space; the closing
        // drain sits between the leg and the terminal writes.
        let f = pos(
            &flat_src,
            "fnquiesce_attached_hardware_leg(claim:&mutDmaDomainClaim,iommu_did:Option<u16>,terminal:crate::dma_domain::DmaDomainLifecycle,space:&mutCapabilitySpace,)",
        );
        let leg_tail = &flat_src[f..f + 3600.min(flat_src.len() - f)];
        let quiesce = pos(
            leg_tail,
            "crate::iommu::quiesce_domain_devices(crate::iommu::DmaDomainId(did))",
        );
        let drain = pos(leg_tail, "crate::iommu::drain_faults_for_space(space)");
        let post = pos(leg_tail, "claim.post_lifecycle=terminal;");
        assert!(
            quiesce < drain && drain < post,
            "CE-clear leg → closing drain pass → terminal writes (m-35-3)"
        );

        // Both callers pass their own CAP_SPACE hold.
        let door_leg = pos(
            &flat_src,
            "crate::dma_domain::DmaDomainLifecycle::Quiesced,self,)",
        );
        let claim_leg = pos(
            &flat_src,
            "crate::dma_domain::DmaDomainLifecycle::Quarantined,self,)",
        );
        assert!(
            door_leg < claim_leg,
            "door (Quiesced) and claim (Quarantined) both thread `self`"
        );

        // The door's post_* write-back is live_pre-guarded — a fault
        // the closing drain delivered keeps its verdict.
        let door = pos(
            &flat_src,
            "fnkernel_quiesce_dma_domain(&mutself,domain_id:u64)",
        );
        let door_tail = &flat_src[door..door + 4600.min(flat_src.len() - door)];
        let _guard = pos(
            door_tail,
            "ifdomain.lifecycle==claim.pre_lifecycle{domain.lifecycle=claim.post_lifecycle;domain.containment_confirmed=claim.post_containment_confirmed;",
        );

        // The space-param wrapper delegates inside the manager hold —
        // CAP_SPACE → SMOKE_MANAGER verbatim.
        let iommu = read_anchor(IOMMU_MOD);
        let flat_i = flat(&iommu);
        let _wrap = pos(
            &flat_i,
            "pubfndrain_faults_for_space(space:&mutcrate::cap::space::CapabilitySpace,)->fault::DrainStats{SMOKE_MANAGER.lock().drain_faults(space)}",
        );
    }

    // ── (v) 36.x hygiene: the cap-chain double-0x excised ───────────

    /// `cap@0x0x98:0x0x11` → `cap@0x98:0x11`: `print_hex` already emits
    /// the `0x` prefix, so the literal `cap@0x` + `:0x` prints doubled
    /// it (the r36-4 flagged cosmetic). Pinned excised — the runner's
    /// `cap@0x` marker prefix still matches (`cap@0x98…`).
    #[test]
    fn cap_chain_print_no_longer_double_hex_prefixes() {
        let src = read_anchor(PT_LEG);
        assert!(
            !src.contains("cap@0x"),
            "the double-0x cosmetic is excised — cap@0x98:0x11 shape"
        );
        let flat_src = flat(&src);
        let _seq = pos(
            &flat_src,
            "print(\"cap@\");print_hex(u64::from(cap));print(\":\");print_hex(u64::from(id));",
        );
    }
}
