# WORKORDER-PHASE14.md — Hand-off for Phase 14 (R0.5 implementation)

Audience: an implementing AI session with direct repo + build + QEMU access.
Author: architect-of-record (solo continuation line). Status: RATIFIED for
hand-off. Everything below is verified fact unless explicitly marked
otherwise. When you discover a contradiction with this document, STOP and
re-verify before acting on either claim — do not silently pick one.

The binding contract is `PLAN-PHASE14.md` plus the **RATIFIED-AMENDED**
`docs/ring0/R0_5_COMMON_VIRTUALIZATION_ABI.md` (verdict §7.4, commit
`c71e16a`) and the policy note `shared/src/r05_vm_policy.rs`. **This is an
implementation phase** — the first one on the R0.5 surface. The verdict's
rule binds throughout: §9 is implemented *exactly as written*; a
discovered impossibility is a STOP-and-report, never improvisation.

---

## 0. Base state (do not re-derive; verify once)

| Item | Value |
|---|---|
| Repository | github.com/cinelelo-droid/veridian-os (remote `origin`) |
| Branch | `hoplite/parion-f1e092d0` |
| Expected head at start | `c71e16a` (architect final verdict) + this plan/workorder commit. If the remote moved, `git log` first and re-baseline. |
| FIRST ACTION | `git push origin hoplite/parion-f1e092d0` for anything pending; verify the remote head. Push each step commit as it lands. |
| Toolchain | pinned `nightly-2026-09-02`. Never change it. |
| Sandbox | QEMU/TCG only (record the QEMU version in each sidecar — the phase-12/13 sandbox ran 10.2.1). KVM/VT-x/VT-d host-gated. |
| Gates at base | checks ×{default, pi-inheritance+bringup, pi-inheritance-order+bringup} 0 errors; r01a 944/0/19; platform 1109/0; component 272+453/0; VFS 1186/0(+1); shared 2/0; default TCG smoke PASS. |

### Environment landmines (carried — each cost a debugging cycle)

1. Host tests from a NEUTRAL CWD with `RUST_MIN_STACK=16777216
   --test-threads=1`. In-repo `cargo test` hits the documented
   build-std E0152 artifact — it is environment noise, not a regression
   (recorded in the 13.5 sidecar).
2. Identity checks fresh-vs-fresh only.
3. `cargo fmt` on the kernel crate reformats ~76 files — never broadly.
4. No interpreter heredocs — `printf` octal or script files.
5. sha2 keeps `force-soft`.
6. Lock-order law inviolable; fail-closed over panic on
   syscall-reachable paths; never weaken/skip/delete a test.
7. The arch fastpaths' copyout-free gates and reply-chain pairing are
   invariants (10.1); `in("r15") 0u64` on any new IPC wrapper.
8. `pi-inheritance`/`pi-inheritance-order` stay OFF the default profile.
9. ADR-0010 is RATIFIED-B: replies carry word0+label+caps only — do not
   "fix" the REPLY_RECV register allocation; it is the final contract.
10. Kernel `default = []` (kernel/Cargo.toml:7): `hypervisor-vmx`,
    `hypervisor-svm`, `hypervisor`, `hypervisor-smoke`,
    `hypervisor-linux-smoke` are OFF the default profile. The Vm-family
    object model and syscalls land **unconditionally** — the ABI is the
    contract — and creation fails closed when no backend feature is
    compiled or the CPU probe fails. Backend entry/exit stays behind
    the existing feature flags.

### Evidence/commit protocol (every step, no exceptions)

Sidecar `kernel/logs/solo-integration/<step>-<name>.cmd.txt`
(timestamp, runner, commands, markers with line numbers, root-cause
narratives); PLAN-PHASE14.md sequencing ledger updated in the same
commit; message style `phase14 14.x (TRACK): …` with the
`Co-authored-by: Lelo Cinê <cinelelo@gmail.com>` trailer; push each
commit. Kernel steps run the full gate set for every touched profile.

---

## 1. Step-by-step instructions

Read `PLAN-PHASE14.md` fully first — it pins the ABI surface (CapTypes
14/15/16, syscalls 50–59, the no-destroy-verbs rule) and the per-step
contracts. The R0_5 doc's §1 (object model), §2 (op table + mappings),
§3 (exit taxonomy), §9 (teardown protocol incl. A-13-1..3) are the
semantics you implement.

### 14.1 (A1) — Object model + creation surface

