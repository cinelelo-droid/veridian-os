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
| 22.4a | **F-22-11 (CRITICAL, gating) — RFLAGS smuggling.** `IA32_FMASK` `0x200`→`0x47700` (IF\|TF\|DF\|IOPL\|NT\|AC — NOTE: the audit's `0x6400` arithmetic is wrong; use the named-bits value) + `cld` first-instruction in `syscall_entry` + `cld` in `isr_common_stub` after the swapgs branch (`idt.rs` ~:96) — IDT delivery clears TF/NT/RF/VM86 in hardware but NOT DF, so the IDT path is a second door for the same primitive (user DF=1 + IRQ/#PF → handler runs DF=1; any compiled `rep movsb`/`stosb` corrupts). Mutation evidence: source-pin test asserting the FMASK constant carries DF/TF/NT and `cld` presence in both stubs; TCG smoke executing `std` before a `copy_from_user` syscall (SYS_PRINT or extra-words SEND) asserting correct output (without the fix this corrupts/garbles). | 22.3 |
| 22.4b | **F-22-12 (MEDIUM) — exit-window residual.** Verification-first: (i) prove IF=0 holds at the `swapgs`→`sysretq` sequence on every return path (slowpath :129-130 AND fastpath :171-172) — only then is the window reachable solely by IST vectors (NMI/#MC/#DF, all IST-stacked); (ii) prove user RCX/R11 are enforced canonical at every frame-write site (TCB_START, FAULT_REPLY patch) so `sysretq` cannot #GP in-window. If either fails → real fix required (escalate: STOP-and-report). If both hold: the residual is wrong-GS-during-NMI, latent (no handler uses `gs:`) — codify as a named invariant ("no gs-relative access in handlers reachable from the syscall-exit window") in code comment + contract §1 + roadmap carry-over. | 22.4a |
| 22.4c | **F-22-13 (MEDIUM) — MAP_ANON.** `user_vaddr.checked_add(size)` bound `<= USER_CANONICAL_TOP` (kill the wrap into direct-map/canonical-upper); zero frames before mapping (info-disclosure sub-issue); roll back earlier mappings on partial failure (leak sub-issue). Feature-gated — fix inside the gate. | 22.4a |
| 22.4d | **Hardening batch (LOW/INFO).** F-22-15: dispatch rejects `FAULT_REPLY` action outside {0,1,2,3} → `u64::MAX`. F-22-16: dispatch bounds-checks `target_cpu`. F-22-4: vmm_smoke `SELF_CNODE << 6` idiom → drop the vestigial shift (or `<< ROOT_RADIX` — implementer's pick, keep smoke-scope). F-22-10: `syscall()`/`syscall7` zero r12–r15 and drop `preserves_flags` (conservative). One commit. | 22.4a |
| 22.4e | **Contract/ABI dispositions (doc + one code removal).** F-22-2: remove the never-consumed receive window — delete `ipc_receive_window` TCB field + both stores + validation; contract marks RECV RDX / REPLY_RECV R8 / CALL R13 inputs "reserved — ignored (pass 0)". F-22-14: contract honesty note — on x86_64 a user-writable mapping is architecturally readable; Frame/IoMem WRITE is necessary+sufficient for `SYS_VSPACE_MAP_FRAME`; READ is unenforced at that surface (differs from `SYS_FRAME_MAP` deliberately — document why). F-22-1: formal deferral — ADR-0010 register-only replies stand; record in §9 deferred. F-22-8: confirmed documented semantic — close. F-22-9: wrapper coverage deferred to the consuming phase (R0.8 driver work) — record. | 22.4a |
| 22.5 | GLM-5.3 re-review of the corrective cycle (all of 22.4a–e at new HEAD); r01a-host suite + TCG `std`-fixture green required for verdict — **done: CONFORMANT — TRACK-E GATE CLOSES** (`REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md` at `722b46f1`): all cycle findings verified-closed/disposition-accepted with re-derived evidence, 0 regressions | 22.4a–e |
| 22.x | Closure: Track-E position recorded, docs sync, ledger close, roadmap update — **done: PHASE 22 CLOSED CONFORMANT** | all |

## Carry-over bookkeeping

Inherited unchanged (hardware-bound): G-19-1 (reclaim thread — ruled
R-20-1), G-19-2b (EPT/NPT shootdown), A-18-a/c, F-8, LAST_SWITCHED_OUT
raw-APIC bound (cpu≥4), I.3B HOLD (KVM multi-AP), SharedFrame ABI
deferral (R0.1B.4). New items become corrective work or named
deferrals.

F-22-12 residual invariant (22.4b): handlers reachable in the
syscall-exit window (between `swapgs` and `sysretq`) must not perform
gs-relative memory access — verified: NMI/#MC/#DF handlers print via
serial only; usercopy `gs:[16]/[96]/[104]` slots are armed only inside
copy paths; `isr_common_stub` performs no gs-relative access.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 22.0 | done | this plan + roadmap sync | — | architect |
| 22.1 | done | `R0_E1_RING3_ABI_CONTRACT.md` normative (syscalls 0–69, error taxonomy, rights/types, boot env, fault+notification models, lifecycle, versioning, stability); `ABI_POLICY.md` refreshed; twin drift fixed (`SYS_RECV` R14, 4 MiB bootstrap untyped, `CAP_TYPE_DMA_DOMAIN=17` added matching kernel discriminant); dispatcher comment fix. Findings F-22-1..4 filed for 22.2/22.4. | r22-1-ring3-abi-contract | abi_gates replica green (parity 80, dense 0–69, 10 errs, DMA pin, INV-POSIX); `cargo check -p veridian-shared` clean |
| 22.2 | done | wrapper-fidelity audit: all 36 libveridian wrappers + vmm_smoke + raw-asm sites vs contract/dispatcher. Fixed: `ipc_receive_zero_copy` out-ptr RSI→R14 (dormant — out struct was never written); `ipc_call` badge/sender_tid garbage mapping zeroed; `vm_create`/`vcpu_create` typed-error band holes (`VM_DENIED`/`VM_INVALID` leaked into `Ok`); `types::CapType` realigned to kernel discriminants; vmm_smoke `CAP_TYPE_FRAME` now shared const. Filed: F-22-1 (REPLY_RECV extra-words), F-22-2 (receive window unconsumed), F-22-4 (`SELF_CNODE<<6` idiom), F-22-8 (non-CALL reply target RSI-as-out-ptr, contract §3.6.13), F-22-9 (wrapper coverage note), F-22-10 (stale extended regs). No ABI change needed — stop condition not triggered. | r22-2-wrapper-fidelity | `cargo check` libveridian/vmm_smoke/vision_agent/llm_agent/vfs_server/registry clean; abi_gates replica green |
| 22.3-brief | done | Architect: engagement brief `AUDIT-BRIEF-PHASE22-22.3.md` (18 axes, exclusions, pre-filed verify list); architect-filed F-22-11 + F-22-12 discovered while scoping (`0a3bfc99`) | — | architect |
| 22.3 | done | GLM-5.3 adversarial audit (`e28a6a57`, `AUDIT-EXTERNAL-PHASE22-2026-09-16.md`): **HOLD — CORRECTIVE CYCLE**. Contract-vs-source fidelity high on all 18 axes; pre-filed items all confirmed. Findings: **F-22-11 CRITICAL** (gating — DF smuggling reverses usercopy `rep movsb` → kernel corruption primitive via SEND/CALL extra-words, PRINT, POLICY_INJECT; TF→#DB livelock; NT refuted for `iretq`); F-22-12 MEDIUM (exit-window, latent-GS + user-RSP push); F-22-13 MEDIUM (MAP_ANON `vaddr+size` overflow + no zeroing + no rollback); F-22-14/15/16 LOW (READ-right honesty, dispatch range checks). Audit's suggested FMASK `0x6400` is arithmetic-wrong — correct `0x47700`; audit also missed the IDT door for DF (no `cld` in `isr_common_stub`) — scope extended in 22.4a. | audit report | audit read-only; abi_gates source-equivalence (E0152 env-blocked harness excluded per brief) |
| 22.4a | done | F-22-11 fixed: `IA32_FMASK` `0x200`→`0x47700` (IF\|TF\|DF\|IOPL\|NT\|AC — named bits; audit's `0x6400` rejected), `cld` first instruction of `syscall_entry`, `cld` in `isr_common_stub` after the conditional-swapgs `1:` label (IDT door). Pins added in `r22_4.rs`; TCG fixture `init --features r22-df-gate` (`std`→pushfq proves Ring-3 DF=1 → `SYS_PRINT` output intact). TCG fidelity finding: QEMU `helper_syscall` recomputes `env->df` from `env->eflags` which never carries DF → DF cleared unconditionally under TCG, so pre-fix corruption is not demonstrable under emulation (documented; fix required for real hardware regardless — SDM clears only FMASK bits). | r22-4a-df-fmask-cld | `cargo check -p veridian-kernel` clean; init check clean (default + r22-df-gate); pin replica green; TCG: `R22-DF-USER-DF1` + `R22-DF-GATE-F22-OK`, no panic |
| 22.4b | done | F-22-12 verified (no STOP): (i) IF=0 at every `swapgs`→`sysretq` — FMASK masks IF at entry, all `sti` sites `was_enabled`-guarded, all IDT entries `GATE_INTERRUPT`, `switch_to` inherits switcher IF=0; (ii) staged RCX/R11/RSP come only from entry-saved `SyscallFrame` fields (no post-entry write site exists) or validator-filtered values → `sysretq` cannot `#GP` in-window. Residual (wrong-GS during NMI/#MC) codified as named invariant in code comments (slowpath + fastpath + resume trampoline), contract §1.1, plan carry-over, roadmap. No semantics changed — comments/docs only. | r22-4b-exit-window-invariant | `cargo check -p veridian-kernel` clean; grep audit of sti/gate/frame-write sites; proof text in sidecar |
| 22.4c | done | F-22-13 fixed inside the `vspace-map-anon` gate: `checked_add` end bound `user_vaddr + size <= USER_CANONICAL_TOP` (fail-closed `u64::MAX` on overflow/out-of-range — kills wrap into direct-map); each PMM frame zeroed via direct map before `map_page` (no stale-content disclosure); partial-failure rollback unmaps every committed page and frees its frame (wedged unmap leaves page mapped → frame not freed, logged). | r22-4c-map-anon-hardening | `cargo check` clean default + `--features vspace-map-anon` |
| 22.4d | done | Hardening batch: F-22-15 — FAULT_REPLY dispatch now rejects action outside {0,1,2,3} explicitly (new kernel-abi consts RESTART/RESUME, twin-parity); F-22-16 — TCB_MIGRATE dispatch bounds-checks `target_cpu` via `placement::valid_cpu`; F-22-4 — vmm_smoke `SELF_CNODE << 6` idiom dropped ×4 + dead const removed; F-22-10 — `syscall()` zeroes r12–r15, `syscall7()` zeroes r13–r15, `preserves_flags` removed from both (conservative). | r22-4d-hardening-batch | `cargo check` clean: kernel, libveridian, vmm_smoke (zero warnings) |
| 22.4e | done | Dispositions: F-22-2 removed — `ipc_receive_window` TCB field, both stores (RECV RDX / REPLY_RECV R8), validation deleted; woken-peer R13 now stores 0; wrappers pass 0; contract §1/§3.1/§3.6 mark the inputs "reserved — ignored (pass 0)"; shared twin updated. F-22-14 — contract §3.1 row 30 + §4 note (x86-64 WRITE implies READ; SYS_FRAME_MAP differs because it can express RO). F-22-1 — §9 formal deferral (ADR-0010 register-only replies stand). F-22-8 — closed as documented semantic (§3.6.13). F-22-9 — §9 deferral to R0.8. | r22-4e-dispositions | `cargo check` clean: kernel, shared, libveridian; twin-parity replica green; no live `ipc_receive_window` refs |
| 22.5 | done | GLM-5.3 C1 re-review (`REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md`, reviewed HEAD `722b46f1`): **CONFORMANT — Track-E gate closes.** Re-derived closure: F-22-11 verified (FMASK `0x47700` bit-exact, `cld` both doors, pins pass; TCG caveat honestly classified); F-22-12 disposition-accepted (IF=0 at all 3 exit sites re-verified, zero post-entry frame writes re-derived); F-22-13/15/16 verified-closed; F-22-2 removal verified with 0 dangling consumers; F-22-14/1/8/9 dispositions accepted; F-22-4/10 closed. Regression hunt: 0 findings. | review report | reviewer read-only; `cargo check` all touched crates; pins + twin-parity re-derived (E0152 env) |
| 22.x | done | **PHASE 22 CLOSED — Track-E ABI gate discharged at the declared evidence boundary.** Contract `R0_E1_RING3_ABI_CONTRACT.md` ratified-normative (R-22-1: conformance contract, not freeze — R0.12 freezes after C+E convergence; consumed by R0.8). Cycle converged: audit HOLD → corrective 22.4a–e → C1 CONFORMANT. Honest boundary: QEMU-TCG cannot demonstrate the DF primitive (`helper_syscall` clears DF regardless of FMASK) — F-22-11 fix stands on SDM semantics + source pins for real hardware; F-22-12 residual is a codified invariant, not a defect. Accepted range `ab9f3f11..722b46f1`. | — | architect closure |
