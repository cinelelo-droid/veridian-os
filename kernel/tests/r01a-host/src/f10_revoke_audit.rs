//! F-10 phase 1 — `SYS_CNODE_REVOKE` audit-log mode.
//!
//! docs/hark-security-findings-c3073c1.md §F-10 stages the REVOKE-right
//! check. Phase 1 (this suite) pins, on the REAL `CapabilitySpace`:
//!   * the would-refuse predicate is exactly "target cap lacks
//!     `CapRights::REVOKE`" (the check phase 3 will flip on);
//!   * a revoke the check would refuse is RECORDED (type, rights, badge,
//!     CDT depth, slot, root) and still SUCCEEDS with the same sweep —
//!     no behaviour change;
//!   * originals and REVOKE-bearing mints record nothing; error paths
//!     (empty / out-of-range / stale) record nothing (they fail today
//!     and would fail tomorrow — not a semantic difference);
//!   * the serial line is deduped per (root, slot, type, rights, depth);
//!   * source pins: the audit sits after the generation check and before
//!     `cdt.revoke`, and never returns early.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        f10_emit, f10_revoke_audit_counts, f10_summary_tick, f10_would_refuse, CapabilitySpace, RevokeAudit,
        CAP_SPACE,
    };
    use crate::mm::pmm::PMM;
    use crate::MutexGuard;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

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
            size: 0x40_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Fresh global cap space, root CNode (radix 6) with its self cap at
    /// slot 0 (the CNode cptr the mint/copy helpers deposit through).
    fn fresh_space() -> (MutexGuard<'static, CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        crate::cap::space::drain_ipc_wakes();
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = CAP_SPACE.lock();
        *space = EMPTY;
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(root, 0, Capability::new(CapType::CNode, CapRights::ALL, root))
            .expect("root self cap");
        (space, root)
    }

    fn revoke(space: &mut CapabilitySpace, root: u64, slot: u64) -> (Result<(bool, usize), &'static str>, Option<RevokeAudit>) {
        let mut audit = None;
        let r = space.revoke_cap_in_slot_audited(root, slot, &mut audit);
        (r, audit)
    }

    #[test]
    fn predicate_is_subtree_and_missing_revoke_bit() {
        for bits in 0u32..=0x1F {
            let cap = Capability::new(CapType::Endpoint, CapRights::from_bits(bits), 1);
            assert!(!f10_would_refuse(&cap, 0), "rights {bits:#x}: leaf delete never refused");
            for children in [1usize, 2, 64] {
                assert_eq!(
                    f10_would_refuse(&cap, children),
                    bits & 0x10 == 0,
                    "rights {bits:#x} children {children}: refuse iff REVOKE (0x10) absent"
                );
            }
        }
    }

    #[test]
    fn original_full_rights_cap_records_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        let (r, audit) = revoke(&mut space, root, 2);
        assert!(r.is_ok());
        assert_eq!(audit, None, "retype-shaped original carries REVOKE");
        assert!(space.test_slot_cap(root, 2).is_none(), "original removed as before");
    }

    #[test]
    fn leaf_mint_without_revoke_is_not_recorded() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::RW, 0x42)
            .expect("mint RW child");
        let child = space.test_slot_cap(root, 3).expect("child");
        assert!(!child.has_right(CapRights::REVOKE));

        let (r, audit) = revoke(&mut space, root, 3);
        // Option (b): a leaf self-delete is not a subtree revoke.
        assert_eq!(r, Ok((false, 0)));
        assert!(space.test_slot_cap(root, 3).is_none(), "child swept");
        assert!(space.test_slot_cap(root, 2).is_some(), "parent untouched");
        assert_eq!(audit, None, "leaf delete without REVOKE is allowed, not audited");
    }

    #[test]
    fn minted_cap_with_revoke_records_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::RW | CapRights::REVOKE, 0)
            .expect("mint RWV child");
        let (r, audit) = revoke(&mut space, root, 3);
        assert!(r.is_ok());
        assert_eq!(audit, None);
    }

    #[test]
    fn copy_of_reduced_cap_inherits_the_gap() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::READ | CapRights::GRANT, 0)
            .expect("mint RG");
        space.test_copy_cap(root, 3, 0, 4).expect("copy RG");
        let (r, audit) = revoke(&mut space, root, 4);
        assert!(r.is_ok());
        assert_eq!(audit, None, "leaf copy: self-delete, not audited");
    }

    #[test]
    fn reduced_cap_with_live_descendants_reports_subtree_size() {
        // A REVOKE-less cap WITH live descendants: a true subtree revoke
        // (swept > 1) — the case phase 3 must refuse even under a
        // Delete/Revoke split.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::READ | CapRights::GRANT, 0)
            .expect("mint RG");
        space.test_copy_cap(root, 3, 0, 4).expect("copy RG");
        let (before_checked, before_refuse) = f10_revoke_audit_counts();
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Ok((false, 0)));
        let rec = audit.expect("subtree revoke without REVOKE recorded");
        assert_eq!(rec.root_cnode, root);
        assert_eq!(rec.slot, 3);
        assert_eq!(rec.cap_type, CapType::Notification);
        assert_eq!(rec.rights, (CapRights::READ | CapRights::GRANT).bits());
        assert!(rec.cdt_depth >= 1, "minted cap is a derived CDT node");
        assert_eq!(rec.live_children, 1, "one live copy");
        let (after_checked, after_refuse) = f10_revoke_audit_counts();
        assert!(after_checked > before_checked);
        assert!(after_refuse > before_refuse);
        assert!(space.test_slot_cap(root, 4).is_none(), "descendant swept as before");
        assert!(space.test_slot_cap(root, 2).is_some(), "original untouched");
    }

    #[test]
    fn revoking_parent_sweeps_reduced_child_without_recording_it() {
        // The audit is about the TARGET cap only: a full-rights parent
        // revoke that sweeps a REVOKE-less descendant is not a refusal.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::RW, 0)
            .expect("mint RW");
        let (r, audit) = revoke(&mut space, root, 2);
        assert!(r.is_ok());
        assert_eq!(audit, None);
        assert!(space.test_slot_cap(root, 3).is_none(), "descendant swept as before");
    }

    #[test]
    fn error_paths_record_nothing() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let (r, audit) = revoke(&mut space, root, 9);
        assert_eq!(r, Err("target slot is empty"));
        assert_eq!(audit, None);
        let (r, audit) = revoke(&mut space, root, 1 << 20);
        assert_eq!(r, Err("target slot out of range"));
        assert_eq!(audit, None);
        // A REVOKE-less cap with no CDT node fails today (no CDT node)
        // before the audit — same outcome under phase 3.
        space
            .test_raw_insert_cap(root, 5, Capability::new(CapType::Endpoint, CapRights::RW, 1))
            .expect("raw insert");
        let (r, audit) = revoke(&mut space, root, 5);
        assert!(r.is_err());
        assert_eq!(audit, None);
    }

    #[test]
    fn plain_and_audited_entry_points_agree() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::RW, 0)
            .expect("mint");
        space
            .test_mint_cap(root, 2, 0, 4, CapRights::RW, 0)
            .expect("mint");
        let plain = space.revoke_cap_in_slot(root, 3);
        let (audited, _) = revoke(&mut space, root, 4);
        assert_eq!(plain, audited, "audit out-param changes no result");
    }

    #[test]
    fn public_free_fn_still_succeeds_on_would_refuse() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (root, root_cap) = {
            let (mut space, root) = fresh_space();
            space.test_create_notification(root, 2).expect("notification");
            space
                .test_mint_cap(root, 2, 0, 3, CapRights::READ, 0)
                .expect("mint R");
            space.test_copy_cap(root, 3, 0, 4).expect("copy R");
            (root, space.test_slot_cap(root, 0).expect("root cap"))
        };
        let (_, before) = f10_revoke_audit_counts();
        assert_eq!(crate::cap::space::revoke_cap_in_slot(&root_cap, 3), Ok((false, 0)));
        let (_, after) = f10_revoke_audit_counts();
        assert!(after > before, "free fn path counted the would-refuse");
        let space = CAP_SPACE.lock();
        assert!(space.test_slot_cap(root, 3).is_none());
    }

    #[test]
    fn emit_is_deduped_per_key() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::cap::space::f10_reset_audit_for_test();
        let rec = RevokeAudit {
            root_cnode: 0xF10,
            slot: 7,
            cap_type: CapType::Frame,
            rights: CapRights::RW.bits(),
            badge: 0,
            cdt_depth: 1,
            live_children: 1,
        };
        assert!(f10_emit(&rec, None), "first sighting logs");
        assert!(!f10_emit(&rec, None), "repeat is counter-only");
        let other = RevokeAudit { slot: 8, ..rec };
        assert!(f10_emit(&other, Some(3)), "a new slot logs");
    }

    #[test]
    fn summary_line_is_log2_bounded() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::cap::space::f10_reset_audit_for_test();
        assert!(!f10_summary_tick(), "nothing checked yet");
        let (mut space, root) = fresh_space();
        let mut lines = 0;
        for _ in 0..20u64 {
            space.test_create_notification(root, 2).expect("notification");
            let _ = space.revoke_cap_in_slot(root, 2).expect("revoke");
            if f10_summary_tick() {
                lines += 1;
            }
        }
        // checked = 1..=20 -> lines at 1, 2, 4, 8, 16.
        assert_eq!(lines, 5, "one line per power of two");
    }

    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[test]
    fn audit_sits_between_generation_check_and_cdt_revoke_and_never_returns() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/cap/space.rs"
        ))
        .expect("read space.rs");
        let f = flat(&src);
        let start = f
            .find("pub(crate)fnrevoke_cap_in_slot_audited(")
            .expect("audited fn");
        let body = &f[start..];
        let gen_at = body.find("if!cdt.is_valid_at(cdt_node,cdt_gen)").expect("gen check");
        let audit = body.find("iff10_would_refuse(&target_cap,live_children)").expect("audit check");
        let revoke = body.find("cdt.revoke(cdt_node);").expect("cdt revoke");
        assert!(gen_at < audit && audit < revoke, "order: gen-check -> audit -> revoke");
        let window = &body[audit..revoke];
        assert!(!window.contains("return"), "phase 1 never refuses");
        // The plain entry point delegates — no second copy of the logic.
        assert!(f.contains("self.revoke_cap_in_slot_audited(root_cnode_id,target_cptr,&mutNone)"));
    }
}
