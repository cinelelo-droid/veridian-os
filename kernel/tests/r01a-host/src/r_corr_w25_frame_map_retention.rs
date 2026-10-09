//! F-FRAME-RET-1: refused installs pin data independently of success records.
//! Production-body replay plus real CapabilitySpace classifier/orphan checks.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{CapabilitySpace, PinReason};
    use crate::cap::untyped::UntypedMemory;
    use crate::mm::address::PhysAddr;
    use crate::mm::pmm::PMM;
    use crate::source_pins::{read_anchor, repo_root};
    use crate::HARNESS_TEST_LOCK;
    use std::process::Command;
    use std::sync::OnceLock;

    fn run() -> &'static str {
        static RESULT: OnceLock<String> = OnceLock::new();
        RESULT.get_or_init(|| {
            let root = repo_root();
            let output = Command::new("python3")
                .arg(root.join("kernel/tests/r01a-host/fixtures/drive-frame-map-retention.py"))
                .arg(&root)
                .arg(root.join("target/frame-map-retention-host"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .expect("live production-body frame driver");
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                output.status.success(),
                "production-body drive failed:\n{text}"
            );
            text
        })
    }

    fn cases(names: &[&str]) {
        for name in names {
            assert!(
                run().contains(&format!("test {name} ... ok")),
                "missing {name}"
            );
        }
    }

    #[test]
    fn all_seven_map_error_hooks_keep_backing_after_timeout() {
        cases(&[
            "frame_4k_timeout_pins_data",
            "frame_2m_timeout_pins_data",
            "vspace_frame_4k_timeout_pins_data",
            "vspace_frame_2m_timeout_pins_data",
            "shared_frame_4k_timeout_pins_data",
            "shared_frame_2m_timeout_pins_data",
            "shared_frame_1g_timeout_pins_data",
            "iomem_slot_also_retains_unproven_map",
            "partial_walk_oom_timeout_retains_data",
        ]);
    }

    #[test]
    fn pin_survives_record_removal_root_tombstones_and_repeated_errors() {
        cases(&[
            "destroyed_registry_cannot_clear_quarantine",
            "unregistered_root_cannot_clear_quarantine",
            "carved_child_survives_refused_map",
            "later_success_and_record_removal_do_not_clear_quarantine",
            "repeated_errors_keep_one_pin_and_no_mapping_records",
            "stale_handle_never_reclaims_quarantined_successor",
        ]);
    }

    #[test]
    fn safe_refusals_success_and_ack_policy_remain_explicit() {
        cases(&[
            "safe_allocation_refusal_preserves_reclaim",
            "partial_walk_oom_ack_preserves_reclaim",
            "existing_large_leaf_refusal_preserves_neighbor_and_reclaim",
            "success_keeps_normal_record_and_reclaims_on_ack",
            "legacy_shootdown_error_retains_conservatively_after_rollback_ack",
        ]);
        assert!(run().contains("20 passed; 0 failed"));
    }

    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        let info = Box::leak(Box::new(crate::BootInfo {
            memory_map: crate::MemoryMap::empty(),
            framebuffer: None,
        }));
        info.memory_map.add_region(crate::MemoryRegion {
            start: 0xa0_0000,
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe { crate::BOOT_INFO = Some(info) };
        CDT.lock().init(2048);
        PMM.lock().reset();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root");
        let handle = space.test_handle_for(CapType::CNode, root).unwrap();
        space
            .test_insert_cap(
                root,
                0,
                Capability::for_object(CapType::CNode, CapRights::ALL, handle),
            )
            .unwrap();
        (space, root)
    }

    #[test]
    fn real_frame_classifier_fails_closed_and_is_monotonic() {
        let _guard = HARNESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        for (i, error) in [
            "physical address is not page-aligned",
            "user page may not map into the kernel half",
            "present 1 GiB PDPT leaf (unsupported)",
            "2 MiB region already mapped",
            "page table OOM",
            "install journal exhausted",
            "virtual address is not 2 MiB-aligned",
            "physical address is not 2 MiB-aligned",
            "virtual address is not 1 GiB-aligned",
            "physical address is not 1 GiB-aligned",
            "1 GiB region already mapped",
        ]
        .into_iter()
        .enumerate()
        {
            let id = space.test_create_frame(root, i + 1).unwrap();
            let frame = space.frame_object_mut(id).unwrap();
            assert!(!frame.map_failure_quarantined());
            frame.note_map_failure(error);
            assert!(!frame.map_failure_quarantined(), "safe refusal {error}");
            frame.note_map_failure("future unknown map failure");
            assert!(frame.map_failure_quarantined());
            frame.note_map_failure(error);
            assert!(
                frame.map_failure_quarantined(),
                "safe refusal cleared earlier pin"
            );
            assert!(
                frame.clone().map_failure_quarantined(),
                "clone lost retention"
            );
        }
        let syscall = read_anchor("kernel/src/syscall/mod.rs");
        let start = syscall.find("const MAP_ERR_PROVEN_SAFE:").unwrap();
        let classifier = &syscall[start..syscall[start..].find("\n    ];").unwrap() + start];
        let space_source = read_anchor("kernel/src/cap/space.rs");
        let start = space_source
            .find("    pub(crate) fn note_map_failure(")
            .unwrap();
        let end = space_source[start..].find("\n    }").unwrap() + start;
        for line in classifier.lines().filter(|line| line.contains('"')) {
            let error = line.split('"').nth(1).unwrap();
            assert!(
                space_source[start..end].contains(error),
                "anonymous safe error omitted: {error}"
            );
        }
    }

    #[test]
    fn real_orphan_sweep_retains_carved_child_and_parent() {
        let _guard = HARNESS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let parent = space
            .alloc_untyped(UntypedMemory::new_owned(PhysAddr::new(0xa0_0000), 16, 4))
            .unwrap();
        space
            .test_insert_cap(
                root,
                1,
                Capability::for_object(CapType::Untyped, CapRights::ALL, parent),
            )
            .unwrap();
        let child = space
            .retype_into_slot(
                crate::cnode_h(&space, root),
                parent,
                CapRights::ALL,
                2,
                CapType::Frame,
                12,
                1,
                space.test_untyped_cap_edge(parent.id),
            )
            .unwrap();
        space
            .frame_object_mut(child.object_ref)
            .unwrap()
            .note_map_failure("map rollback invalidation unproven; table frames retained");
        let handle = space
            .test_handle_for(CapType::Frame, child.object_ref)
            .unwrap();
        assert_eq!(
            space.reclaim_pins(CapType::Frame, handle),
            Some(PinReason::UnprovenMap)
        );
        assert_eq!(
            space.reclaim_pins(CapType::Untyped, parent),
            Some(PinReason::UntypedChildren)
        );
        space.test_remove_cap(root, 1);
        space.test_remove_cap(root, 2);
        for _ in 0..3 {
            let report = space.orphan_sweep(usize::MAX);
            assert!(report.pinned >= 2);
            assert!(report.retained >= 2);
            assert!(space.frame_object(child.object_ref).is_some());
            assert!(space.untyped_object(parent.id).is_some());
            assert!(space.test_untyped_has_live_child(parent.id));
        }
        assert!(
            PMM.lock().take_free_log().is_empty(),
            "parent range was returned for reuse"
        );
        CapabilitySpace::test_set_orphan_work_pending(false);
    }

    #[test]
    fn records_name_exact_frozen_bodies_and_retention_limits() {
        let doc = read_anchor("docs/tracku/W25_FRAME_MAP_RETENTION.md");
        for field in [
            "F-FRAME-RET-1",
            "no recovery queue",
            "no hardware TLB claim",
        ] {
            assert!(doc.contains(field), "missing {field}");
        }
        let freeze = read_anchor("docs/ring0/ABI-FREEZE-1.0.md");
        let row = freeze
            .lines()
            .find(|line| line.starts_with("| w25-frame-map-retention |"))
            .expect("scoped body-hash amendment record");
        for field in [
            "kernel/src/syscall/mod.rs",
            "body SYS_FRAME_MAP",
            "body SYS_VSPACE_MAP_FRAME",
        ] {
            assert!(row.contains(field));
        }
        assert_eq!(
            read_anchor("TRACK-U-NATIVE-USERLAND.md")
                .lines()
                .filter(|line| line.starts_with("| w25-frame-map-retention |"))
                .count(),
            1
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/w25-frame-map-retention.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "SCOPE:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field));
        }
    }
}
