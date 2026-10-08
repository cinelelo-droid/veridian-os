//! Lane `rev/cnode-gates-d1-1` (r_rev_cnode_gates_d1): hostile review
//! of the merged `corr/cnode-gates-d1` corrective (squash `3bb2feb4`,
//! merges `d5901b7b`/`8813e2f7` on `hoplite/parion-f1e092d0`), which
//! fixed audit defect d-CG-1 — `SYS_POLICY_INJECT` (35) and
//! `SYS_TCB_MIGRATE` (37) gated `Policy`+WRITE but targeted threads by
//! raw TID via `thread_idx_by_tid` — by taking a `Tcb`+WRITE cptr in
//! previously spare registers (RDX arg-3 for 35, R10 arg-4 for 37),
//! resolving `(idx, gen)` via `bound_tcb_thread_idx`, applying
//! `ensure_tcb_target_isolation` verbatim, and demoting the wire tid
//! fields to fail-closed consistency checks (§13 amendment
//! `cnode-gates-d1`).
//!
//! Verdict SOUND — 0c/0M/0m/3n (`docs/audits/REV-CNODE-GATES-D1.md`).
//! All seven briefed attack vectors resolve clean at mechanism level;
//! these pins bind the reviewed truth — the spare-register provenance,
//! the fail-closed lattice, the sibling-verbatim isolation predicate,
//! the amendment drift bound, the twins' full-rights mints, the
//! single surviving `thread_idx_by_tid` (BIND_THREAD, where tid→thread
//! resolution is the verb's own semantics), the three nit shapes at
//! current truth (a future corrective flips them), and the pre-fix
//! needle-absence evidence that makes the corr lane's pins defect-
//! binding rather than presence-only.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CAPABILITY: &str = "kernel/src/cap/capability.rs";
    const SCHEDULER: &str = "kernel/src/sched/scheduler.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const ENTRY: &str = "kernel/src/arch/x86_64/syscall.rs";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const REV_DOC: &str = "docs/audits/REV-CNODE-GATES-D1.md";
    const MATRIX_DOC: &str = "docs/audits/CNODE-GATES.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-cnode-gates-d1-1.cmd.txt";

    /// Slice a function body: from `anchor` to the next fn decl.
    fn fn_body<'a>(src: &'a str, anchor: &str) -> &'a str {
        let i = src.find(anchor).unwrap_or_else(|| panic!("{anchor} gone"));
        let bytes = src.as_bytes();
        let mut j = i + anchor.len();
        while j < bytes.len() {
            if bytes[j] == b'\n' {
                let rest = src[j + 1..].trim_start_matches([' ', '\t']);
                if rest.starts_with("fn ")
                    || rest.starts_with("pub fn ")
                    || rest.starts_with("pub(crate) fn ")
                    || rest.starts_with("pub(super) fn ")
                    || rest.starts_with("pub const fn ")
                    || rest.starts_with("pub(crate) const fn ")
                {
                    return &src[i..j];
                }
            }
            j += 1;
        }
        &src[i..]
    }

    /// Slice a syscall-dispatch arm: `SYS_X =>` through the next
    /// arm header (`\n` + 8 spaces + `SYS_`).
    fn arm_body<'a>(src: &'a str, arm: &str) -> &'a str {
        let pat = format!("{arm} =>");
        let i = src.find(&pat).unwrap_or_else(|| panic!("{pat} arm gone"));
        let rel = src[i + pat.len()..]
            .find("\n        SYS_")
            .unwrap_or(src.len() - i - pat.len());
        &src[i..i + pat.len() + rel]
    }

    /// Attack (1): the spare-register claim holds at merged truth —
    /// RDX enters `sys_policy_inject` as the tcb_cptr argument and R10
    /// is the TCB_MIGRATE arm's cptr; the entry trampoline pushes both
    /// registers into the SyscallFrame and the libveridian syscall()
    /// maps arg3→rdx / arg4→r10.
    #[test]
    fn spare_register_provenance() {
        let sc = read_anchor(SYSCALL);
        let arm = arm_body(&sc, "SYS_POLICY_INJECT");
        assert!(
            arm.contains("sys_policy_inject(frame.rdi, frame.rsi, frame.rdx, caller_idx)"),
            "POLICY_INJECT arm no longer hands frame.rdx to sys_policy_inject"
        );
        let tm = arm_body(&sc, "SYS_TCB_MIGRATE");
        assert!(
            tm.contains("lookup_typed_cptr(frame.r10, CapType::Tcb, CapRights::WRITE)"),
            "TCB_MIGRATE arm no longer reads frame.r10 as the Tcb cptr"
        );
        let entry = read_anchor(ENTRY);
        for needle in ["\"push rdx\"", "\"push r10\""] {
            assert!(
                entry.contains(needle),
                "syscall entry no longer pushes `{needle}` into the frame"
            );
        }
        let lv = read_anchor(LIBVERIDIAN);
        for needle in ["inout(\"rdx\") arg3", "inout(\"r10\") arg4"] {
            assert!(
                lv.contains(needle),
                "libveridian syscall() lost the `{needle}` arg mapping"
            );
        }
    }

    /// Attack (2)+(6): the cap is the sole target authority on both
    /// doors and the fail-closed lattice is complete — typed WRITE
    /// lookup, bound (idx, gen) probe, isolation, wire-tid consistency
    /// check; `thread_idx_by_tid` survives exactly once in the whole
    /// dispatcher (the SYS_TCB_BIND_THREAD arm, where a tid names the
    /// thread being bound — the verb's own semantics, still behind
    /// Tcb+WRITE + isolation).
    #[test]
    fn fail_closed_lattice_and_no_raw_tid_residue() {
        let sc = read_anchor(SYSCALL);
        assert_eq!(
            sc.matches("thread_idx_by_tid").count(),
            1,
            "thread_idx_by_tid call sites drifted — only SYS_TCB_BIND_THREAD may resolve by raw tid"
        );
        let bind = arm_body(&sc, "SYS_TCB_BIND_THREAD");
        for needle in [
            "thread_idx_by_tid(frame.rsi)",
            "lookup_typed_cptr(frame.rdi, CapType::Tcb, CapRights::WRITE)",
            "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
        ] {
            assert!(
                bind.contains(needle),
                "SYS_TCB_BIND_THREAD lost a gate `{needle}`"
            );
        }
        let pi = fn_body(&sc, "fn sys_policy_inject(");
        for needle in [
            "lookup_typed_cptr(tcb_cptr, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
            "rules.target_tid != cap_tid",
        ] {
            assert!(
                pi.contains(needle),
                "sys_policy_inject lost lattice member `{needle}`"
            );
        }
        let tm = arm_body(&sc, "SYS_TCB_MIGRATE");
        for needle in [
            "lookup_typed_cptr(frame.r10, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
            "target_tid does not match the Tcb cap binding",
        ] {
            assert!(
                tm.contains(needle),
                "SYS_TCB_MIGRATE lost lattice member `{needle}`"
            );
        }
        // Every effect-bearing mutator still re-checks the probed
        // generation inside its own hold — a probe→effect recycle can
        // never land on a stale incarnation.
        let sched = read_anchor(SCHEDULER);
        for f in [
            "fn migrate_thread_core(",
            "fn request_current_thread_migration(",
            "fn set_thread_priority(",
        ] {
            let body = fn_body(&sched, f);
            assert!(
                body.contains("entry.tcb.generation != expected_gen"),
                "{f} lost the in-hold generation re-check"
            );
        }
    }

    /// Attack (3)+(5): the isolation predicate is sibling-verbatim
    /// (same-root or REVOKE on the presented cap, generation-exact
    /// root handles) and the twins' caps satisfy the WRITE gate by
    /// construction — retype mints `family ∩ REVOKE` unconditionally
    /// and `Tcb.family_mask()` is ALL, so slots 44/45 hold full-rights
    /// Tcb caps in the domain's shared CSpace (same-root arm).
    /// R-CGD1-3 is pinned here: the REVOKE arm is mint-reachable by
    /// any Untyped-authority domain — parity with every sibling TCB
    /// door, not a stronger property than the matrix's "isolation".
    #[test]
    fn isolation_predicate_and_twin_cap_rights() {
        let h = read_anchor(HELPERS);
        let iso = fn_body(&h, "fn ensure_tcb_target_isolation(");
        for needle in [
            "caller_root == target_root || tcb_cap.has_right(CapRights::REVOKE)",
            "target thread outside caller CSpace root (REVOKE right required for cross-root control)",
        ] {
            assert!(
                iso.contains(needle),
                "isolation predicate lost `{needle}`"
            );
        }
        let cap = read_anchor(CAPABILITY);
        let mk = fn_body(&cap, "pub const fn created_cap_rights(");
        assert!(
            mk.contains("family.0 & CapRights::REVOKE.0"),
            "created_cap_rights no longer mints family∩REVOKE — the twin caps' rights story changed"
        );
        let fam = fn_body(&cap, "pub const fn family_mask(");
        assert!(
            fam.contains("CapRights::ALL"),
            "Tcb family mask no longer reaches ALL"
        );
        let g = read_anchor(GAUNTLET);
        let twins = fn_body(&g, "pub(crate) fn spawn_role_twins(");
        for needle in [
            "BOOTCHECK_RX_TWIN_TCB_SLOT",
            "BOOTCHECK_WORKER_TWIN_TCB_SLOT",
            "retype_tcb(slot)",
            "tcb_create(slot, arg0)",
        ] {
            assert!(
                twins.contains(needle),
                "spawn_role_twins lost `{needle}` — slot-44/45 WRITE mint story changed"
            );
        }
    }

    /// The three filed nits pinned at current truth — a future
    /// corrective flips these assertions.
    #[test]
    fn nit_shapes_at_current_truth() {
        let sc = read_anchor(SYSCALL);
        // R-CGD1-1: the 37 arm's consistency check tolerates an emptied
        // slot via unwrap_or(u64::MAX) where 35's sibling check refuses
        // via ok_or — unreachable to a bad effect (the mutators' gen
        // re-checks above pin the fail-closed floor).
        let tm = arm_body(&sc, "SYS_TCB_MIGRATE");
        assert!(
            tm.contains("scheduler::with_tcb_mut(target_idx, |tcb| tcb.tid).unwrap_or(u64::MAX)"),
            "R-CGD1-1 resolved? TCB_MIGRATE tid check no longer unwrap_or(u64::MAX)"
        );
        let pi = fn_body(&sc, "fn sys_policy_inject(");
        assert!(
            pi.contains("with_tcb_mut(target_idx, |tcb| tcb.tid)")
                && pi.contains("ok_or(\"TCB object bound thread no longer exists\")?"),
            "sys_policy_inject's cap_tid read no longer fails closed via ok_or"
        );
        // R-CGD1-2: the application arm still falls through to Ok(())
        // when the slot emptied between the cap_tid read and the
        // THREADS lock (pre-existing shape, narrowed not closed).
        assert!(
            pi.contains("if let Some(ref mut entry) = *thread") && pi.contains("    }\n    Ok(())"),
            "R-CGD1-2 resolved? sys_policy_inject's None fall-through is gone"
        );
    }

    /// Attack (4): the §13/§8 amendment shape — the manifest carries
    /// exactly one `cnode-gates-d1` marker and the freeze doc's
    /// amendment row names only the two dispatch bodies + rows 35/37
    /// drift it covers.
    #[test]
    fn amendment_shape_is_bounded() {
        let manifest = read_anchor(MANIFEST);
        assert_eq!(
            manifest
                .matches("cnode-gates-d1 (d-CG-1 corrective")
                .count(),
            1,
            "manifest amendment marker count drifted"
        );
        let freeze = read_anchor(FREEZE_DOC);
        assert_eq!(
            freeze.matches("cnode-gates-d1 (d-CG-1 corrective").count(),
            1,
            "freeze-doc amendment row count drifted"
        );
        assert!(
            freeze.contains("previously spare register word (RDX arg-3 for 35, R10 arg-4 for 37"),
            "amendment row lost the spare-register provenance clause"
        );
        let abi = read_anchor(SYSCALL_ABI);
        for needle in [
            "| `SYS_POLICY_INJECT` | policy_cptr | rules_ptr | tcb_cptr |",
            "| `SYS_TCB_MIGRATE` | policy_cptr | tid | cpu | tcb_cptr |",
        ] {
            assert!(abi.contains(needle), "register-map row lost `{needle}`");
        }
    }

    /// Attack (7) + disposition: the review records the pre-fix
    /// needle-absence evidence that makes the corr lane's pins
    /// defect-binding (every asserted needle absent at `3bb2feb4^`),
    /// and the matrix keeps the fixed disposition.
    #[test]
    fn review_records_prefix_failure_evidence() {
        let doc = read_anchor(REV_DOC);
        for needle in [
            "Verdict: **SOUND**",
            "R-CGD1-1",
            "R-CGD1-2",
            "R-CGD1-3",
            "sys_policy_inject(frame.rdi, frame.rsi, frame.rdx, caller_idx)` — 0",
            "VERIFIED",
        ] {
            assert!(doc.contains(needle), "REV doc missing `{needle}`");
        }
        let matrix = read_anchor(MATRIX_DOC);
        assert!(
            matrix.contains("d-CG-1 (defect, FIXED by corr/cnode-gates-d1)"),
            "CNODE-GATES.md lost the fixed disposition"
        );
    }

    /// Deliverables present: ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| cnode-gates-d1-rev-1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_rev_cnode_gates_d1;"),
            "MODS missing"
        );
        assert!(successor_admits("| cnode-gates-d1-rev-1 |"), "ROWS missing");
    }
}
