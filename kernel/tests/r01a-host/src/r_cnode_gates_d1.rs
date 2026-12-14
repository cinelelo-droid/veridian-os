//! Lane `corr/cnode-gates-d1` (r_cnode_gates_d1): the d-CG-1
//! corrective — audit/cnode-gates found `SYS_POLICY_INJECT` (35) and
//! `SYS_TCB_MIGRATE` (37) gating `Policy WRITE` but targeting a thread
//! by raw TID: no `Tcb` cap, no `ensure_tcb_target_isolation` — a
//! Policy-WRITE holder could reprioritize or migrate ANY thread
//! cross-root.
//!
//! Fix (orchestrator-authorized wire change, ABI-FREEZE-1.0 §13
//! amendment `cnode-gates-d1`): both doors gain a `Tcb`+WRITE cptr in a
//! previously spare register word — `RDX` for POLICY_INJECT, `R10` for
//! TCB_MIGRATE (both proven unread pre-amendment). The kernel resolves
//! the target `(idx, generation)` from the cap's binding via
//! `bound_tcb_thread_idx` and applies `ensure_tcb_target_isolation`
//! verbatim like every sibling TCB door; the raw `thread_idx_by_tid`
//! target lookup is gone — the wire TID fields (`rsi` /
//! `rules.target_tid`) survive only as fail-closed consistency checks
//! that must equal the cap-bound tid, never the lookup key.
//!
//! Callers: libveridian `policy_inject`/`tcb_migrate` take the cptr;
//! init + bootcheck `tcb_migrate` wrappers pass it through; the
//! bootcheck gauntlet's self-migration legs name the twins' own bound
//! Tcb caps (`BOOTCHECK_RX_TWIN_TCB_SLOT` 44 /
//! `BOOTCHECK_WORKER_TWIN_TCB_SLOT` 45 — minted by `spawn_role_twins`
//! into the domain's shared CSpace, so the same-root isolation arm
//! passes without REVOKE); the ai_daemon legs target the rx twin's cap
//! the same way. No extra provisioning was needed — the escape clause
//! was not exercised.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const SYSCALL: &str = "kernel/src/syscall/mod.rs";
    const SYSCALL_ABI: &str = "shared/src/syscall_abi.rs";
    const FREEZE_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const CONTRACT_DOC: &str = "docs/ring0/R0_E1_RING3_ABI_CONTRACT.md";
    const MATRIX_DOC: &str = "docs/audits/CNODE-GATES.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const LIBVERIDIAN: &str = "libveridian/src/syscalls.rs";
    const INIT_RT: &str = "init/src/runtime.rs";
    const BOOTCHECK_RT: &str = "bootcheck/src/runtime.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/cnode-gates-d1.cmd.txt";

    /// Slice a function body: from `anchor` (e.g. "fn foo(") to the
    /// next function declaration — robust against fn length drift.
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

    fn flat(src: &str) -> String {
        src.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    }

    /// The kernel gate: both doors keep Policy+WRITE on rdi AND gain a
    /// Tcb+WRITE target cap that binds the (idx, gen) pair and gates on
    /// the sibling isolation rule; the raw-TID lookup path is gone.
    #[test]
    fn kernel_doors_gate_cap_and_isolation() {
        let sc = read_anchor(SYSCALL);

        // POLICY_INJECT: the arm hands frame.rdx into sys_policy_inject
        // as the target tcb_cptr.
        let arm = arm_body(&sc, "SYS_POLICY_INJECT");
        assert!(
            arm.contains("sys_policy_inject(frame.rdi, frame.rsi, frame.rdx, caller_idx)"),
            "SYS_POLICY_INJECT arm does not pass frame.rdx as tcb_cptr"
        );
        let pi = fn_body(&sc, "fn sys_policy_inject(");
        for needle in [
            "lookup_typed_cptr(policy_cptr, CapType::Policy, CapRights::WRITE)",
            "lookup_typed_cptr(tcb_cptr, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "thread_cspace_root_handle(target_idx, Some(target_gen))",
            "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
            "rules.target_tid != cap_tid",
        ] {
            assert!(
                pi.contains(needle),
                "POLICY_INJECT lost d-CG-1 gate `{needle}`"
            );
        }
        assert!(
            !pi.contains("thread_idx_by_tid"),
            "POLICY_INJECT still resolves the target by raw TID — d-CG-1 unfixed"
        );

        // TCB_MIGRATE: Policy WRITE on rdi, Tcb WRITE on r10, cap-bound
        // (idx, gen), isolation, and the rsi tid reduced to a
        // consistency check.
        let tm = arm_body(&sc, "SYS_TCB_MIGRATE");
        for needle in [
            "lookup_typed_cptr(frame.r10, CapType::Tcb, CapRights::WRITE)",
            "bound_tcb_thread_idx(&tcb_cap)",
            "thread_cspace_root_handle(target_idx, Some(target_gen))",
            "ensure_tcb_target_isolation(caller_root, target_root, &tcb_cap)",
            "target_tid does not match the Tcb cap binding",
            "CapType::Policy",
        ] {
            assert!(
                tm.contains(needle),
                "TCB_MIGRATE lost d-CG-1 gate `{needle}`"
            );
        }
        assert!(
            !tm.contains("thread_idx_by_tid"),
            "TCB_MIGRATE still resolves the target by raw TID — d-CG-1 unfixed"
        );
        // The migrate effect still rides the bound pair with the
        // self-migration fast path.
        for needle in [
            "request_current_thread_migration(",
            "migrate_thread_core(target_idx, target_cpu, Some(target_gen))",
        ] {
            assert!(tm.contains(needle), "TCB_MIGRATE lost `{needle}`");
        }
    }

    /// The wire shape: both ABI register maps, the freeze-doc rows, the
    /// contract rows, and the §13 amendment marker name the new
    /// tcb_cptr argument; the manifest carries the amendment.
    #[test]
    fn wire_shape_and_freeze_amendment() {
        let abi = read_anchor(SYSCALL_ABI);
        for needle in [
            "| `SYS_POLICY_INJECT` | policy_cptr | rules_ptr | tcb_cptr |",
            "| `SYS_TCB_MIGRATE` | policy_cptr | tid | cpu | tcb_cptr |",
        ] {
            assert!(abi.contains(needle), "register-map row missing `{needle}`");
        }
        let freeze = read_anchor(FREEZE_DOC);
        for needle in [
            "| 35 | `SYS_POLICY_INJECT` | RDI=policy, RSI=`PolicyRules` ptr, RDX=tcb |",
            "| 37 | `SYS_TCB_MIGRATE` | RDI=policy, RSI=target_tid, RDX=target_cpu, R10=tcb |",
            "cnode-gates-d1 (d-CG-1 corrective",
            "| corr/cnode-gates-d1 |",
        ] {
            assert!(freeze.contains(needle), "ABI-FREEZE missing `{needle}`");
        }
        let contract = read_anchor(CONTRACT_DOC);
        for needle in [
            "| 35 | `SYS_POLICY_INJECT` | RDI=policy_cptr, RSI=user ptr to `PolicyRules`, RDX=tcb_cptr |",
            "| 37 | `SYS_TCB_MIGRATE` | RDI=policy_cptr, RSI=target_tid, RDX=target_cpu, R10=tcb_cptr |",
        ] {
            assert!(contract.contains(needle), "contract row missing `{needle}`");
        }
        // The freeze manifest carries the amendment marker covering the
        // drifted rows (the gate refuses uncovered drift).
        let manifest = read_anchor(MANIFEST);
        assert!(
            manifest.contains("cnode-gates-d1 (d-CG-1 corrective"),
            "manifest lacks the cnode-gates-d1 amendment row"
        );
    }

    /// Every caller threads the target Tcb cap through to the right
    /// register; the bootcheck self-migration legs name the twins' own
    /// bound caps (slots 44/45 in the shared domain CSpace — same-root,
    /// so isolation passes without REVOKE).
    #[test]
    fn callers_pass_target_tcb_caps() {
        let lv = flat(&read_anchor(LIBVERIDIAN));
        for needle in [
            "pubfnpolicy_inject(policy_cptr:u64,rules:&PolicyRules,tcb_cptr:u64)",
            "pubfntcb_migrate(policy_cptr:u64,tcb_cptr:u64,target_tid:u64,target_cpu:u64,)",
            "syscall(SYS_TCB_MIGRATE,policy_cptr,target_tid,target_cpu,tcb_cptr,0)",
        ] {
            assert!(lv.contains(needle), "libveridian missing `{needle}`");
        }
        // POLICY_INJECT arg order: rdi=policy, rsi=rules_ptr, rdx=tcb.
        assert!(
            lv.contains("SYS_POLICY_INJECT,policy_cptr,rulesas*constPolicyRulesasu64,tcb_cptr,"),
            "policy_inject does not place tcb_cptr in arg3 (RDX)"
        );

        for rt in [INIT_RT, BOOTCHECK_RT] {
            let f = flat(&read_anchor(rt));
            for needle in [
                "fntcb_migrate(tcb_cptr:u64,target_tid:u64,target_cpu:u64)",
                "SYS_TCB_MIGRATE,CPTR_POLICY_CAP,target_tid,target_cpu,tcb_cptr,0",
            ] {
                assert!(f.contains(needle), "{rt} missing `{needle}`");
            }
        }

        let g = flat(&read_anchor(GAUNTLET));
        // r01c2 receiver self-migrations (rx twin's own cap, slot 44).
        for needle in [
            "tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT,thread_id(),3)",
            "tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT,thread_id(),0)",
            "tcb_migrate(BOOTCHECK_RX_TWIN_TCB_SLOT,thread_id(),2)",
            // r01c2 worker self-migrations (worker twin's cap, slot 45).
            "tcb_migrate(BOOTCHECK_WORKER_TWIN_TCB_SLOT,thread_id(),3)",
            "tcb_migrate(BOOTCHECK_WORKER_TWIN_TCB_SLOT,thread_id(),0)",
        ] {
            assert!(
                g.contains(needle),
                "gauntlet self-migration missing `{needle}`"
            );
        }
        // ai_daemon targets its migration subject through that subject's
        // own bound cap. Re-aim (orch4-smpload): the subject moved from the
        // rx twin (always blocked in recv -> refused as non-Ready) to the
        // worker twin; the target is still named by its bound Tcb cap
        // (slot 45), never a bare TID, so the cap-target invariant holds.
        for needle in [
            "SYS_TCB_MIGRATE,CPTR_POLICY_CAP,worker_tid,dstasu64,BOOTCHECK_WORKER_TWIN_TCB_SLOT,0",
            "SYS_POLICY_INJECT,CPTR_POLICY_CAP,&rulesas*constPolicyRulesasu64,BOOTCHECK_RX_TWIN_TCB_SLOT,0,0",
        ] {
            assert!(g.contains(needle), "ai_daemon call missing `{needle}`");
        }
    }

    /// The audit doc's disposition flips to fixed: both matrix rows
    /// read sound and §10 records the corrective.
    #[test]
    fn defect_disposition_is_fixed() {
        let doc = read_anchor(MATRIX_DOC);
        for needle in [
            "| `SYS_POLICY_INJECT` (35) | Policy cptr rdi + Tcb cptr rdx | `WRITE` + `WRITE` |",
            "| `SYS_TCB_MIGRATE` (37) | Policy cptr rdi + Tcb cptr r10 | `WRITE` + `WRITE` |",
            "d-CG-1 (defect, FIXED by corr/cnode-gates-d1)",
        ] {
            assert!(doc.contains(needle), "CNODE-GATES.md missing `{needle}`");
        }
        assert!(
            !doc.contains("defect candidate d-CG-1"),
            "CNODE-GATES.md still lists d-CG-1 as an open defect candidate"
        );
    }

    /// Deliverables present: ledger row, sidecar, admits.
    #[test]
    fn deliverables_present() {
        let ledger = read_anchor(TRACK_U);
        assert!(
            ledger.contains("| cnode-gates-d1 |"),
            "TRACK-U ledger row missing"
        );
        let s = read_anchor(SIDECAR);
        for needle in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(s.contains(needle), "sidecar missing `{needle}`");
        }
        assert!(
            successor_admits("pub mod r_cnode_gates_d1;"),
            "MODS missing"
        );
        assert!(successor_admits("| cnode-gates-d1 |"), "ROWS missing");
    }
}
