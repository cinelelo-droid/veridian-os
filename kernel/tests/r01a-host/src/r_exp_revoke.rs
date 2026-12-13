//! EXP-REVOKE-CDT — host pins for the `exp/cdt-revoke-cascade` lane
//! (plan + implement + hostile review + correction land on one branch):
//! real seL4-lineage subtree revocation behind `SYS_CNODE_REVOKE`
//! (row 23, `shared/src/syscall_abi.rs` — the dispatch premise's
//! "row 62" is stale; `ABI-FREEZE-1.0.md` row-23 text already contracts
//! "CDT subtree invalidated" deep semantics, so zero §8 drift).
//!
//! Kernel legs (F-EXP-REV-1..3 + the drain-propagation defect):
//!   * `space.rs` — `free_residual_object`'s CNode arm now *drains* a
//!     freed CNode's contents (caps deleted + claims/latch/IoPort
//!     hygiene), deleting each content cap's CDT edge ONLY when it has
//!     no live children (`cdt.has_live_children`) — delete is not
//!     revoke: a foreign mint of a dead container's cap keeps its
//!     subtree anchored on the surviving edge. Drained caps feed the
//!     cascade worklist (`drained`), and the ranked pass + dead-edge
//!     sweep iterate to a bounded fixpoint (`REVOKE_CASCADE_ROUNDS`) so
//!     a dead container's container is reclaimed in the same call.
//!   * `space.rs` — `ReclaimScope::sweep_exempt_root` refuses the
//!     revoke-trigger's caller root as a reclaim candidate.
//!   * `notification.rs` — `pop_wait` returns `Option<PoppedPeer>`
//!     (idx + the TCB's slot generation captured at pop time).
//!   * `scheduler.rs` — `wake_with_object_destroyed(idx, generation)`
//!     is generation-exact: a recycled thread slot refuses the wake.
//!   * `mod.rs` — the row-23 arm runs `abi::reap_dead_bound_interrupts`
//!     post-revoke and masks the freed IOAPIC lines.
//!   * `space.rs` — `removed_ioport` propagates out of the reclaim
//!     report so `recompute_ioport_ranges()` fires after a deep revoke
//!     that carried an IoPort line cap.
//!
//! Host pins: census (own_row + kernel/src LoC + unsafe-neutral +
//! dispatch-arm shape), source-shape pins (drain / cascade /
//! generation-exact wake / reap callsite), and behavioral fixtures
//! (A⊃B⊃C dead-container cascade, foreign-mint survival through the
//! phantom-parent rule, generation-gated waiter wake, dead bound-IRQ
//! reap). Software model evidence only — no hardware claim.

