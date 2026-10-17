//! LANE-09 (memory-mm) — teardown UAF regressions.
//!
//! Two defects closed on this lane:
//!
//! 1. `destroy_vspace` returned `Err("huge leaf in user half")` from
//!    INSIDE the destructive walk — after earlier leaf/table frames had
//!    already been PMM-freed (vmm.rs, pre-fix ~1029-1093). The VSpace
//!    stayed registered with freed-but-present entries: a `delete_thread`
//!    live-VSpace stack walk or a `destroy_vspace` retry walked freed
//!    tables (UAF) and double-freed every reclaimed frame. Fix:
//!    `user_half_teardown_check` validates the whole user half BEFORE
//!    the first free — `Err` now leaves the address space intact.
//!
//! 2. `release_provisioned_user_stack` (helpers.rs) and the
//!    `SYS_TCB_CONFIGURE` auto-provision path (mod.rs) operated on
//!    VSpaces the registry already considers dead — the reaper window
//!    between `destroy_vspace` and `delete_thread`. Unmap of a freed
//!    tree is UAF; the stack free double-frees. Both now refuse on a
//!    refused `pin_vspace_walk(root)` — the L13-2 held liveness claim
//!    that subsumes the NEW-2 `vspace_is_registered` rule
//!    `delete_thread` already applies (a refused pin means dead,
//!    mid-teardown, or saturated — all leak-safe to skip).
//!
//! Production page-table derefs and the syscall dispatch body are not
//! compiled on host. These tests mirror the new semantics with the real
//! `vspace_is_registered`/PMM-free-log model and pin the production
//! wiring by source so the mirrors cannot silently drift.
//! Software-model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::space::CapabilitySpace;
    use crate::mm::address::{PhysAddr, VirtAddr};
    use crate::mm::pmm::PMM;
    use crate::mm::vmm::{self, PageTableManager};
    use crate::sched::scheduler;
    use std::collections::BTreeSet;

    use crate::test_sync::SHARED_STATE as TEST_LOCK;

    fn fresh_space() -> Box<CapabilitySpace> {
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        scheduler::reset_pending_exits();
        vmm::reset_vspaces();
        PMM.lock().reset();
        Box::new(EMPTY)
    }

    /// NEW-3 mirror of the post-fix `release_provisioned_user_stack`
    /// (`kernel/src/syscall/helpers.rs`): a dead VSpace refuses BOTH the
    /// unmap and the free — the stack leaf already died with its tables.
    /// Mutation criterion: drop the `vspace_is_registered` early return
    /// and the dead-VSpace case below frees the stack a second time.
    fn model_release_provisioned_user_stack(
        vspace_root: PhysAddr,
        stack_phys: PhysAddr,
        stack_va: u64,
    ) {
        if vspace_root != PhysAddr::ZERO && !vmm::vspace_is_registered(vspace_root) {
            return;
        }
        if vspace_root != PhysAddr::ZERO && stack_va != 0 {
            let mut pt = PageTableManager::new_for_process(vspace_root);
            let _ = pt.unmap_page(VirtAddr::new(stack_va));
        }
        let _ = PMM.lock().free(stack_phys, 0);
    }

    /// Mirror of the post-fix `destroy_vspace` contract: an eligibility
    /// failure is decided BEFORE any frame is freed. `corrupt` stands in
    /// for "a huge leaf exists in the user half" — the flat model has no
    /// page-table internals, so the pin test below asserts the same
    /// ordering in the real nested walk.
    fn model_destroy_vspace_checked(
        root: PhysAddr,
        space: &mut CapabilitySpace,
        corrupt: &BTreeSet<u64>,
    ) -> Result<(), &'static str> {
        if corrupt.contains(&root.as_u64()) {
            return Err("huge leaf in user half (unsupported)");
        }
        vmm::destroy_vspace(root, space);
        Ok(())
    }

    /// Defect-1 primary: a teardown-ineligible VSpace must fail with
    /// EVERY frame still owned — no leaf free, no table free, registry
    /// record and translations intact. Mutation criterion: run the
    /// eligibility check inside the destructive walk and the already-
    /// reclaimed frames show up in the free log.
    #[test]
    fn ineligible_vspace_fails_without_freeing_anything() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let vspace = PhysAddr::new(0x0303_0000);
        let leaf_a = PhysAddr::new(0x0090_0000);
        let leaf_b = PhysAddr::new(0x0090_1000);
        vmm::register_vspace(vspace, crate::cap::capability::OWNER_ROOT_NONE);
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.map_page(VirtAddr::new(0x0000_0040_0000), leaf_a);
        pt.map_page(VirtAddr::new(0x0000_0040_1000), leaf_b);

        let mut corrupt = BTreeSet::new();
        corrupt.insert(vspace.as_u64());

        let _ = PMM.lock().take_free_log();
        let result = model_destroy_vspace_checked(vspace, &mut space, &corrupt);
        assert_eq!(result, Err("huge leaf in user half (unsupported)"));

        let log = PMM.lock().take_free_log();
        assert!(
            log.is_empty(),
            "an ineligible VSpace must fail with nothing freed — {log:?}"
        );
        assert!(
            vmm::vspace_is_registered(vspace),
            "the VSpace record stays — the address space is intact"
        );
        assert_eq!(
            PageTableManager::new_for_process(vspace).translate(VirtAddr::new(0x0000_0040_0000)),
            Some(leaf_a),
            "leaves still translate — no destructive step ran"
        );

        // Once the corruption is resolved the same destroy completes —
        // proving the early refusal didn't strand partial state.
        corrupt.clear();
        model_destroy_vspace_checked(vspace, &mut space, &corrupt).expect("destroy");
        assert!(!vmm::vspace_is_registered(vspace));
    }

    /// Defect-2 primary (reaper window): after `destroy_vspace`, a late
    /// stack release must not unmap freed tables or double-free the stack
    /// frame — `delete_thread` already skips; the syscall-side release
    /// helper skipped nothing.
    #[test]
    fn release_stack_on_dead_vspace_never_unmaps_or_frees() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut space = fresh_space();

        let vspace = PhysAddr::new(0x0304_0000);
        let stack_phys = PhysAddr::new(0x0091_0000);
        let stack_va = 0x0000_7F20_0000u64;
        vmm::register_vspace(vspace, crate::cap::capability::OWNER_ROOT_NONE);
        let mut pt = PageTableManager::new_for_process(vspace);
        pt.map_page(VirtAddr::new(stack_va), stack_phys);

        // Reaper order: destroy_vspace frees the stack leaf once, then a
        // stale release runs — it must do NOTHING.
        vmm::destroy_vspace(vspace, &mut space);
        let _ = PMM.lock().take_free_log();
        model_release_provisioned_user_stack(vspace, stack_phys, stack_va);
        let log = PMM.lock().take_free_log();
        assert!(
            !log.iter().any(|(addr, _, _)| *addr == stack_phys),
            "dead-VSpace release must not free the stack again — {log:?}"
        );

        // Complement: a LIVE VSpace keeps the old path — unmap + free,
        // exactly once.
        let vspace2 = PhysAddr::new(0x0305_0000);
        let stack2 = PhysAddr::new(0x0092_0000);
        let stack2_va = 0x0000_7F30_0000u64;
        vmm::register_vspace(vspace2, crate::cap::capability::OWNER_ROOT_NONE);
        PageTableManager::new_for_process(vspace2)
            .map_page(VirtAddr::new(stack2_va), stack2);
        let _ = PMM.lock().take_free_log();
        model_release_provisioned_user_stack(vspace2, stack2, stack2_va);
        let log = PMM.lock().take_free_log();
        assert_eq!(
            log.iter().filter(|(addr, _, _)| *addr == stack2).count(),
            1,
            "live-VSpace release frees the stack once — {log:?}"
        );
        assert!(
            PageTableManager::new_for_process(vspace2)
                .translate(VirtAddr::new(stack2_va))
                .is_none(),
            "live-VSpace release unmaps the stack VA"
        );
    }

    /// Defect-2 complement: the TCB_CONFIGURE auto-provision path must
    /// refuse before touching a dead VSpace's tables. The mirror is the
    /// guard itself — the pin below proves it sits in the real arm.
    #[test]
    fn tcb_configure_model_refuses_dead_vspace() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _space = fresh_space();
        let dead_vspace = PhysAddr::new(0x0306_0000);
        assert!(
            !vmm::vspace_is_registered(dead_vspace),
            "never-registered root is dead by the NEW-2 model"
        );
        // The production guard: `!vspace_is_registered(vspace_root)` →
        // u64::MAX before any PMM allocation or page-table edit.
        let _ = PMM.lock().take_free_log();
        let refused = !vmm::vspace_is_registered(dead_vspace);
        assert!(refused, "auto-provision into a dead VSpace must refuse");
    }

    /// Source gate for all three production fixes — asserts ordering
    /// inside the real bodies so the mirrors cannot drift:
    ///
    /// * `destroy_vspace` runs `user_half_teardown_check` BEFORE the
    ///   first `pmm.lock().free`, and the check helper contains the
    ///   PS-bit tests and no `free` of its own.
    /// * `release_provisioned_user_stack` pins the VSpace
    ///   (`pin_vspace_walk` — the L13-2 held liveness claim that
    ///   subsumes the bare `vspace_is_registered` read) BEFORE
    ///   `unmap_page` and the stack `PMM.lock().free`.
    /// * The `SYS_TCB_CONFIGURE` arm pins the VSpace
    ///   BEFORE the auto-provision `pmm.allocate(0)` and before
    ///   `configure_user_thread`.
    ///
    /// Mutation criterion: revert any guard (revert to mid-walk Err,
    /// drop either pin, or regress to a bare `vspace_is_registered`
    /// check) and these assertions fail even though the model tests
    /// still pass.
    #[test]
    fn teardown_uaf_production_wiring_is_pinned_by_source() {
        // ── vmm.rs: validate-then-destroy ────────────────────────────
        // Working copies may carry CRLF endings (core.eol=lf stores LF);
        // normalize so line-anchored patterns match either way.
        let vmm_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/mm/vmm.rs"
        ))
        .expect("read mm/vmm.rs")
        .replace("\r\n", "\n");

        let check_fn = vmm_src
            .find("unsafe fn user_half_teardown_check")
            .expect("user_half_teardown_check exists");
        let fn_end = vmm_src[check_fn..]
            .find("\n}\n")
            .map(|i| check_fn + i)
            .expect("check fn body");
        let check_body = &vmm_src[check_fn..fn_end];
        assert!(
            check_body.contains("PTE_PS_BIT"),
            "the pre-scan must test the PS bit at each level"
        );
        assert!(
            check_body.matches("PTE_PS_BIT").count() >= 3,
            "PML4E + PDPTE + PDE levels must all be checked"
        );
        assert!(
            !check_body.contains(".free("),
            "the pre-scan is read-only — it frees nothing"
        );

        let dv = vmm_src.find("pub fn destroy_vspace").expect("destroy_vspace");
        let dv_window = &vmm_src[dv..(dv + 14000).min(vmm_src.len())];
        let precheck = dv_window
            .find("user_half_teardown_check(root)")
            .expect("destroy_vspace must call the pre-scan");
        let first_free = dv_window
            .find("pmm.lock().free")
            .expect("first PMM free in the walk");
        assert!(
            precheck < first_free,
            "validation must run before the first free — an Err leaves \
             the VSpace fully intact"
        );

        // ── helpers.rs: dead-VSpace guard before unmap+free ──────────
        let helpers_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/helpers.rs"
        ))
        .expect("read syscall/helpers.rs")
        .replace("\r\n", "\n");
        let rel = helpers_src
            .find("fn release_provisioned_user_stack")
            .expect("release_provisioned_user_stack");
        let rel_window = &helpers_src[rel..(rel + 3000).min(helpers_src.len())];
        // L13-2: the dead-VSpace guard is now a held walk pin — it
        // subsumes the liveness read AND keeps the tables live across
        // the unmap below (the bare check went stale at lock drop).
        let guard = rel_window
            .find("pin_vspace_walk")
            .expect("dead-VSpace liveness check (walk pin)");
        let unmap = rel_window.find("unmap_page").expect("stack unmap");
        let free = rel_window
            .find("PMM.lock().free(stack_phys")
            .expect("stack free");
        assert!(
            guard < unmap && guard < free,
            "the liveness check must precede both the table walk and the \
             stack free"
        );

        // ── mod.rs: TCB_CONFIGURE refuses a dead resolved VSpace ─────
        let mod_src = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../src/syscall/mod.rs"
        ))
        .expect("read syscall/mod.rs")
        .replace("\r\n", "\n");
        let arm_start = mod_src
            .find("SYS_TCB_CONFIGURE =>")
            .expect("SYS_TCB_CONFIGURE arm");
        let arm_end = mod_src[arm_start..]
            .find("SYS_TCB_START =>")
            .map(|i| arm_start + i)
            .expect("next syscall arm");
        let arm = &mod_src[arm_start..arm_end];
        // L13-2: the arm's liveness check is a held walk pin spanning
        // stack provisioning AND the TCB adoption — strictly stronger
        // than the bare `vspace_is_registered` read it replaces.
        let live = arm
            .find("pin_vspace_walk")
            .expect("VSpace liveness check in the arm (walk pin)");
        let provision = arm
            .find("pmm.allocate(0)")
            .expect("auto-provision frame allocation");
        let configure = arm
            .find("configure_user_thread(")
            .expect("configure_user_thread call");
        assert!(
            live < provision && live < configure,
            "the liveness check must precede stack provisioning and the \
             vspace adoption"
        );
    }
}