Anchors: `capability.rs` `CapType` (next-free 14–16), `space.rs`
`register_created_vspace` pattern (`syscall/mod.rs:2241`), the
`SYS_VSPACE_CREATE` shape (`syscall/mod.rs:2228-2248`), the
`mint_device_capability` precedent (`virtio/handoff.rs:188`) for how a
broker-minted authority cap reaches a component's CSpace. Verify the
ADR-0005 grant surface before binding the `SYS_VM_CREATE` gate
predicate; record the concrete predicate in the step report as a named
decision. `SYS_VM_DERIVE_GMEM` must produce the `GuestMemory` cap as a
CDT **child** of the `Vm` cap's node — §9.8's ancestry invariant
depends on it. Update `shared/src/syscall_abi.rs` in the same commit.

### 14.2 (A2) — Memory + control-plane ops

`SYS_GMEM_MAP` enforces the policy-note double-check: `WRITE` on the
`GuestMemory` cap AND `WRITE` on every backing `Frame` cap. Perms map
to `EptPerms`/`NptPerms` per §2.3. Control ops (`INJECT_INTERRUPT`,
`SET_MSR_INTERCEPT`, `SET_IO_INTERCEPT`) per §2.1/§2.4. Backend rows
not yet implementable return the typed unsupported error — never a
silent no-op.

### 14.3 (A3) — `run`/`pause` + §9.4 entry contract

The entry sequence is the contract — implement it in the order §9.4
specifies, including `active_vcpu` as an atomic cell (A-13-1) and the
atomic run-CPU mask (A-13-2). Before writing the SVM path, check
whether the sandbox's QEMU/TCG actually executes `vmrun` (the phase-12
`run_svm_*` smoke is the precedent to verify); if it cannot, land the
code, mark runtime host-gated, and record — do not fake it. `VMLAUNCH`
runtime is host-gated in any case.

### 14.4 (A4) — §9 teardown machinery

The ratified contract inside `destroy_cspace`: `teardown_rank` order,
park gate + latch-release-on-skip, the `delete_thread` `active_vcpu`
refusal (scheduler.rs:2981-2986 discipline — refuse, undo the dying
mark, `Err`), per-entry detach + slot-clearing in the `vcpu_table`
drop (A-13-3), the validity-aware `object_referenced` scoped to
Vm-family objects (§9.8.3), the run-history flush or the recorded
broadcast simplification, quarantine-not-panic. The §9.7 failure table
is the test list — every row must have a host test.

### 14.5 (B1) — VMM consumer skeleton

libveridian bindings + a minimal component driving
create → derive-gmem → map → create-vcpu → run-to-first-exit →
`SYS_PROCESS_EXIT`. Exercise the real teardown path (process exit runs
`destroy_cspace` — the §9 pass). Runtime evidence TCG-only or
host-gated, recorded honestly.

### 14.6 (D1) — Closure

Full gates across all profiles **including the hypervisor feature
profiles**; THREAT_MODEL + RING0_ROADMAP; host-gated opens re-recorded
verbatim; closing report to the architect.

---

## 2. Forbidden (binding)

- No deviation from the ratified §9/§2/§3 semantics; an impossibility is
  a STOP-and-report.
- No `SYS_VM_DESTROY`-class verbs — destruction is §9 lifecycle only.
- No new rights bits; `EXECUTE` is never legal on Vm-family caps.
- No weakening fail-closed / lock-order / no-broad-fmt rules.
- No PI or I.3B work.
- Host-gated claims require host evidence; TCG-only is recorded as
  TCG-only.
- Toolchain pin and sha2 `force-soft` never change.
- Never weaken a test; unproducible evidence = STOP-and-report.

## 3. Host-gated open (owner-side, re-record verbatim in every closure)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. PS1 twin native PowerShell 5.1 execution + cmp vs bash.
4. Multi-AMD-unit flush runtime.
5. Multi-AP runtime exercise of the AUD-055 gate.
6. VMX launch runtime on real VT-x hardware.
7. D1/D2/D3a/D3b storage-profile runtime markers (commands in the
   D2/D3a/D3b sidecars; cap-transfer copy-semantics on the D3b run).
8. SVM-side runtime verification (F-12-5).
9. r01c2 documented-blocked; smp=1 BspOnly external classification.
10. **NEW:** real-CPU `vmrun`/`vmlaunch` of the §9.4 entry contract and
    the §9 teardown pass (TCG coverage, if any, is recorded as TCG-only).
