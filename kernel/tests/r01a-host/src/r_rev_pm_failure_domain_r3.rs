//! Lane `pm-failure-domain-r3-rev-1` (r_rev_pm_failure_domain_r3):
//! hostile re-review of the merged corrective `corr/pm-failure-domain-r3`
//! (squash `3f990236` on `hoplite/parion-f1e092d0`), which replaced the
//! yield-window heuristic with a presence-proven verdict — a refused
//! probe splits on `SYS_TCB_FAULT_GET_SNAPSHOT` against pm's bound
//! slot-1060 cap. Report: `docs/audits/REV-PM-FAILURE-DOMAIN-R3.md`.
//! Branch `rev/pm-failure-domain-r3-1`; commit style
//! `pm-failure-domain-r3-rev-1: ×N`; sidecar
//! `kernel/logs/solo-integration/rev-pm-failure-domain-r3-1.cmd.txt`.
//!
//! Verdict: SOUND — 0c/0M/0m/2n. The verdict binds two classes of
//! facts: the soundness pins (oracle gate order, convergence kernel
//! invariants, isolation, budget coverage, slot census) and the two
//! filed nits pinned at their current truth so a corrective flips
//! them:
//!
//!   * R-PFD-R3-1 (n): the oracle is presence∧snapshot-bearing, not
//!     pure presence — the arm refuses a slot-resident incarnation
//!     whose `fault_snapshot` is `None` identically to an erased one.
//!     Honest today (pm's only reachable present+snapshot-less class
//!     is the irrevocable committed EXITED), but the contract is
//!     latent: a future revocable present+dying+snapshot-less class
//!     would false-latch PERMANENT on a live pm.
//!   * R-PFD-R3-2 (n): the "one suppression marker each" wording
//!     overclaims — `delete_refusals` is a single shared counter, so
//!     `== BUDGET + 1` fires exactly once globally, for whichever
//!     class holds the 9th refusal.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MAIN: &str = "init/src/main.rs";
    const RUNTIME: &str = "init/src/runtime.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const IRQ: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const PM_PACK: &str = "shared/src/pm_pack.rs";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN-R3.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-failure-domain-r3-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("missing marker {start}"));
        let e = src[s + start.len()..]
            .find(end)
            .map(|i| s + start.len() + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    /// Attack (1): the snapshot arm's own gates — READ-typed cap
    /// lookup, reserved-args-zero, then resolve-through-isolation in
    /// the order the verdict rests on: bound (idx, gen) resolve →
    /// target root → REVOKE isolation → in-hold generation re-check +
    /// snapshot-None refuse → output write.
    #[test]
    fn snapshot_arm_gate_order_holds() {
        let src = read_anchor(SYS);
        let arm = section(
            &src,
            "SYS_TCB_FAULT_GET_SNAPSHOT =>",
            "SYS_TCB_FAULT_REPLY =>",
        );
        let f = flat(arm);
        let cap = f
            .find(&flat(
                "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::READ)",
            ))
            .expect("snapshot arm lost the READ-typed cap gate");
        let reserved = f
            .find(&flat("reserved arguments must be zero"))
            .expect("snapshot arm lost the reserved-args check");
        let bound = f
            .find(&flat("bound_tcb_thread_idx(&tcb_cap)"))
            .expect("snapshot arm lost the bound (idx, gen) resolve");
        let root = f
            .find(&flat(
                "thread_cspace_root_handle(target_idx, Some(target_gen))",
            ))
            .expect("snapshot arm lost the generation-exact root read");
        let iso = f
            .find(&flat(
                "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
            ))
            .expect("snapshot arm lost the isolation gate");
        let snap_none = f
            .find(&flat("fault snapshot is not available"))
            .expect("snapshot arm lost the snapshot-None refuse");
        let out = f
            .find(&flat("write_fault_snapshot_output("))
            .expect("snapshot arm lost the output write");
        assert!(
            cap < reserved
                && reserved < bound
                && bound < root
                && root < iso
                && iso < snap_none
                && snap_none < out,
            "snapshot arm gate order must be cap → reserved → bound → root → isolation → snapshot → write"
        );
    }

    /// Attack (1) half (a): a dead-but-not-erased incarnation cannot
    /// resolve — the resolver consults `bound_thread()` only (the
    /// `dead_thread` breadcrumb is never read) and re-validates the
    /// generation against the live slot; the erase's sweep dead-binds
    /// every captured object keyed (idx, gen)-exactly.
    #[test]
    fn dead_but_not_erased_never_resolves() {
        let h = read_anchor(HELPERS);
        let resolve = section(&h, "fn bound_tcb_thread_idx", "\n}\n");
        assert!(
            flat(&resolve).contains(&flat("tcb_obj.bound_thread()")),
            "resolver must read bound_thread() — a dead-bound breadcrumb must not resolve"
        );
        assert!(
            flat(&resolve).contains("generation"),
            "resolver must carry the recorded generation"
        );
        assert!(
            !resolve.contains("dead_thread"),
            "resolver must never consult the dead_thread breadcrumb"
        );
        let cs = read_anchor(CAPSPACE);
        let unbind = section(&cs, "fn unbind_tcb_object_if_bound_to", "\n}\n");
        assert!(
            flat(&unbind).contains(&flat(
                "tcb.bound_thread() == Some((expected_idx, expected_generation))"
            )),
            "the sweep must be (idx, gen)-exact — a recycled slot's objects are never swept"
        );
        let sweep = section(&cs, "fn unbind_all_tcb_objects_bound_to", "\n}\n");
        assert!(
            flat(&sweep).contains(&flat("unbind_tcb_object_if_bound_to")),
            "the batch sweep must go through the (idx, gen)-exact unbind"
        );
    }

    /// Attack (2): convergence rests on kernel invariants — two TCB
    /// dying-mark writers only; every gate restores `dying`
    /// occupant-keyed OR'd with the committed-exit latch; the exit
    /// status stamp precedes `*thread = None` in one hold; the
    /// binding sweep runs post-erase; the fault snapshot is stamped
    /// before every park arm and its only clearers sit inside the
    /// `!dying`-gated fault-reply dispatch.
    #[test]
    fn convergence_invariants_hold() {
        let s = read_anchor(SCHED);
        assert_eq!(
            s.matches("entry.tcb.dying = true").count(),
            2,
            "TCB dying writers census moved — mark-window reasoning needs re-derivation"
        );
        assert!(
            s.contains("pending_exit_committed_for"),
            "gate restores must OR in the committed-exit latch (restores only as true)"
        );
        let del = section(&s, "fn delete_thread_impl", "\n}\n");
        let rec = del
            .find("record_exit_status")
            .expect("erase lost the exit-status stamp");
        let erase = del
            .find("*thread = None")
            .expect("erase lost the slot clear");
        let sweep = del
            .find("unbind_all_tcb_objects_bound_to")
            .expect("delete lost the post-erase binding sweep");
        assert!(
            rec < erase && erase < sweep,
            "delete must stamp exit status, then erase, then dead-bind swept caps"
        );
        // The sweep runs after the THREADS hold is released — the
        // resolver's gen-check reads the live slot (pinned in
        // dead_but_not_erased_never_resolves).
        let irq = read_anchor(IRQ);
        let ufault = section(&irq, "fn handle_user_fault", "\n}\n");
        let stamp = ufault
            .find("fault_snapshot")
            .expect("fault entry lost the snapshot stamp");
        let park = ufault
            .find("park_faulted")
            .expect("fault path lost the park");
        assert!(
            stamp < park,
            "the fault snapshot must be stamped before the FAULTED record parks"
        );
    }

    /// Attack (3): the snapshot arm enforces the same isolation as
    /// BIND/DELETE — `ensure_tcb_target_isolation` passes on
    /// caller_root == target_root OR the cap carrying REVOKE; slot
    /// 1060's mint is ALL-rights, so init's cross-root read passes.
    #[test]
    fn cross_domain_isolation_enforced() {
        let h = read_anchor(HELPERS);
        let iso = section(&h, "fn ensure_tcb_target_isolation", "\n}\n");
        assert!(
            flat(&iso).contains(&flat("caller_root == target_root")),
            "isolation must compare caller and target cspace roots"
        );
        assert!(
            iso.contains("REVOKE"),
            "isolation must allow cross-root only via the REVOKE right"
        );
        // The watch's cap is the ALL-rights retype mint — the pin on
        // the arm (snapshot_arm_gate_order_holds) plus REVOKE-gated
        // isolation is the whole contract.
    }

    /// Attack (4): all three retry classes are counted under one
    /// shared budget; the permanent leg prints once under the latch.
    #[test]
    fn budget_covers_all_retry_classes() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert_eq!(
            watch.matches("delete_refusals += 1").count(),
            3,
            "every retry class must be counted (unarmed, transient-gate, transient-mark)"
        );
        assert_eq!(
            watch
                .matches("delete_refusals <= PM_REFUSAL_PRINT_BUDGET")
                .count(),
            3,
            "every retry class must print under the shared budget"
        );
        assert_eq!(
            watch
                .matches("delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1")
                .count(),
            3,
            "every retry class must carry a suppression-marker arm"
        );
        // No unbudgeted print survives on a retry leg.
        assert!(
            !watch.contains("confirming next yield"),
            "an unbudgeted first-refusal print survived — R-PFD-R2-2 regressed"
        );
    }

    /// R-PFD-R3-1 (n): the oracle is presence∧snapshot-bearing, not
    /// pure presence. Pin the current truth — the arm refuses a
    /// slot-resident snapshot-less incarnation identically to an
    /// erased one, and no contract wording sharpened to
    /// "snapshot-bearing" exists in the deliverable docs. A
    /// corrective that tightens the wording (or adds a pure-presence
    /// door) flips this pin.
    #[test]
    fn oracle_contract_is_presence_and_snapshot() {
        let src = read_anchor(SYS);
        assert!(
            src.contains("fault snapshot is not available"),
            "the snapshot-None refuse leg moved — re-derive R-PFD-R3-1"
        );
        // Re-aim (merge cnode-gates-d1 window): R-PFD-R3-1 wording
        // landed — PM-FAILURE-DOMAIN.md now says the oracle is
        // presence∧snapshot-bearing. Assert the fixed truth.
        let doc = read_anchor("docs/tracku/PM-FAILURE-DOMAIN.md");
        assert!(
            doc.contains("snapshot-bearing"),
            "R-PFD-R3-1 wording regressed"
        );
    }

    /// R-PFD-R3-2 (n): the suppression marker is a global
    /// first-crossing — one shared `delete_refusals` counter and an
    /// `== BUDGET + 1` equality can fire for exactly one leg across
    /// the watch's whole life, not "one each". Pinned at current
    /// truth; per-class counters or a per-class marker flag flip it.
    #[test]
    fn suppression_marker_is_global_first_crossing() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert_eq!(
            watch.matches("let mut delete_refusals").count(),
            1,
            "one shared counter across all classes — the marker can fire only once globally"
        );
        assert!(
            watch.contains("transient-mark prints past budget suppressed"),
            "the transient-mark suppression marker moved"
        );
    }

    /// Attack (6): the slot census — 1063 is the probe, the pack
    /// survey bounds the empty band at 1064..1129, and `1064` appears
    /// in no init source outside the survey comment.
    #[test]
    fn slot_census_1063_1064_1129_holds() {
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("const PM_PROBE_TCB_SLOT: u64 = 1063;"),
            "PM_PROBE_TCB_SLOT moved off 1063"
        );
        assert!(
            src.contains("const PM_TCB_SLOT: u64 = 1060;"),
            "PM_TCB_SLOT moved off 1060"
        );
        let pack = read_anchor(PM_PACK);
        assert!(
            pack.contains("1064..1129"),
            "the pack survey must bound the empty band at 1064..1129"
        );
        for path in [INIT_PM, INIT_LOADER, INIT_MAIN] {
            let f = read_anchor(path);
            assert!(
                !f.contains("1064"),
                "{path} references slot 1064 — the surveyed-empty band regressed"
            );
        }
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r3-rev-1 |") || successor_admits(last),
            "pm-failure-domain-r3-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_failure_domain_r3;").count(),
            1,
            "r_rev_pm_failure_domain_r3 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_failure_domain_r3;"
                || successor_admits(last_mod.trim()),
            "r_rev_pm_failure_domain_r3 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_failure_domain_r3"),
            "MODS missing r_rev_pm_failure_domain_r3"
        );
        assert!(
            successor_admits("| pm-failure-domain-r3-rev-1 |"),
            "ROWS missing | pm-failure-domain-r3-rev-1 |"
        );
    }
}
