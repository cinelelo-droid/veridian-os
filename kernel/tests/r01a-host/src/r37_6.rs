//! Phase 37.6 (p37/6-dispositions): dispositions + hygiene — the
//! n-35-1 probe-index fix plus the carries-table dispositions, doc-only
//! plus structural pins (the r35_5/r37_5 pattern).
//!
//! (i) n-35-1 landed (re-aim a-virt-corr): `armed_notify_for_bdf` now
//! returns `Option<(u64, Option<u64>, u16, u64)>` — `armed_queue_idx`
//! recorded AND `bar_len` carried so the probe doorbell stays inside
//! verbatim at arm time by `mark_queue_armed_indexed` (the SETUP_QUEUE
//! rsi through `setup_queue_epilogue`; the pinned `mark_queue_armed`
//! survives as the queue-0 delegate). Both deterministic fault-probe
//! legs — `drain_held_binding`'s program arm and `revoke_device` —
//! doorbell the returned index, never the unconditional 0.
//! (ii)–(iv) the PLAN-PHASE37 carries rows re-dispositioned verbatim:
//! n-35-1 landed at 37.6, n-35-2 stays the fail-closed terminal
//! (DQ-37-3(a), pinned at 37.3), n-35-3 the recorded posture;
//! m-35-1..3 landed at 36.6; the claim-window/claim-span debt landed
//! at 36.2; the §4.6 owner-notification row stays standalone.

#[cfg(test)]
mod tests {
    use crate::pci::device::Bdf;
    use crate::source_pins::read_anchor;
    use crate::virtio::handoff::{
        armed_notify_for_bdf, mark_queue_armed, mark_queue_armed_indexed, register_device,
        reset_devices, with_entry,
    };
    use crate::virtio_tests::handoff::{
        create_broker_mmio_grant, create_mock_authority, create_mock_device,
    };
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const IOMMU_MOD: &str = "kernel/src/iommu/mod.rs";
    const HANDOFF_RS: &str = "kernel/src/virtio/handoff.rs";
    const SYSCALL_MOD_RS: &str = "kernel/src/syscall/mod.rs";

    fn bdf(device: u8) -> Bdf {
        Bdf {
            segment: 0,
            bus: 0,
            device,
            function: 0,
        }
    }

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// (i) — the live unit pin: `armed_notify_for_bdf` returns the
    /// index recorded at arm time, verbatim and per-entry — an
    /// indexed arm on queue N surfaces `queue_idx = N`, the legacy
    /// `mark_queue_armed` writer lands its documented queue-0 record,
    /// and the absent legs (no entry / never armed / inactive) still
    /// read `None` in the same one-hold snapshot.
    #[test]
    fn armed_notify_for_bdf_returns_the_recorded_index() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        reset_devices();
        let target = bdf(3);

        // No entry naming the BDF — the armed leg is absent.
        assert_eq!(armed_notify_for_bdf(target), None);

        let mut fixture = create_mock_device();
        fixture.bdf = target;
        let handle = register_device(
            fixture,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target,
        )
        .expect("register virtio device");

        // Registered but never armed — still absent.
        assert_eq!(armed_notify_for_bdf(target), None);

        mark_queue_armed_indexed(handle, 0x44, 7).expect("arm queue 7");
        let (bar, notify_off, queue_idx, bar_len) =
            armed_notify_for_bdf(target).expect("armed leg present");
        assert_eq!(notify_off, Some(0x44), "the doorbell surface verbatim");
        assert_eq!(queue_idx, 7, "the arm-time index reaches the reader");
        assert_eq!(with_entry(handle, |e| e.bar_phys), Some(bar));
        assert_eq!(
            with_entry(handle, |e| e.bar_len),
            Some(bar_len),
            "the grant bound rides the one-hold snapshot"
        );

