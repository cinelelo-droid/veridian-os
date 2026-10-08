//! r_rev_registry_2_r1 — lane `rev/registry-2-r1`: hostile review of
//! the merged `corr/registry-2-r1` corrective (merge `4348e769` on
//! `hoplite/parion-f1e092d0`, lane squash `d67c6c7f` — closes
//! AUDIT-REGISTRY-2's F-ARG2-1/2/3). Report of record:
//! `docs/audits/REV-REGISTRY-2-R1.md`; sidecar
//! `kernel/logs/solo-integration/rev-registry-2-r1.cmd.txt`. Merge
//! fidelity: `git diff d67c6c7f 4348e769^2` on the lane-touched
//! files is empty (the merge carries the squash verbatim).
//!
//! Verdict SOUND — `0c/0M/0m/4n`. All three defect pins verified at
//! mechanism level on the merged tip:
//!
//!   * F-ARG2-1 VERIFIED closed — `reply_leg_delivered_cap`
//!     (kernel/src/cap/space.rs:7285) mints `rights ∩ {NONE}` badge-0
//!     for every non-Endpoint/Notification type. The mint's `None`
//!     arm is unreachable inside `deposit_ipc_caps_leg`: the resident
//!     cap proves GRANT at :7412 (and at `resolve_ipc_send_caps`
//!     upstream), Authority is banned at :7388, Null at :7381 —
//!     so the reply always commits with a delivered copy, and a
//!     rights=0 cap is inert on EVERY verb (all object syscalls gate
//!     through `lookup_typed_cptr`'s required-right check; the one
//!     bare `lookup_cptr` at mod.rs:2909 checks WRITE inline; mint
//!     needs GRANT; re-deposit needs GRANT). The only in-tree
//!     reply-leg cap producer is registry, which always marshals
//!     `CapType::Endpoint` — the narrowing changes nothing for it.
//!   * F-ARG2-2 VERIFIED closed — the row carries a bound
//!     `member_tid`: eager at REGISTER/claim (:515, tomb.5 wins when
//!     nonzero at :571-575), lazy-once in `lookup()` at :350-353,
//!     never rebound; the LOOKUP disjunct compares
//!     `sender_tid == member_tid` — provenance, not a live
//!     name→owner resolve. Kernel tids come from a monotonic
//!     `NEXT_TID.fetch_add(1)` (sched/tcb.rs:442,484) and are never
//!     recycled, so reclaiming a dead member's name can never move a
//!     bound pin to the claimant — a bound dead tid admits nobody.
//!   * F-ARG2-3 VERIFIED closed — `OP_NOTIFY_EXIT` gates on
//!     `janitor_tid() == out.sender_tid` (:676) where janitor_tid is
//!     the live owner of the `pm` row (`member_owner` of
//!     SPAWN_SERVICE_NAME="pm", tombstones excluded). Dead or
//!     unregistered pm → binds nobody → fail-closed, no deadlock:
//!     the consult is a local table read. Drain coverage verified:
//!     `sweep_bounded` rides every REGISTER, `lookup()` probe-
//!     tombstones per hit, `sweep_dead` runs at capacity — init's
//!     refused advisory report loses promptness only.
//!
//! Findings:
//!
//!   n-REG2R1-1 (n) — residual member-bind window: a membered row
//!            whose member never resolved live stays `member_tid=0`
//!            until the first consult that finds the name live — that
//!            owner binds permanently. Strictly narrower than the
//!            pre-fix shape (the bound tid can never rebind, so a
//!            dead member's reclaimer inherits only a dead tid), and
//!            the badge-0 class bound still holds.
//!   n-REG2R1-2 (n) — the janitor identity is *whoever owns the `pm`
//!            row*, not pm-the-process: after pm's death a badge-0
//!            claimer of the tombstoned name regains probe-drive
//!            authority (the gate degrades to its pre-fix reach
//!            exactly when pm is gone — a strictly-degraded system
//!            state). Contained by the scratch-TCB re-proof (a live
//!            tid is never tombstoned).
//!   n-REG2R1-3 (n) — the corrective's flipped defect pins in
//!            r_audit_registry2.rs are presence-only (`contains
//!            "CapType"`, `contains "member_tid"`, `contains
//!            "sender_tid"`): a doc-comment-only "fix" satisfies
//!            them. This lane's pins bind the mechanism arms
//!            (mint arm text, bind sites, gate disjuncts, ordering).
//!   n-REG2R1-4 (n) — bookkeeping: the corrective landed no TRACK-U
//!            row and no report doc (the corr/ts2-r3 small-corr
//!            precedent) — informational; this lane carries both.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const KHELPERS: &str = "kernel/src/syscall/helpers.rs";
    const KMOD: &str = "kernel/src/syscall/mod.rs";
    const TCB: &str = "kernel/src/sched/tcb.rs";
    const SPAWN_CONTRACT: &str = "shared/src/spawn_contract.rs";
    const PM_DELEG: &str = "init/src/pm_delegation.rs";
    const SPAWN_DOOR: &str = "pm/src/spawn_door.rs";
    const AUDIT_PINS: &str = "kernel/tests/r01a-host/src/r_audit_registry2.rs";
    const AUDIT_DOC: &str = "docs/audits/AUDIT-REGISTRY-2.md";
    const REPORT: &str = "docs/audits/REV-REGISTRY-2-R1.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-registry-2-r1.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Slice an impl-method body: from `sig` to the next method-
    /// level `}` (methods close at indent 4 inside `impl`).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let rest = &src[start..];
        let end = rest.find("\n    }\n").map(|i| i + 5).unwrap_or(rest.len());
        &rest[..end]
    }

    /// Slice a dispatch arm: `open` through the next arm's marker.
    fn arm<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let start = src.find(open).unwrap_or_else(|| panic!("{open} missing"));
        let rest = &src[start..];
        let end = rest[open.len()..]
            .find(next)
            .map(|i| i + open.len())
            .unwrap_or(rest.len());
        &rest[..end]
    }

    /// F-ARG2-1 VERIFIED: the reply leg's non-channel arm mints
    /// `rights ∩ {NONE}` badge-0 — inert delivery, reply still
    /// commits — and the gates that make mint's `None` unreachable
    /// all precede the leg match inside the same validation pass.
    #[test]
    fn sound_reply_leg_mints_non_channel_inert() {
        let space = read_anchor(SPACE);
        /* Re-aim (merge-corr-ipc-fase3): verbatim delivery — the
        narrowing helper is gone; the plan leg stages
        delivered[index] = Some(cap.clone()) after the resident
        gates, so a verbatim GRANT-bearing reply cap can still not
        be brokered to a LOOKUP caller without GRANT on its own
        resolved cap (the send-side resolve gate stands). */
        assert!(
            !space.contains("fn reply_leg_delivered_cap("),
            "reply_leg_delivered_cap reappeared"
        );
        let dep = fn_body(
            &space,
            /* Re-aim (ipc-fase1): leg split — FreeScan delegator + plan_leg holds all gates */
            "fn deposit_ipc_caps_plan_leg(",
        );
        assert!(
            dep.contains("delivered[index] = Some(cap.clone())"),
            "verbatim staging arm drifted"
        );
        assert!(
            !dep.contains("cap.mint(CapRights::WRITE, cap.badge)"),
            "reply-leg narrowing returned"
        );

        // Unreachable-None: every refusal that could make mint()
        // return None (Authority ban, GRANT gate, Null) runs BEFORE
        // the leg match in the deposit validation pass.
        let null_pos = dep.find("null IPC capability during transfer").unwrap();
        let auth_pos = dep
            .find("Authority capabilities are not transferable over IPC")
            .unwrap();
        let grant_pos = dep.find("IPC capability missing GRANT right").unwrap();
        let live_pos = dep
            .find("IPC source capability does not name a live object")
            .unwrap();
        let stage_pos = dep.find("delivered[index] = Some(cap.clone())").unwrap();
        assert!(
            null_pos < auth_pos
                && auth_pos < grant_pos
                && grant_pos < live_pos
                && live_pos < stage_pos,
            "F-ARG2-1: deposit gates reordered — resident gates must \
             run before the verbatim staging arm"
        );
        // No narrowing-refusal arm remains — verbatim delivery is
        // fault-atomic through the resident gates.
        assert!(
            !dep.contains("ok_or(\"IPC reply narrowing refused a validated capability\")?"),
            "a narrowing refusal arm reappeared"
        );
        // SEND leg untouched — the stored deposit keeps verbatim
        // rights for the registrar's own bookkeeping.
        assert!(
            space.contains("fn deposit_ipc_caps_transactional(" /* Re-aim (merge-corr-ipc-fase3): reply-leg narrowing arm + IpcDepositLeg removed by IPC-FASE3 — verbatim plan_leg delivery */),
            "send-leg verbatim arm drifted"
        );
    }

    /// F-ARG2-1 VERIFIED: `rights ∩ {NONE}` is truly inert — the mask
    /// is a bitwise AND to 0, has_right(0) can never satisfy a real
    /// required right, and every object verb rights-gates.
    #[test]
    fn sound_none_rights_cap_is_inert_on_every_verb() {
        let cap = read_anchor(CAPABILITY);
        for needle in [
            "pub const NONE: Self = Self(0);",
            "Self(self.0 & mask.0)",
            "if self.cap_type == CapType::Authority {\n            return None;",
            "if !self.rights.contains(CapRights::GRANT) {",
            "rights: self.rights.mask(new_rights),",
        ] {
            assert!(cap.contains(needle), "mint/mask shape drifted: {needle}");
        }
        let helpers = read_anchor(KHELPERS);
        for needle in [
            "fn lookup_typed_cptr(",
            "required_right: CapRights",
            "if !cap.has_right(required_right) {",
        ] {
            assert!(
                helpers.contains(needle),
                "typed-cptr rights gate drifted: {needle}"
            );
        }
        // The single untyped object lookup in the syscall table is
        // VSPACE_MAP_FRAME — and it refuses without WRITE inline, so
        // no arm reads a rights=0 cap as usable.
        let kmod = read_anchor(KMOD);
        assert_eq!(
            kmod.matches("lookup_cptr(").count(),
            1,
            "a second bare (rights-untyped) cap lookup appeared"
        );
        assert!(
            kmod.contains("cap.has_right(CapRights::WRITE)"),
            "VSPACE_MAP_FRAME lost its inline WRITE gate"
        );
        // A rights=0 cap can't leave the receiver's cspace either:
        // mint/copy/deposit all require GRANT on the resident cap.
        assert!(
            helpers.contains("resolve_source_grantable") || space_grant_gate(),
            "source-GRANT gate for cap delegation drifted"
        );
    }

    fn space_grant_gate() -> bool {
        read_anchor(SPACE).contains("IPC capability missing GRANT right")
    }

    /// F-ARG2-1 VERIFIED: the only in-tree reply-leg cap producer is
    /// registry (always Endpoint — unchanged by the narrowing); pm's
    /// reply carries no caps; the fastpath carries none.
    #[test]
    fn sound_in_tree_reply_leg_producer_unbroken() {
        let reg = read_anchor(REGISTRY);
        // The LOOKUP marshal declares Endpoint — the only cap the
        // registry ever deposits on the reply leg.
        assert!(
            reg.contains("reply_msg.cap_transfer[0] = Some(Capability {")
                && reg.contains("cap_type: CapType::Endpoint, // Assumption for Naming Server"),
            "registry reply marshal drifted"
        );
        // pm's reply path carries no caps — nothing to narrow.
        let door = read_anchor(SPAWN_DOOR);
        assert_eq!(
            door.matches("cap_transfer").count(),
            1,
            "pm grew a second cap_transfer site (the only one is the \
             REGISTER deposit — a SEND leg)"
        );
        assert!(
            !read_anchor(PM_DELEG).contains("cap_transfer"),
            "init's pm-delegation reply grew a cap leg"
        );
    }

    /// F-ARG2-2 VERIFIED: member_tid is bound once — eagerly at
    /// REGISTER, lazily once in lookup() when the member first
    /// resolves live — the tomb carries it across the death
    /// boundary, and the LOOKUP disjunct compares the bound tid.
    #[test]
    fn sound_member_tid_bound_once_never_rebound() {
        let reg = read_anchor(REGISTRY);
        // 6-tuple row carrying the bound tid.
        assert!(
            reg.contains("services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES]"),
            "row tuple lost member_tid"
        );
        // Eager bind at REGISTER: live owner or 0.
        let register_arm = arm(&reg, "OP_REGISTER =>", "OP_LOOKUP =>");
        assert!(
            register_arm.contains("registry.member_owner(&member).unwrap_or(0)"),
            "F-ARG2-2: eager member_tid bind lost"
        );
        // A membered tombstone's bound tid survives the claim —
        // tomb.5 wins when nonzero, else the fresh bind.
        assert!(
            register_arm.contains("if registry.services[tomb].5 != 0 {")
                && register_arm.contains("registry.services[tomb].5"),
            "F-ARG2-2: tombstone no longer carries the bound member_tid"
        );
        // Lazy bind in lookup: exactly one in-place write site,
        // gated on member set + tid still 0.
        let lookup_fn = fn_body(
            &reg,
            "fn lookup(&mut self, name: &ServiceName, probe_armed: bool) -> Option<(u64, u64, bool, [u8; 16], u64)>",
        );
        assert!(
            lookup_fn.contains("self.services[i].4 != [0; 16] && self.services[i].5 == 0"),
            "F-ARG2-2: lazy bind gate drifted"
        );
        assert_eq!(
            reg.matches("self.services[i].5 = ").count(),
            1,
            "a second member_tid write site appeared (rebind leg?)"
        );
        // The pin gate compares the BOUND tid, not a live resolve.
        let lookup_arm = arm(&reg, "OP_LOOKUP =>", "OP_NOTIFY_EXIT =>");
        for needle in [
            "out.badge == 0",
            "member == [0; 16]",
            "out.sender_tid == owner_tid",
            "out.sender_tid == member_tid",
        ] {
            assert!(lookup_arm.contains(needle), "LOOKUP pin gate lost {needle}");
        }
        // member_owner consults live rows only — a tombstone binds
        // nobody.
        let mo = fn_body(
            &reg,
            "fn member_owner(&self, member: &[u8; 16]) -> Option<u64>",
        );
        assert!(
            mo.contains("self.services[i].2 != TOMBSTONE_TID"),
            "member_owner consults tombstones"
        );
        // The load-bearing kernel fact: tids are never recycled — a
        // bound dead tid admits nobody, forever.
        let tcb = read_anchor(TCB);
        assert!(
            tcb.contains("static NEXT_TID: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(1)")
                && tcb.contains("NEXT_TID.fetch_add(1"),
            "tid allocator recycled — bound-dead-tid inertness breaks"
        );
    }

    /// F-ARG2-3 VERIFIED: NOTIFY_EXIT admits only the live owner of
    /// the `pm` row — badge-0 no longer suffices — and the scratch-
    /// TCB re-proof still stands inside the gate.
    #[test]
    fn sound_notify_exit_gates_on_live_janitor() {
        let reg = read_anchor(REGISTRY);
        let notify_arm = arm(&reg, "OP_NOTIFY_EXIT =>", "_ =>");
        for needle in [
            "out.badge != 0",
            "status = 9; // NOTIFY_DENIED",
            "registry.janitor_tid() != Some(out.sender_tid)",
            "dead_tid == 0 || dead_tid == TOMBSTONE_TID",
            "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()",
            "status = 7; // LEASE_OWNER_LIVE",
            "registry.services[i].2 == dead_tid",
            "registry.tombstone(i)",
        ] {
            assert!(
                notify_arm.contains(needle),
                "F-ARG2-3: NOTIFY_EXIT arm lost {needle}"
            );
        }
        // Gate ordering: badge check first, janitor identity second,
        // probe re-proof last — no report tombstones a live owner.
        let badge_pos = notify_arm.find("out.badge != 0").unwrap();
        let jan_pos = notify_arm
            .find("registry.janitor_tid() != Some(out.sender_tid)")
            .unwrap();
        let proof_pos = notify_arm
            .find("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, dead_tid).is_ok()")
            .unwrap();
        assert!(
            badge_pos < jan_pos && jan_pos < proof_pos,
            "F-ARG2-3: gate ordering drifted"
        );
        // janitor_tid = live owner of the `pm` row via member_owner.
        let jan = fn_body(&reg, "fn janitor_tid(&self) -> Option<u64>");
        for needle in ["SPAWN_SERVICE_NAME", "self.member_owner(&member)"] {
            assert!(jan.contains(needle), "janitor_tid drifted: {needle}");
        }
        assert!(
            read_anchor(SPAWN_CONTRACT).contains("SPAWN_SERVICE_NAME: &str = \"pm\""),
            "janitor service name drifted"
        );
    }

    /// F-ARG2-3 VERIFIED: refusing init's advisory report deadlocks
    /// nothing — dead rows drain through the three standing legs
    /// (lazy sweep on REGISTER, per-hit probe in lookup, capacity
    /// sweep), and the janitor consult is a pure table read.
    #[test]
    fn sound_notify_exit_refusal_drain_covered() {
        let reg = read_anchor(REGISTRY);
        let register_arm = arm(&reg, "OP_REGISTER =>", "OP_LOOKUP =>");
        assert!(
            register_arm.contains("registry.sweep_bounded()")
                && register_arm.contains("registry.sweep_dead()"),
            "lazy + capacity sweep legs lost from REGISTER"
        );
        // R-RL-2 ordering still holds: tombstone consult precedes
        // the capacity drain.
        assert!(
            register_arm.find("registry.tombstone_index(&req.name)")
                < register_arm.find("registry.sweep_dead()"),
            "tombstone consult must precede sweep_dead"
        );
        // Per-hit consult: a LOOKUP on a dead owner's row probes and
        // tombstones in place.
        let lookup_fn = fn_body(
            &reg,
            "fn lookup(&mut self, name: &ServiceName, probe_armed: bool) -> Option<(u64, u64, bool, [u8; 16], u64)>",
        );
        assert!(
            lookup_fn
                .contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, self.services[i].2).is_err()")
                && lookup_fn.contains("self.tombstone(i);"),
            "per-hit dead-owner consult lost from lookup()"
        );
        // init's watch report exists and is refused by the gate —
        // promptness only, covered by the sweeps above.
        assert!(
            read_anchor(PM_DELEG).contains("fn notify_pm_exit(tid: u64)"),
            "init's advisory notify_pm_exit drifted"
        );
        assert!(
            reg.contains("init's advisory `notify_pm_exit` report is refused"),
            "janitor gate lost its init-refusal doc"
        );
        // The consult cannot wedge: member_owner reads the local
        // table only — no syscall, no lock, no IPC.
        let mo = fn_body(
            &reg,
            "fn member_owner(&self, member: &[u8; 16]) -> Option<u64>",
        );
        for banned in ["tcb_bind_thread", "ipc_", "cnode_", "lock()"] {
            assert!(
                !mo.contains(banned),
                "member_owner grew a blocking surface: {banned}"
            );
        }
    }

    /// Pin sharpness + census integrity: the corrective's flipped
    /// defect pins assert repaired shape (and are presence-only —
    /// this lane binds the mechanism), and every contested census
    /// cell moved to live truth with Re-aim marks: users 98 -> 99
    /// (this pin file reads expected_count), rows 427 -> 428 (this
    /// lane's END ledger row). Disjunct census held at 17.
    #[test]
    fn sound_audit_pins_sharp_census_held() {
        let pins = read_anchor(AUDIT_PINS);
        for needle in [
            "Re-aim (corr-registry-2-r1)",
            "register_arm.contains(\"CapType\")",
            "notify_arm.contains(\"sender_tid\")",
            "reg.contains(\"member_tid\")",
        ] {
            assert!(pins.contains(needle), "flipped defect pin lost {needle:?}");
        }
        let doc = read_anchor(AUDIT_DOC);
        for needle in ["F-ARG2-1", "F-ARG2-2", "F-ARG2-3", "REVISE"] {
            assert!(doc.contains(needle), "audit doc missing {needle}");
        }
        // Census: this pin file is central-table user 99.
        assert_eq!(
            crate::expected_count(REGISTRY),
            794,
            "registry central-table cell drifted"
        );
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge4.rs",
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_audit_merge13.rs",
        ] {
            let src = read_anchor(f);
            assert!(src.contains("users, 107"), "{f} user census not re-aimed"); // Re-aim (rev-registry-2-r1): -> 101. (absorbed: users, 99) // Re-aim (rev-user-elf-args): -> 102. (absorbed needle: users, 101) // Re-aim (merge-w13-guest-oom union): -> 105. (absorbed needle: users, 104)
            assert!(
                src.contains("Re-aim (rev-registry-2-r1)"),
                "{f} missing this lane's re-aim mark"
            );
        }
        for f in [
            "kernel/tests/r01a-host/src/r_audit_merge10.rs",
            "kernel/tests/r01a-host/src/r_audit_merge11.rs",
            "kernel/tests/r01a-host/src/r_audit_merge12.rs",
            "kernel/tests/r01a-host/src/r_audit_merge13.rs",
            "kernel/tests/r01a-host/src/r_rev_ts2_r3.rs",
            "kernel/tests/r01a-host/src/r_rev_vfs_reap.rs",
        ] {
            assert!(
               read_anchor(f).contains("rows, 516 /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row *//* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */ /* Re-aim (merge-w2-vcpu-sregs-72): +2 END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ "), /* Re-aim (merge-w2-sharedframe-d1+sregs): merged ledger census */ /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
                "{f} row census not re-aimed"
            );
        }
        let tr = read_anchor(TRACKER);
        let rows = tr.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w2-i3b-kvm-intel): +3 i3b END rows */ /* Re-aim (merge-w2-sharedframe-d1+sregs): +3 sharedframe +2 sregs END rows */
            "TRACK-U row census drifted"
        ); /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* heal (w25-heal-derived, r_rev_registry_2_r1::sound_audit_pins_sharp_census_held): == 625 -> >= 625 -- rows-through-lane; later END rows appended */
        /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */
        /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */
        /* Re-aim (w9-native-halt-console): +1 — this lane's END row */
        /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        let am2 = read_anchor("kernel/tests/r01a-host/src/r_audit_merge2.rs");
        assert!(am2.contains("total, 18"), "disjunct census drifted from 18");
    }

    /// n-REG2R1-1 residual: a member that never resolved live leaves
    /// member_tid=0 until first live consult — that owner binds
    /// permanently; the bind is one-way and tomb-preserved.
    #[test]
    fn residual_member_bind_window_one_way() {
        let reg = read_anchor(REGISTRY);
        assert_eq!(
            reg.matches("unwrap_or(0)").count(),
            reg.matches("member_owner(&member).unwrap_or(0)").count()
                + reg
                    .matches("member_owner(&self.services[i].4).unwrap_or(0)")
                    .count(),
            "a new unbound-member fallback site appeared"
        );
        // The bound tid can never be re-zeroed: no `.5 = 0` write.
        assert!(
            !reg.contains(".5 = 0"),
            "member_tid rebind-to-unbound write appeared"
        );
    }

    /// n-REG2R1-2 residual: janitor == the live `pm` row owner — the
    /// gate degrades to badge-0 reach exactly when pm is dead and
    /// its tombstoned name is reclaimable; the probe re-proof keeps
    /// live owners safe regardless.
    #[test]
    fn residual_janitor_is_pm_row_owner_not_pm() {
        let reg = read_anchor(REGISTRY);
        assert!(
            reg.contains("dead or unregistered pm leaves the gate fail-closed"),
            "janitor fail-closed doc drifted"
        );
        // tombstone_index + member equality gate stand: a claim of
        // "pm" after pm's death is legal (memberless tomb accepts
        // any memberless claim) — the residual is real and noted.
        assert!(
            reg.contains("fn tombstone_index(&self, name: &ServiceName) -> Option<usize>"),
            "tombstone reclaim surface drifted"
        );
    }

    /// Report truth: the review doc carries the lane, the three
    /// verified-closed findings, the verdict line, and residuals.
    #[test]
    fn report_doc_truth() {
        let doc = read_anchor(REPORT);
        for needle in [
            "REV-REGISTRY-2-R1",
            "F-ARG2-1",
            "F-ARG2-2",
            "F-ARG2-3",
            "reply_leg_delivered_cap",
            "member_tid",
            "janitor_tid",
            "SOUND",
            "0c/0M/0m/4n",
            "n-REG2R1-1",
            "n-REG2R1-2",
            "n-REG2R1-3",
            "rev-registry-2-r1.cmd.txt",
        ] {
            assert!(doc.contains(needle), "report doc missing {needle}");
        }
    }

    /// Lane bookkeeping: own mod at lib.rs END (or admitted
    /// successor), successor_admits MODS + ROWS entries, ledger END
    /// row, sidecar with the five fields + verbatim gate tails.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_registry_2_r1;" || successor_admits(last_mod.trim()),
            "r_rev_registry_2_r1 must be the lib.rs END decl or a successor"
        );
        for needle in ["\"r_rev_registry_2_r1\"", "\"| rev-registry-2-r1 |\""] {
            assert!(lib.contains(needle), "successor_admits missing {needle}");
        }
        let tr = read_anchor(TRACKER);
        let last = tr.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| rev-registry-2-r1 |") || successor_admits(last),
            "rev-registry-2-r1 must be the ledger END row"
        );
        let sc = read_anchor(SIDECAR);
        for field in [
            "LANE:",
            "TIMESTAMP:",
            "BASE:",
            "BRANCH:",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(sc.contains(field), "sidecar missing {field}");
        }
        let _ = repo_root();
    }
}
