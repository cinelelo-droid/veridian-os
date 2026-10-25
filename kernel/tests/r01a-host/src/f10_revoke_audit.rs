//! F-10 — `SYS_CNODE_REVOKE` REVOKE-right check, option (b).
//!
//! docs/hark-security-findings-c3073c1.md §F-10. Phase 1 (49f3d203b) was
//! log-only; this suite pins the enforced rule on the REAL
//! `CapabilitySpace`:
//!   * the refusal predicate is exactly "target has live CDT descendants
//!     AND lacks `CapRights::REVOKE`" (`f10_subtree_revoke_refused`);
//!   * LEAF delete without REVOKE is allowed (the ADR-0005 WRITE-only
//!     self-TCB release in spawn_exit/hello, `validate_cnode_revoke`);
//!   * SUBTREE revoke without REVOKE is refused with
//!     `F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE`, before `cdt.revoke`: nothing
//!     is revoked or swept, the refusal is recorded;
//!   * SUBTREE revoke WITH REVOKE is allowed and sweeps the subtree;
//!   * kernel-internal CDT revokes (IPC deposit abort, CSpace teardown)
//!     are not gated;
//!   * source pins: check placement, early return before `cdt.revoke`,
//!     single call site, kernel-internal paths check-free, syscall arm
//!     routing unchanged.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability};
    use crate::cap::cdt::CDT;
    use crate::cap::space::{
        f10_emit, f10_revoke_audit_counts, f10_subtree_revoke_refused, f10_summary_tick,
        CapabilitySpace, RevokeAudit, CAP_SPACE, F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE,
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

    fn revoke(
        space: &mut CapabilitySpace,
        root: u64,
        slot: u64,
    ) -> (Result<(bool, usize), &'static str>, Option<RevokeAudit>) {
        let mut audit = None;
        let r = space.revoke_cap_in_slot_audited(root, slot, &mut audit);
        (r, audit)
    }

    const RG: CapRights = CapRights::from_bits(CapRights::READ.bits() | CapRights::GRANT.bits());

    /// Notification original at 2, REVOKE-less `rights` mint at 3, copy of
    /// the mint at 4 (copy needs GRANT, so `rights` must carry it).
    fn mint_with_copy(space: &mut CapabilitySpace, root: u64, rights: CapRights) {
        space.test_create_notification(root, 2).expect("notification");
        space.test_mint_cap(root, 2, 0, 3, rights, 0x42).expect("mint");
        space.test_copy_cap(root, 3, 0, 4).expect("copy of mint");
    }

    #[test]
    fn predicate_is_subtree_and_missing_revoke_bit() {
        for bits in 0u32..=0x1F {
            let cap = Capability::new(CapType::Endpoint, CapRights::from_bits(bits), 1);
            assert!(
                !f10_subtree_revoke_refused(&cap, 0),
                "rights {bits:#x}: leaf delete never refused"
            );
            for children in [1usize, 2, 64] {
                assert_eq!(
                    f10_subtree_revoke_refused(&cap, children),
                    bits & 0x10 == 0,
                    "rights {bits:#x} children {children}: refuse iff REVOKE (0x10) absent"
                );
            }
        }
    }

    #[test]
    fn original_full_rights_leaf_is_revoked() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        let (r, audit) = revoke(&mut space, root, 2);
        assert!(r.is_ok());
        assert_eq!(audit, None, "retype-shaped original carries REVOKE");
        assert!(space.test_slot_cap(root, 2).is_none(), "original removed");
    }

    /// Case 1: leaf without REVOKE -> allowed (self-delete).
    #[test]
    fn leaf_without_revoke_is_allowed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::RW, 0x42)
            .expect("mint RW child");
        let child = space.test_slot_cap(root, 3).expect("child");
        assert!(!child.has_right(CapRights::REVOKE));
        let (_, refused_before) = f10_revoke_audit_counts();
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Ok((false, 0)), "leaf delete without REVOKE allowed");
        assert_eq!(audit, None);
        assert!(space.test_slot_cap(root, 3).is_none(), "leaf removed");
        assert!(space.test_slot_cap(root, 2).is_some(), "parent untouched");
        let (_, refused_after) = f10_revoke_audit_counts();
        assert_eq!(refused_after, refused_before, "leaf delete is not a refusal");
    }

    /// The ADR-0005 self-TCB shape: WRITE-only TCB mint, leaf -> allowed.
    #[test]
    fn write_only_leaf_like_self_tcb_is_allowed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("object");
        space
            .test_mint_cap(root, 2, 0, 3, CapRights::WRITE, 0)
            .expect("WRITE-only mint");
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Ok((false, 0)));
        assert_eq!(audit, None);
    }

    #[test]
    fn leaf_copy_without_revoke_is_allowed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        mint_with_copy(&mut space, root, RG);
        let (r, audit) = revoke(&mut space, root, 4);
        assert!(r.is_ok(), "the copy is a leaf");
        assert_eq!(audit, None);
        assert!(space.test_slot_cap(root, 4).is_none());
        assert!(space.test_slot_cap(root, 3).is_some(), "the mint survives");
    }

    /// Case 2: subtree without REVOKE -> refused, nothing touched.
    #[test]
    fn subtree_without_revoke_is_refused_and_nothing_is_swept() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        mint_with_copy(&mut space, root, RG);
        let (checked_before, refused_before) = f10_revoke_audit_counts();
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE));
        let rec = audit.expect("refusal recorded");
        assert_eq!(rec.root_cnode, root);
        assert_eq!(rec.slot, 3);
        assert_eq!(rec.cap_type, CapType::Notification);
        assert_eq!(rec.rights, RG.bits());
        assert_eq!(rec.badge, 0x42);
        assert!(rec.cdt_depth >= 1, "minted cap is a derived CDT node");
        assert_eq!(rec.live_children, 1, "one live copy");
        assert!(space.test_slot_cap(root, 3).is_some(), "target kept");
        assert!(space.test_slot_cap(root, 4).is_some(), "descendant kept");
        assert!(space.test_slot_cap(root, 2).is_some(), "parent kept");
        // Edges still live: the refused revoke freed no CDT node.
        let t = space.test_slot_cap(root, 3).unwrap();
        let d = space.test_slot_cap(root, 4).unwrap();
        assert!(CDT.lock().is_valid_at(t.cdt_node, t.cdt_gen));
        assert!(CDT.lock().is_valid_at(d.cdt_node, d.cdt_gen));
        let (checked_after, refused_after) = f10_revoke_audit_counts();
        assert!(checked_after > checked_before);
        assert_eq!(refused_after, refused_before + 1);
        // Recovery: delete the leaf first, then the target is a leaf too.
        assert!(revoke(&mut space, root, 4).0.is_ok());
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Ok((false, 0)), "now a leaf: allowed");
        assert_eq!(audit, None);
    }

    /// Case 3: subtree WITH REVOKE -> allowed, subtree swept.
    #[test]
    fn subtree_with_revoke_is_allowed_and_sweeps() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        mint_with_copy(&mut space, root, RG | CapRights::REVOKE);
        let (r, audit) = revoke(&mut space, root, 3);
        assert_eq!(r, Ok((false, 0)));
        assert_eq!(audit, None);
        assert!(space.test_slot_cap(root, 3).is_none(), "target swept");
        assert!(space.test_slot_cap(root, 4).is_none(), "descendant swept");
        assert!(space.test_slot_cap(root, 2).is_some(), "parent untouched");
    }

    #[test]
    fn full_rights_parent_sweeps_reduced_subtree() {
        // The check is on the TARGET: a REVOKE-bearing parent revoke that
        // sweeps a REVOKE-less descendant subtree is allowed.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        mint_with_copy(&mut space, root, RG);
        let (r, audit) = revoke(&mut space, root, 2);
        assert!(r.is_ok());
        assert_eq!(audit, None);
        assert!(space.test_slot_cap(root, 3).is_none());
        assert!(space.test_slot_cap(root, 4).is_none());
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
        mint_with_copy(&mut space, root, RG);
        let plain = space.revoke_cap_in_slot(root, 3);
        let (audited, rec) = revoke(&mut space, root, 3);
        assert_eq!(plain, Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE));
        assert_eq!(plain, audited, "same verdict through both entries");
        assert!(rec.is_some());
    }

    #[test]
    fn public_free_fn_refuses_subtree_and_allows_leaf() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (root, root_cap) = {
            let (mut space, root) = fresh_space();
            mint_with_copy(&mut space, root, RG);
            (root, space.test_slot_cap(root, 0).expect("root cap"))
        };
        let (_, before) = f10_revoke_audit_counts();
        assert_eq!(
            crate::cap::space::revoke_cap_in_slot(&root_cap, 3),
            Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE)
        );
        let (_, after) = f10_revoke_audit_counts();
        assert_eq!(after, before + 1, "free fn path counted the refusal");
        assert_eq!(crate::cap::space::revoke_cap_in_slot(&root_cap, 4), Ok((false, 0)));
        assert_eq!(crate::cap::space::revoke_cap_in_slot(&root_cap, 3), Ok((false, 0)));
        let space = CAP_SPACE.lock();
        assert!(space.test_slot_cap(root, 3).is_none());
        assert!(space.test_slot_cap(root, 4).is_none());
    }

    /// Case 4a: kernel-internal — `abort_ipc_deposit` revokes the derived
    /// child of a REVOKE-less sender cap without any rights check.
    #[test]
    fn kernel_internal_ipc_abort_is_not_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        space.test_mint_cap(root, 2, 0, 3, RG, 7).expect("RG mint");
        let recv = space.test_create_cnode(6).expect("receiver CNode");
        space
            .test_insert_cap(recv, 0, Capability::new(CapType::CNode, CapRights::ALL, recv))
            .expect("receiver self cap");
        let recv_h = space.test_handle_for(CapType::CNode, recv).expect("receiver handle");
        let sender = space.test_slot_cap(root, 3).expect("sender cap");
        assert!(!sender.has_right(CapRights::REVOKE));
        let prepared = space
            .prepare_ipc_deposit(recv_h, &[Some(sender.clone()), None, None], 1)
            .expect("prepare");
        // Inside the window the sender cap has a live derived child, so a
        // USER revoke of it is a subtree revoke and is refused (fail-closed).
        assert_eq!(CDT.lock().live_child_count(sender.cdt_node), 1);
        assert_eq!(
            revoke(&mut space, root, 3).0,
            Err(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE)
        );
        // The kernel's own undo needs no right.
        space.abort_ipc_deposit(prepared);
        assert_eq!(CDT.lock().live_child_count(sender.cdt_node), 0, "derived child undone");
        assert!(space.test_slot_cap(root, 3).is_some(), "sender keeps its cap");
        assert!(space.test_slot_cap(recv, 16).is_none(), "nothing published");
        assert_eq!(revoke(&mut space, root, 3).0, Ok((false, 0)), "leaf again");
    }

    /// Case 4b: kernel-internal — CSpace teardown (`destroy_cspace` ->
    /// `reclaim_pass`) removes a REVOKE-less cap that has live descendants.
    #[test]
    fn kernel_internal_cspace_teardown_is_not_gated() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        space.test_create_notification(root, 2).expect("notification");
        let child = space.test_create_cnode(6).expect("child CNode");
        space
            .test_insert_cap(child, 0, Capability::new(CapType::CNode, CapRights::ALL, child))
            .expect("child self cap");
        // REVOKE-less mint into the child CSpace (slot 3) with a live
        // copy of it in the same CSpace (slot 4): 3 is a REVOKE-less cap
        // with live descendants inside the CSpace being torn down.
        space
            .test_insert_cap(root, 10, Capability::new(CapType::CNode, CapRights::ALL, child))
            .expect("root cap to child CNode");
        space.test_mint_cap(root, 2, 10, 3, RG, 0).expect("mint into child slot 3");
        space.test_remove_cap(root, 10);
        space.test_copy_cap(child, 3, 0, 4).expect("copy into child slot 4");
        let c3 = space.test_slot_cap(child, 3).expect("child mint");
        assert!(!c3.has_right(CapRights::REVOKE));
        assert_eq!(CDT.lock().live_child_count(c3.cdt_node), 1, "has a live descendant");
        space.destroy_cspace(child).expect("kernel teardown is not rights-gated");
        assert!(space.test_slot_cap(root, 2).is_some(), "original untouched");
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
        assert_eq!(lines, 5, "one line per power of two");
    }

    fn flat(s: &str) -> String {
        s.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn space_src() -> String {
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/cap/space.rs"))
            .expect("read space.rs")
    }

    /// Body of `fn <name>` up to the next top-level-in-impl `\n    }\n`.
    fn method_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let at = src.find(sig).unwrap_or_else(|| panic!("fn {sig}"));
        let rest = &src[at..];
        let end = rest.find("\n    }\n").unwrap_or_else(|| panic!("fn {sig} end"));
        &rest[..end]
    }

    #[test]
    fn check_sits_between_generation_check_and_cdt_revoke_and_refuses_first() {
        let f = flat(&space_src());
        let start = f.find("pub(crate)fnrevoke_cap_in_slot_audited(").expect("audited fn");
        let body = &f[start..];
        let gen_at = body.find("if!cdt.is_valid_at(cdt_node,cdt_gen)").expect("gen check");
        let count = body.find("letlive_children=cdt.live_child_count(cdt_node);").expect("child count");
        let check = body
            .find("iff10_subtree_revoke_refused(&target_cap,live_children)")
            .expect("refusal check");
        let refuse = body
            .find("returnErr(F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE);")
            .expect("typed refusal");
        let revoke = body.find("cdt.revoke(cdt_node);").expect("cdt revoke");
        assert!(
            gen_at < count && count < check && check < refuse && refuse < revoke,
            "order: gen-check -> child count -> check -> return Err -> cdt.revoke"
        );
        assert!(f.contains("self.revoke_cap_in_slot_audited(root_cnode_id,target_cptr,&mutNone)"));
        assert!(f.contains("live_children>0&&!cap.has_right(CapRights::REVOKE)"), "predicate body");
    }

    #[test]
    fn refusal_predicate_has_a_single_call_site() {
        let src = space_src();
        let calls = src.matches("f10_subtree_revoke_refused(").count();
        // definition + the one check in revoke_cap_in_slot_audited
        assert_eq!(calls, 2, "only the SYS_CNODE_REVOKE path is gated");
    }

    #[test]
    fn kernel_internal_revoke_paths_stay_check_free() {
        let src = space_src();
        for sig in [
            "pub(crate) fn abort_ipc_deposit(",
            "pub(crate) fn prepare_ipc_deposit(",
            "pub(crate) fn publish_ipc_deposit(",
            "fn move_cap_between_slots(",
            "fn reclaim_pass(",
        ] {
            let body = method_body(&src, sig);
            assert!(body.contains("revoke("), "{sig}: still revokes CDT nodes");
            assert!(!body.contains("f10_subtree_revoke_refused"), "{sig}: must not be gated");
            assert!(!body.contains("F10_ERR_SUBTREE"), "{sig}: must not refuse on REVOKE");
        }
    }

    #[test]
    fn syscall_arm_still_maps_any_err_to_u64_max() {
        let src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs");
        let f = flat(&src);
        let arm = &f[f.find("SYS_CNODE_REVOKE=>{").expect("arm")..];
        let arm = &arm[..arm.find("SYS_UNTYPED_RESET=>{").expect("next arm")];
        assert!(arm.contains("cap::space::revoke_cap_in_slot(&root,frame.rdi)"));
        assert!(arm.contains("Err(err)=>{crate::serial_println!(\"[SYSCALL]SYS_CNODE_REVOKE:{}\",err);u64::MAX}"));
    }
}