#[cfg(test)]
mod tests {
    use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
    use crate::cap::cdt::CDT;
    use crate::cap::space::CapabilitySpace;
    use crate::mm::pmm::PMM;
    use crate::sched::scheduler::{self, TestTcb, ThreadEntry, THREADS};
    use crate::sched::tcb::ThreadState;
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::syscall::{BoundInterrupt, BOUND_INTERRUPTS};
    use crate::HARNESS_TEST_LOCK as TEST_LOCK;

    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const ADR: &str = "docs/adr/EXP-REVOKE-CDT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/exp-revoke.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SPACE: &str = "kernel/src/cap/space.rs";
    const CDT_RS: &str = "kernel/src/cap/cdt.rs";
    const NOTIF: &str = "kernel/src/ipc/notification.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const FREEZE: &str = "docs/ring0/ABI-FREEZE-1.0.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn kernel_src_loc() -> usize {
        let root = anchor_path("kernel/src");
        let mut total = 0usize;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("kernel/src readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    total += std::fs::read(&path)
                        .expect("source readable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count();
                }
            }
        }
        total
    }

    fn cluster_loc(rel_dir: &str) -> u64 {
        let root = anchor_path(rel_dir);
        let mut total = 0u64;
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("cluster readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    total += std::fs::read(&path)
                        .expect("source readable")
                        .iter()
                        .filter(|b| **b == b'\n')
                        .count() as u64;
                }
            }
        }
        total
    }

    /// Lexical unsafe / asm census, R0_14 convention (per-file match
    /// count of the three unsafe spellings + `asm!`).
    fn kernel_census() -> (usize, usize, usize, usize) {
        let root = anchor_path("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).expect("kernel/src readable") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files += 1;
                    let text =
                        String::from_utf8_lossy(&std::fs::read(&path).expect("source readable"))
                            .into_owned();
                    loc += text.matches('\n').count();
                    unsafe_n += text.matches("unsafe {").count()
                        + text.matches("unsafe fn").count()
                        + text.matches("unsafe impl").count();
                    asm_n += text.matches("asm!").count();
                }
            }
        }
        (files, loc, unsafe_n, asm_n)
    }

    fn loc_cell(row: &str) -> u64 {
        row.split('|')
            .nth(3)
            .expect("loc cell")
            .replace(|c: char| !c.is_ascii_digit(), "")
            .trim()
            .parse()
            .expect("loc digits")
    }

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
            size: 0x20_0000,
            kind: crate::boot_info::MemoryRegionKind::Usable,
        });
        unsafe {
            crate::BOOT_INFO = Some(info);
        }
    }

    /// Root CNode (radix 6) with its self-cap at slot 0 — same fixture
    /// prologue as the r19 reclaim pins.
    fn fresh_space() -> (Box<CapabilitySpace>, u64) {
        setup_usable_ram();
        CDT.lock().init(2048);
        PMM.lock().reset();
        scheduler::reset_pending_exits();
        CapabilitySpace::test_force_draining(false);
        CapabilitySpace::test_clear_pending_reclaim();
        CapabilitySpace::test_set_orphan_work_pending(false);
        const EMPTY: CapabilitySpace = CapabilitySpace::new();
        let mut space = Box::new(EMPTY);
        let root = space.test_create_cnode(6).expect("root CNode");
        space
            .test_insert_cap(
                root,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, root),
            )
            .expect("root self cap");
        (space, root)
    }

    // ── census + registration pins ──────────────────────────────────

    #[test]
    fn tracker_row_census_and_admits() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.lines().any(|l| l.starts_with("| exp-revoke |")),
            "TRACK-U carries the lane's END row"
        );
        let last_row = tracker
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(last_row.starts_with("| exp-revoke |") || crate::successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_exp_revoke;" || crate::successor_admits(last_mod));
        assert!(lib.contains("\"r_exp_revoke\""), "sorted MODS admit");
        assert!(lib.contains("\"| exp-revoke |\""), "sorted ROWS admit");
    }

    #[test]
    fn census_cells_match_live_recount() {
        assert_eq!(
            kernel_src_loc(),
            177_553 /* Re-aim (lane8): 166_284 -> 177_553 */, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "kernel/src LoC at lane head"
        ); /* Re-aim (merge-corr-w9-native-halt-console /* heal (w25-heal-derived, r_exp_revoke::census_cells_match_live_recount): 161421 -> 166284 -- live recount */ ): merged-tip re-derive */
        assert_eq!(
            cluster_loc("kernel/src/cap"),
            18_593, /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */
            /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- live recount at lane tip */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */ /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "cap/ cluster"
        );
        assert_eq!(
            cluster_loc("kernel/src/syscall"),
            11_556, /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): syscall/ 11_125 -> 11_509 -- ipc-fase4 dispatch + notification legs */ /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */ /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "syscall/ cluster"
        );

        let (files, loc, unsafe_n, asm_n) = kernel_census();
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                248,
                161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */
                645, /* Re-aim (sweep-w16-census): kernel/src unsafe -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                141
            ), /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 net -112 (rights-narrowing removal + promoted-case elim) */
            /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "files/loc/unsafe/asm — the lane adds zero unsafe"
        );
        let r0_14 = read_anchor(R0_14);
        let cap_row = r0_14
            .lines()
            .find(|l| l.contains("| `cap/` |"))
            .expect("cap/ row");
        assert_eq!(
            loc_cell(cap_row),
            18_593, /* Re-aim (merge-w13-guest-oom union): 18_268 -> 18_593 -- ipc-fase4 space.rs badged-signal machinery */
            /* Re-aim (w13-guest-oom): 18_233 -> 18_268 -- live recount at lane tip */ /* Re-aim (sweep-w13): cap/ cluster 18,254 -> 18,233 — corr-w10-guest-tick space.rs +1 */ /* Re-aim (merge-corr-ipc-fase3): cap/ recount — narrowing removal 18_336->18_254 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "R0_14 cap/ cell re-aimed"
        );

        let sys_row = r0_14
            .lines()
            .find(|l| l.contains("| `syscall/` |"))
            .expect("syscall/ row");
        assert_eq!(
            loc_cell(sys_row),
            11_556, /* Re-aim (sweep-w16-census): kernel/src/syscall cluster -> 11_556 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 11_125 -> 11_509 -- ipc-fase4 legs */ /* Re-aim (w13-guest-oom): 11_109 -> 11_125 */ /* Re-aim (merge-corr-ipc-fase3): reply envelope + plan_leg consolidation — 11_317 -> 11_109 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "R0_14 syscall/ cell re-aimed"
        );

        let total_row = r0_14
            .lines()
            .find(|l| l.contains("**total**"))
            .expect("total row");
        assert_eq!(
            loc_cell(total_row),
            161_421, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
            /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_421 /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */ */
            /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */
            "R0_14 total cell re-aimed"
        ); /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
        assert!(
            total_row.contains("**645**") /* Re-aim (sweep-w16-census): R0_14 total unsafe -> 645 */ /* Re-aim (merge-w13-guest-oom union): unsafe 638 -> 639 at fused tip */ /* Re-aim (merge-corr-ipc-fase3): verbatim delivery -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): fused unsafe census */ && total_row.contains("**141**"),
            "unsafe/asm cells carried"
        );
    }

    // ── source-shape pins ───────────────────────────────────────────

    /// The dispatch premise said "row 62" — the truth is row 23, and the
    /// frozen row text already contracts deep subtree invalidation, so
    /// the deep implementation is wire-compatible (no §8 amendment).
    #[test]
    fn row23_premise_and_freeze_truth() {
        let freeze = read_anchor(FREEZE);
        let line = freeze
            .lines()
            .find(|l| l.contains("SYS_CNODE_REVOKE"))
            .expect("freeze row 23");
        assert!(
            line.contains("| 23 |") || line.starts_with("| 23"),
            "SYS_CNODE_REVOKE is frozen row 23 (not 62)"
        );
        assert!(
            line.contains("CDT subtree invalidated"),
            "frozen text already contracts deep revocation — no §8 drift"
        );
        let mod_rs = read_anchor(MOD_RS);
        assert_eq!(
            mod_rs.matches("SYS_CNODE_REVOKE =>").count(),
            1,
            "exactly one dispatch arm"
        );
    }

    /// F-EXP-REV-1: a freed CNode's contents are DRAINED — the cap is
    /// deleted, its claim/latch/IoPort hygiene banks, and its CDT edge
    /// is freed only when childless (delete-not-revoke).
    #[test]
    fn cnode_contents_drain_and_delete_not_revoke() {
        let space_flat = flat(&read_anchor(SPACE));
        assert!(
            space_flat.contains("self.cnodes[slot_idx].object.take()"),
            "CNode arm takes the object for the drain"
        );
        assert!(space_flat.contains("Self::note_swept_cap(&cap,"));
        assert!(
            space_flat.contains("cdt.has_live_children(cap.cdt_node)"),
            "childed-edge gate present"
        );
        assert!(
            space_flat.contains("cdt.mark_deleted(cap.cdt_node)"),
            "childed edge is tombstoned, never revoked — a foreign mint keeps its parent"
        );
        assert!(space_flat.contains("drained.push((cap.cap_type,"));
        assert!(
            space_flat.contains("self.resolve_swept_claims(&released,&anchor_dead)"),
            "claim resolution runs post-CDT-drop inside the drain"
        );
        let cdt_flat = flat(&read_anchor(CDT_RS));
        assert!(
            cdt_flat.contains("pubfnhas_live_children(&self,node:CdtNodeId)->bool")
                || cdt_flat.contains("pubfnhas_live_children(&self,node:u32)->bool"),
            "CDT exposes has_live_children"
        );
        assert!(
            cdt_flat.contains("pubfnmark_deleted(&mutself,node:CdtNodeId)")
                || cdt_flat.contains("pubfnmark_deleted(&mutself,node:u32)"),
            "CDT exposes mark_deleted"
        );
        assert!(cdt_flat.contains("first_child!=CDT_NONE"));
        assert!(
            cdt_flat.contains("!self.nodes[anc_idx].valid")
                && cdt_flat.contains("first_child==CDT_NONE"),
            "the phantom-collapse walk frees dead childless ancestors"
        );
    }

    /// F-EXP-REV-1: the reclaim pass iterates ranked frees + corpse
    /// sweep to a bounded fixpoint; truncation banks `retained` and
    /// flags orphan work — never silently drops.
    #[test]
    fn cascade_fixpoint_source_shape() {
        let space_flat = flat(&read_anchor(SPACE));
        assert!(space_flat.contains("REVOKE_CASCADE_ROUNDS:usize="));
        assert!(space_flat.contains("cascade_round>REVOKE_CASCADE_ROUNDS"));
        assert!(
            space_flat.contains("retained+=more.len();"),
            "cascade truncation is counted retained, never dropped"
        );
        assert!(space_flat.contains("worklist=more;"));
        assert!(
            space_flat.contains("sweep_exempt_root:Some(root_cnode_id)"),
            "revoke trigger exempts the caller root from candidacy"
        );
        assert!(
            space_flat.contains("sweep_exempt_root:None"),
            "destroy trigger carries no exemption"
        );
        // F-EXP-REV-3: the drain hygiene feeds claims/latch bookkeeping.
        assert!(space_flat.contains("removed_ioport|=report.removed_ioport;"));
    }

    /// F-EXP-REV-2: drains wake waiters generation-exact — pop_wait
    /// captures the TCB slot generation at pop time and the wake
    /// revalidates it, so a recycled thread slot never absorbs a stale
    /// destroy mark.
    #[test]
    fn generation_exact_waiter_wake_source() {
        let notif_flat = flat(&read_anchor(NOTIF));
        assert!(
            notif_flat.contains("pubfnpop_wait(&mutself)->Option<PoppedPeer>"),
            "pop_wait returns the PoppedPeer tuple"
        );
        assert!(
            notif_flat.contains("entry.tcb.generation"),
            "the pop captures the waiter's slot generation"
        );
        let sched_flat = flat(&read_anchor(SCHED));
        assert!(
            sched_flat.contains("pubfnwake_with_object_destroyed(thread_idx:usize,generation:u64)"),
            "the destroy wake is generation-parameterized"
        );
        assert!(
            sched_flat.contains("tcb.generation==generation"),
            "a recycled thread slot refuses the stale wake"
        );
        let space_flat = flat(&read_anchor(SPACE));
        assert!(
            space_flat.contains("wake_with_object_destroyed(peer.idx,peer.generation,)"),
            "the drain threads the captured generation through"
        );
    }

    /// F-EXP-REV-3: the row-23 arm reaps bound-IRQ bindings whose
    /// notification object the revoke destroyed, masking freed lines.
    #[test]
    fn bound_irq_reap_at_revoke_arm_source() {
        let mod_flat = flat(&read_anchor(MOD_RS));
        let arm = mod_flat.find("SYS_CNODE_REVOKE=>").expect("revoke arm");
        let reap = mod_flat
            .find("abi::reap_dead_bound_interrupts()")
            .expect("reap callsite");
        assert!(
            arm < reap,
            "the reap leg lives inside the SYS_CNODE_REVOKE arm"
        );
        let end = mod_flat.find("abi::SYS_SIGNAL=>").unwrap_or(mod_flat.len());
        assert!(reap < end, "reap sits in the revoke arm, not a sibling");
        assert!(mod_flat.contains("ioapic::mask(dead_irq)"));
    }

    /// Bookkeeping: ADR + sidecar exist and carry the required sections.
    #[test]
    fn evidence_and_bookkeeping() {
        let adr = read_anchor(ADR);
        for section in [
            "F-EXP-REV-1",
            "F-EXP-REV-2",
            "F-EXP-REV-3",
            "Rejected alternative",
            "delete",
            "phantom",
        ] {
            assert!(adr.contains(section), "ADR missing section: {section}");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("test result:"), "gate tail 1 verbatim");
        assert!(
            sidecar.contains("check") && sidecar.contains("target x86_64"),
            "gate 3 tail verbatim"
        );
    }

    // ── behavioral pins ─────────────────────────────────────────────

    /// A⊃B⊃C: revoking root[3] (the cnB cap's edge) kills the derived
    /// cap inside cnA, reclaims cnB as the dead container, drains its
    /// contents (the cnC cap — which then frees cnC itself), and the
    /// leaf objects cnC carried; the buried IoPort cap propagates the
    /// recompute flag out of the door.
    #[test]
    fn revoke_cascades_through_dead_containers() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let cn_a = space.test_create_cnode(6).expect("cnA");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, cn_a),
            )
            .expect("cnA cap");
        let cn_b = space.test_create_cnode(6).expect("cnB");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, cn_b),
            )
            .expect("cnB cap");
        // cnA[1] = derived copy of root[3]'s cnB cap (child of E(root3)).
        space
            .copy_cap_to_cnode_slot(root, 3, 2, 1)
            .expect("derive cnB cap into cnA");
        let cn_c = space.test_create_cnode(6).expect("cnC");
        // cnC is named ONLY inside cnB — the dead container's content.
        space
            .test_insert_cap(
                cn_b,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, cn_c),
            )
            .expect("cnC cap inside cnB");
        // Leaf objects inside cnC: an endpoint and an IoPort line cap.
        const EP: u64 = 0x40;
        space
            .test_insert_cap(
                cn_c,
                0,
                Capability::new(CapType::Endpoint, CapRights::ALL, EP),
            )
            .expect("endpoint inside cnC");
        assert!(space.endpoint_mut(EP).is_some(), "endpoint materialized");
        space
            .test_insert_cap(
                cn_c,
                1,
                Capability::new(CapType::IoPort, CapRights::ALL, 0x10),
            )
            .expect("ioport inside cnC");
        let dead_edge = space.test_slot_cap(cn_a, 1).expect("cnA[1] cap");

        let (removed_ioport, retained) =
            space.revoke_cap_in_slot(root, 3).expect("revoke succeeds");
        assert!(removed_ioport, "the buried IoPort cap propagates the flag");
        assert_eq!(retained, 0, "nothing retained — the whole subtree fell");

        assert!(
            space.test_slot_cap(cn_a, 1).is_none(),
            "derived cap corpse-removed"
        );
        assert!(!CDT
            .lock()
            .is_valid_at(dead_edge.cdt_node, dead_edge.cdt_gen));
        assert!(space.cnode(cn_b).is_none(), "dead container cnB freed");
        assert!(space.cnode(cn_c).is_none(), "cascade reached cnC (depth 2)");
        assert!(
            space.endpoint_mut(EP).is_none(),
            "endpoint inside cnC freed"
        );
        // cnA survives — the revoke touched root[3]'s subtree, not cnA's.
        assert!(space.cnode(cn_a).is_some(), "cnA still a live container");
        assert!(
            space.test_slot_cap(root, 3).is_none(),
            "the target slot emptied"
        );
        assert!(
            space.test_slot_cap(root, 2).is_some(),
            "cnA's own cap untouched"
        );
    }

    /// delete ≠ revoke: cnA dies as a container, but cnB's cap at
    /// root[3] is an independent edge — revoking cnA's cap frees cnA and
    /// deletes the cap inside it while cnB + its edge stay valid.
    #[test]
    fn container_death_preserves_foreign_cnode_subtree() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let cn_a = space.test_create_cnode(6).expect("cnA");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, cn_a),
            )
            .unwrap();
        let cn_b = space.test_create_cnode(6).expect("cnB");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, cn_b),
            )
            .unwrap();
        // cnA[1] = child of E(root3) — inside cnA but not under E(root2).
        space.copy_cap_to_cnode_slot(root, 3, 2, 1).unwrap();
        let root3_cap = space.test_slot_cap(root, 3).unwrap();

        space.revoke_cap_in_slot(root, 2).expect("revoke cnA cap");

        assert!(space.cnode(cn_a).is_none(), "cnA object freed");
        assert!(
            space.test_slot_cap(cn_a, 1).is_none(),
            "cnA[1] deleted by drain"
        );
        // E(root3) untouched: cnB survives with a valid edge.
        let edge = CDT.lock();
        assert!(edge.is_valid_at(root3_cap.cdt_node, root3_cap.cdt_gen));
        drop(edge);
        assert!(
            space.cnode(cn_b).is_some(),
            "cnB survives — foreign subtree intact"
        );
        assert!(space.test_slot_cap(root, 3).is_some());
    }

    /// A content cap's edge with live children is never freed by the
    /// container's death — it stays allocated as the children's parent
    /// anchor (bounded phantom node), so a mint into another cnode
    /// keeps validating.
    #[test]
    fn phantom_parent_edge_keeps_foreign_mint_valid() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let cn_a = space.test_create_cnode(6).expect("cnA");
        space
            .test_insert_cap(
                root,
                2,
                Capability::new(CapType::CNode, CapRights::ALL, cn_a),
            )
            .unwrap();
        let cn_b = space.test_create_cnode(6).expect("cnB");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, cn_b),
            )
            .unwrap();
        let root2 = space.test_create_cnode(6).expect("root2");
        space
            .test_insert_cap(
                root,
                5,
                Capability::new(CapType::CNode, CapRights::ALL, root2),
            )
            .unwrap();
        space.copy_cap_to_cnode_slot(root, 3, 2, 1).unwrap();
        // root2[0] = mint of cnA[1] — a grandchild edge of E(root3).
        space
            .mint_cap_to_cnode_slot(root, 2 | (1 << 6), 5, 0, CapRights::ALL, 0)
            .expect("mint cnA[1] into root2");

        space.revoke_cap_in_slot(root, 2).expect("revoke cnA cap");

        assert!(space.cnode(cn_a).is_none(), "cnA object freed");
        let mint = space
            .test_slot_cap(root2, 0)
            .expect("the foreign mint survives the container's death");
        let edge = CDT.lock();
        assert!(
            edge.is_valid_at(mint.cdt_node, mint.cdt_gen),
            "the mint's edge stays valid — its parent anchored as phantom"
        );
        drop(edge);
        assert!(space.cnode(cn_b).is_some());

        // Phantom collapse: revoke the surviving mint — its edge plus
        // the tombstoned parent (dead + now childless) both free, so
        // no phantom node id is leaked.
        let before = CDT.lock().count();
        space.revoke_cap_in_slot(root2, 0).expect("revoke the mint");
        let after = CDT.lock().count();
        assert_eq!(
            before - after,
            2,
            "the mint's edge and its dead phantom parent both returned to the free list"
        );
    }

    /// A thread blocked on a Notification inside a drained cnode wakes
    /// with `ipc_object_destroyed` — the typed error surfacing, never a
    /// dangling wait queue.
    #[test]
    fn waiter_on_drained_notification_wakes_destroyed() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut space, root) = fresh_space();
        let cn_b = space.test_create_cnode(6).expect("cnB");
        space
            .test_insert_cap(
                root,
                3,
                Capability::new(CapType::CNode, CapRights::ALL, cn_b),
            )
            .unwrap();
        let cn_c = space.test_create_cnode(6).expect("cnC");
        space
            .test_insert_cap(
                cn_b,
                0,
                Capability::new(CapType::CNode, CapRights::ALL, cn_c),
            )
            .unwrap();
        let notif_id = space
            .test_create_notification(cn_c, 0)
            .expect("notification inside cnC");

        *THREADS[0].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
        THREADS[0].lock().as_mut().unwrap().tcb.generation = 7;
        space.notification_mut(notif_id).unwrap().wait(0);
        assert_eq!(
            THREADS[0].lock().as_ref().unwrap().tcb.state,
            ThreadState::BlockedOnNotification,
            "waiter bound"
        );

        let (removed_ioport, _retained) = space
            .revoke_cap_in_slot(root, 3)
            .expect("revoke tears the chain");
        assert!(!removed_ioport);
        let entry = THREADS[0].lock();
        let tcb = &entry.as_ref().unwrap().tcb;
        assert!(tcb.ipc_object_destroyed, "the typed destroy flag landed");
        assert_eq!(tcb.state, ThreadState::Ready, "the waiter is unblocked");
        assert_eq!(tcb.ipc_deadline, 0, "the wait's deadline cleared");
        drop(entry);
        *THREADS[0].lock() = None;
    }

    /// The wake is generation-exact: a recycled slot (generation moved)
    /// refuses the stale destroy mark and stays blocked.
    #[test]
    fn stale_generation_wake_is_refused() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *THREADS[1].lock() = Some(ThreadEntry {
            tcb: TestTcb::new(),
        });
        {
            let mut g = THREADS[1].lock();
            let t = &mut g.as_mut().unwrap().tcb;
            t.generation = 8;
            t.state = ThreadState::BlockedOnNotification;
        }
        crate::sched::scheduler::wake_with_object_destroyed(1, 7);
        {
            let g = THREADS[1].lock();
            let t = &g.as_ref().unwrap().tcb;
            assert!(!t.ipc_object_destroyed, "no flag on a stale generation");
            assert_eq!(
                t.state,
                ThreadState::BlockedOnNotification,
                "the recycled slot is never unblocked"
            );
        }
        // Sanity leg: the right generation wakes.
        crate::sched::scheduler::wake_with_object_destroyed(1, 8);
        {
            let g = THREADS[1].lock();
            assert!(g.as_ref().unwrap().tcb.ipc_object_destroyed);
        }
        *THREADS[1].lock() = None;
    }

    /// The row-23 arm's reap leg: a bound IRQ whose notification object
    /// the revoke destroyed is evicted; a live binding survives the reap.
    /// Drives the GLOBAL CAP_SPACE (cap_still_live's surface) per r24_8b
    /// convention; state is reset both sides.
    #[test]
    fn dead_bound_interrupt_reaped_after_revoke() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CDT.lock().init(2048);
        crate::platform::ownership::reset_ownership();
        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        let root = {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            *space = CapabilitySpace::new();
            space.test_create_cnode(6).expect("global root")
        };
        let live = {
            let mut space = crate::cap::space::CAP_SPACE.lock();
            space.test_create_notification(root, 1).expect("live notif");
            space.test_slot_cap(root, 1).expect("live cap")
        };
        let dead = Capability::new(CapType::Notification, CapRights::ALL, 0x99);
        BOUND_INTERRUPTS.lock()[0] = Some(BoundInterrupt {
            irq: 5,
            notification: dead,
            badge: 0,
            handler: None,
            claim: None,
            msi: None,
        });
        BOUND_INTERRUPTS.lock()[1] = Some(BoundInterrupt {
            irq: 7,
            notification: live,
            badge: 0,
            handler: None,
            claim: None,
            msi: None,
        });

        // Sanity: the dead fixture evicts, the live binding survives.
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert!(evicted.contains(&5), "dead binding evicted: {evicted:?}");
        assert!(!evicted.contains(&7));
        assert!(registry_has(7));
        assert!(!registry_has(5));

        // The door itself: revoke the cap → object destroyed → reap evicts.
        crate::cap::space::CAP_SPACE
            .lock()
            .revoke_cap_in_slot(root, 1)
            .expect("global revoke");
        let evicted = crate::syscall::reap_dead_bound_interrupts();
        assert!(evicted.contains(&7), "destroyed binding evicted");
        assert!(!registry_has(7));

        *BOUND_INTERRUPTS.lock() = [const { None }; 16];
        *crate::cap::space::CAP_SPACE.lock() = CapabilitySpace::new();
    }

    fn registry_has(irq: u16) -> bool {
        BOUND_INTERRUPTS
            .lock()
            .iter()
            .flatten()
            .any(|bound| bound.irq == irq)
    }
}
