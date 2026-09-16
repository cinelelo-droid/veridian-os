# PLAN-PHASE22 — Track E: Ring-3 ABI Contract + Surface Audit

**Base:** `hoplite/parion-f1e092d0` @ `71294ea` (Phase 21 closed —
R0.10 CONFORMANT `d75a669f`, accepted range `707fd3f4..78abe4a4`).
**Track:** E — Ring-3 ABI/services. Required for the C+E convergence
that precedes R0.12 (ABI freeze), and consumed by R0.8 (driver
domains/VMM Ring 3).
**Why now:** Track C is closed at the software/TCG boundary (R0.9 +
R0.10). Everything Track-B/D still open is hardware-bound. Track E is
the only critical-path work that is fully host-doable — and the ABI
surface has grown (~40 syscalls across the 0–39, 50–59, 60–69 blocks;
error space `u64::MAX-1..MAX-10`) without a normative Ring-3 contract:
`ABI_POLICY.md` is an R0.0 scaffold that predates every VM/DMA object.

## What this phase produces

1. **The normative Ring-3 contract** — the document R0.12 will freeze
   and R0.8 will consume: complete syscall table (numbers, register
   convention, per-syscall authority/rights requirements, error
   taxonomy), the boot capability environment handed to a fresh
   Ring-3 process, the fault model (handler binding, snapshot, reply),
   the notification model (SIGNAL/WAIT semantics, driver-facing
   signalers), the cap-environment lifecycle visible to Ring-3, and
   the versioning story (major/minor/feature-bitmap per ABI_POLICY).
2. **A wrapper-fidelity audit** — `libveridian/src/syscalls.rs` and
   `vmm_smoke` against the contract + dispatcher: number, registers,
   error handling per wrapper; any mismatch is a silent contract break.
3. **An adversarial audit** of the Ring-3 surface itself — per-syscall
   argument validation, authority checks, generation-exact resolution
   (post-20.6a), error-space consistency, and the contract vs source.
4. Corrective cycle(s) on findings, then closure.

## Architect rulings

### R-22-1 — contract before freeze, explicitly non-final

The contract is normative for *conformance review*, not a freeze. The
freeze is R0.12's job after C+E convergence. The document must say
which parts are stable (numbers/discriminants in use) vs provisional
(the pending decisions in ABI_POLICY: exit formats, queue/event model,
snapshots, dirty tracking, huge pages, nested virt, APICv/AVIC) vs
explicitly deferred (SharedFrame ABI — the R0.1B.4 deferral stands:
IPC has no authority to create mappings for SharedFrame).

### R-22-2 — the Ring-3-visible surface only

Scope is what Ring-3 can observe/reach: syscall numbers, registers,
errors, caps received at boot, fault/notification semantics. Kernel
internals already audited (cap lifecycle, reclaim, concurrency) are
context, not re-audit targets. New syscall numbers or error codes
proposed during the phase are ABI amendments requiring architect
review (the A-20-1 discipline).

### Standing constraints

Unchanged: generation-exact identity, fail-closed, no hardware claims
(host/TCG evidence only), no `cargo fmt --all`, sidecar per step,
ledger per commit, one commit per step.

## Step table

| Step | Task | Depends |
|---|---|---|
| 22.0 | Architect: this plan + roadmap pointer | — |
| 22.1 | `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`: full syscall table (0–66 + reserved), register convention per class (read the dispatcher — RDI/RSI/RDX/R10/R8 pattern and any deviations), error-space taxonomy with every discriminant's semantics, per-syscall required rights + object types, boot capability environment (root cnode layout, bootinfo, initial caps), fault model (SYS_TCB_SET_FAULT_HANDLER/FAULT_REPLY/FAULT_GET_SNAPSHOT), notification model (SIGNAL/WAIT/IRQ_ACK/bind), cap-environment lifecycle (retype/mint/copy/move/revoke/rights masking from Ring-3's view), versioning per ABI_POLICY, stability classification per R-22-1. Also refresh ABI_POLICY.md stale claims (VM/DMA objects now exist) | 22.0 |
| 22.2 | Wrapper-fidelity audit: `libveridian/src/syscalls.rs` + `vmm_smoke` vs contract + dispatcher — every wrapper's number/register/error handling; report mismatches as findings, fix trivial ones, file the rest | 22.1 |
| 22.3 | GLM-5.3 adversarial audit of the Ring-3 surface (engagement brief `AUDIT-BRIEF-PHASE22-22.3.md`): per-syscall argument validation + authority checks + error consistency; contract vs source; wrapper fidelity re-check. Carries F-22-1/2/4/8/9/10 for verify+severity plus architect-filed F-22-11 (RFLAGS smuggling — FMASK masks IF only; DF reverses `usercopy` `rep movsb`, TF→#DB livelock, NT→iret task-switch) and F-22-12 (exit `swapgs`→`sysretq` window runs interrupts on user GS) | 22.1 + 22.2 |
| 22.4+ | Corrective cycle per findings — one commit per finding group, mutation-sensitive tests, re-review until verdict | 22.3 |
| 22.x | Closure: Track-E position recorded, docs sync, ledger close, roadmap update | all |

## Carry-over bookkeeping

Inherited unchanged (hardware-bound): G-19-1 (reclaim thread — ruled
R-20-1), G-19-2b (EPT/NPT shootdown), A-18-a/c, F-8, LAST_SWITCHED_OUT
raw-APIC bound (cpu≥4), I.3B HOLD (KVM multi-AP), SharedFrame ABI
deferral (R0.1B.4). New items become corrective work or named
deferrals.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 22.0 | done | this plan + roadmap sync | — | architect |
| 22.1 | done | `R0_E1_RING3_ABI_CONTRACT.md` normative (syscalls 0–69, error taxonomy, rights/types, boot env, fault+notification models, lifecycle, versioning, stability); `ABI_POLICY.md` refreshed; twin drift fixed (`SYS_RECV` R14, 4 MiB bootstrap untyped, `CAP_TYPE_DMA_DOMAIN=17` added matching kernel discriminant); dispatcher comment fix. Findings F-22-1..4 filed for 22.2/22.4. | r22-1-ring3-abi-contract | abi_gates replica green (parity 80, dense 0–69, 10 errs, DMA pin, INV-POSIX); `cargo check -p veridian-shared` clean |
| 22.2 | done | wrapper-fidelity audit: all 36 libveridian wrappers + vmm_smoke + raw-asm sites vs contract/dispatcher. Fixed: `ipc_receive_zero_copy` out-ptr RSI→R14 (dormant — out struct was never written); `ipc_call` badge/sender_tid garbage mapping zeroed; `vm_create`/`vcpu_create` typed-error band holes (`VM_DENIED`/`VM_INVALID` leaked into `Ok`); `types::CapType` realigned to kernel discriminants; vmm_smoke `CAP_TYPE_FRAME` now shared const. Filed: F-22-1 (REPLY_RECV extra-words), F-22-2 (receive window unconsumed), F-22-4 (`SELF_CNODE<<6` idiom), F-22-8 (non-CALL reply target RSI-as-out-ptr, contract §3.6.13), F-22-9 (wrapper coverage note), F-22-10 (stale extended regs). No ABI change needed — stop condition not triggered. | r22-2-wrapper-fidelity | `cargo check` libveridian/vmm_smoke/vision_agent/llm_agent/vfs_server/registry clean; abi_gates replica green |