        // A second active entry on a different index keeps its own
        // record — the reader returns the armed entry's own index.
        let target2 = bdf(4);
        let mut fixture2 = create_mock_device();
        fixture2.bdf = target2;
        let handle2 = register_device(
            fixture2,
            create_mock_authority(),
            create_broker_mmio_grant(),
            target2,
        )
        .expect("register second device");
        mark_queue_armed(handle2, 0x50).expect("legacy arm");
        assert_eq!(
            armed_notify_for_bdf(target2).map(|t| t.2),
            Some(0),
            "the queue-0 provenance writer records index 0"
        );
        assert_eq!(
            armed_notify_for_bdf(target).map(|t| t.2),
            Some(7),
            "the indexed record is per-entry, never torn"
        );

        reset_devices();
    }

    /// (i) — structural: the index is recorded at arm time and reaches
    /// the reader's signature. The entry carries `armed_queue_idx`
    /// written verbatim by `mark_queue_armed_indexed`; the pinned
    /// `mark_queue_armed` signature survives as the queue-0 delegate;
    /// `armed_notify_for_bdf`'s return carries the index; and the
    /// door-side plumbing threads the SETUP_QUEUE rsi through
    /// `setup_queue_epilogue` to the indexed writer.
    #[test]
    fn armed_index_recorded_at_arm_and_carried_in_signature() {
        let handoff = read_anchor(HANDOFF_RS);
        for needle in [
            "pub armed_queue_idx: u16",
            "pub fn mark_queue_armed_indexed(",
            "entry.armed_queue_idx = queue_idx;",
            "pub fn armed_notify_for_bdf(bdf: Bdf) -> Option<(u64, Option<u64>, u16, u64)>",
            "slot.armed_queue_idx",
            // the pinned legacy writer survives verbatim — queue-0 delegate
            "pub fn mark_queue_armed(handle: u64, notify_offset: u64)",
            "mark_queue_armed_indexed(handle, notify_offset, 0)",
        ] {
            assert!(
                handoff.contains(needle),
                "virtio/handoff.rs missing `{needle}`"
            );
        }

        // The door-side plumbing: the SETUP_QUEUE rsi reaches the
        // epilogue, and the epilogue arms through the indexed writer.
        let sys = flat(&read_anchor(SYSCALL_MOD_RS));
        // Re-aim (a-sys-corr): F-SYS-1-3 — the door now hands the
        // decoded `queue_idx` local (u16::try_from), not frame.rsi
        // verbatim, to the epilogue.
        for needle in [
            "setup_queue_epilogue(cap.object_ref,notify_off,queue_idx)",
            "fnsetup_queue_epilogue(handle:u64,notify_off:u64,queue_idx:u16)",
            "mark_queue_armed_indexed(handle,notify_off,queue_idx)",
        ] {
            assert!(
                sys.contains(needle),
                "syscall/mod.rs missing `{needle}`"
            );
        }
    }

    /// (i) — structural: both deterministic fault-probe legs doorbell
    /// the returned/recorded index inside the grant window, never the
    /// unconditional 0 — the drain's program arm (`notify_queue(bar,
    /// notify_off, queue_idx, bar_len)`) and `revoke_device`
    /// (`notify_queue(bar_phys, notify_off, queue_idx, bar_len)`); the
    /// provability refusal keeps its typed shape on the widened tuple
    /// (`Some((_bar, None, _, _))`).
    #[test]
    fn probe_legs_doorbell_the_armed_index_not_zero() {
        let iommu = flat(&read_anchor(IOMMU_MOD));
        for needle in [
            "Some((bar,Some(notify_off),queue_idx,bar_len))=>{Some((bar,notify_off,queue_idx,bar_len))",
            "Some((_bar,None,_,_))=>returnErr(IommuError::UnsafeToEnable),",
            "crate::virtio::transport::mmio::notify_queue(bar,notify_off,queue_idx,bar_len)",
        ] {
            assert!(iommu.contains(needle), "iommu/mod.rs missing `{needle}`");
        }
        assert!(
            !iommu.contains("notify_queue(bar,notify_off,0)"),
            "the queue-0-unconditional doorbell is closed"
        );

        let handoff = read_anchor(HANDOFF_RS);
        let flat_h = flat(&handoff);
        assert!(
            flat_h.contains(
                "crate::virtio::transport::mmio::notify_queue(bar_phys,notify_off,queue_idx,bar_len)"
            ),
            "revoke_device's probe must doorbell the recorded index"
        );
        assert!(
            !flat_h.contains("notify_queue(bar_phys,notify_off,0)"),
            "the queue-0-unconditional doorbell is closed"
        );
    }

    /// (ii)–(iv) — the carries table names the 37.6 dispositions
    /// verbatim: the n-35 findings row re-dispositioned (n-35-1 landed
    /// at 37.6; n-35-2 stays the fail-closed terminal pinned at 37.3;
    /// n-35-3 the recorded posture); m-35-1..3 landed at 36.6; the
    /// claim-window/claim-span debt landed at 36.2; every row keeps a
    /// marked non-empty disposition and the table stays 17 rows (the
    /// §4.6 owner-notification row standalone per DQ-37-2(a)).
    #[test]
    fn carries_table_records_the_37_6_dispositions() {
        let plan = read_anchor("PLAN-PHASE37.md");
        let carries = plan
            .split("## Carries")
            .nth(1)
            .expect("PLAN-PHASE37.md missing the carries section")
            .split("## Design questions")
            .next()
            .expect("carries section unterminated");

        let mut rows = 0usize;
        for line in carries.lines() {
            if !line.starts_with("| ") || line.starts_with("| G")
                || line.starts_with("| Deferral") || line.starts_with("| plat-") || line.starts_with("| pci-") || line.starts_with("| plat-") || line.starts_with("| G")
                || line.starts_with("|---")
            {
                continue;
            }
            rows += 1;
            let cells: Vec<&str> = line.split('|').collect();
            assert!(
                cells.len() >= 5,
                "carries row has no disposition cell: {line}"
            );
            let disposition = cells[3].trim();
            assert!(
                disposition.starts_with("**") && disposition.len() > 4,
                "carries row lacks a marked disposition: {line}"
            );
        }
        assert_eq!(rows, 17, "carries table row count drifted: {rows}");

        let n35 = carries
            .lines()
            .find(|l| l.contains("n-35-1..3"))
            .expect("missing the n-35 findings row");
        for needle in [
            "landed at 37.6",
            "armed_notify_for_bdf",
            "armed_queue_idx",
            "n-35-2",
            "fail-closed",
            "pinned at 37.3",
            "n-35-3",
        ] {
            assert!(
                n35.contains(needle),
                "n-35 findings row missing `{needle}`"
            );
        }

        let m35 = carries
            .lines()
            .find(|l| l.contains("m-35-1..3"))
            .expect("missing the m-35 findings row");
        assert!(
            m35.contains("Landed at 36.6"),
            "m-35 findings row must record landed at 36.6 verbatim"
        );

        let claim = carries
            .lines()
            .find(|l| l.contains("Claim-window"))
            .expect("missing the claim-window/claim-span row");
        assert!(
            claim.contains("36.2"),
            "claim-window/claim-span row must record landed at 36.2 verbatim"
        );
    }

    /// The ledger row landed at the plan-table END — after 37.5,
    /// before 37-rev and Sign-off — and names the lane's surfaces.
    #[test]
    fn plan_ledger_row_37_6_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE37.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE37.md missing the ledger section");
        let i5 = ledger.find("| 37.5 |").expect("missing the 37.5 row");
        let i6 = ledger.find("| 37.6 |").expect("missing the 37.6 row");
        assert!(i6 > i5, "37.6 must land after 37.5 — append at END");
        let irev = ledger.find("| 37-rev |").expect("missing the 37-rev row");
        assert!(i6 < irev, "37.6 row must precede 37-rev");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(irev < sign, "37-rev row must precede Sign-off");
        for needle in [
            "n-35-1",
            "armed_notify_for_bdf",
            "armed_queue_idx",
            "r37_6",
            "kernel/logs/solo-integration/r37-6-dispositions.cmd.txt",
            "`phase37 37.6:`",
        ] {
            assert!(ledger.contains(needle), "37.6 ledger row missing `{needle}`");
        }
    }
}
