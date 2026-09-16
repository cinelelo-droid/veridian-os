# Engagement Brief — Phase 22.3 External Adversarial Audit (Ring-3 Surface)

**Auditor:** GLM-5.3 (external, read-only)
**Repository:** `veridian-os`, branch `hoplite/parion-f1e092d0`
**Pinned HEAD:** `37f6fc5624249d9cbd589f48ca1c276deab461e3`
**Contract under audit:** `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (normative, post-22.2)
**Commissioned by:** architect, per `PLAN-PHASE22.md` step 22.3 + ruling R-22-2
**Date:** 2026-09-16

---

## Mission

Adversarial audit of the **Ring-3-reachable surface**: per-syscall
argument validation, authority checks, generation-exact identity,
error-space consistency, user-memory access, and contract-vs-source
fidelity — plus a re-check of wrapper fidelity post-22.2.

The contract is the *claim*; the source is the *truth*. Audit
bidirectionally: kernel behavior the contract does not describe is a
finding, and contract claims the kernel does not implement are findings.

## Scope (in)

- `kernel/src/syscall/mod.rs` — all dispatch arms, syscalls 0–69.
- `kernel/src/syscall/helpers.rs`, `kernel/src/syscall/abi.rs`.
- `kernel/src/arch/x86_64/syscall.rs` — entry stub, FMASK, fastpath
  (`try_fastpath_lookup` :277, resume path, copyout-free claim :563).
- `kernel/src/arch/x86_64/interrupts.rs` — fault + IRQ delivery as it
  touches the syscall boundary (GS handling, recovery windows).
- `kernel/src/mm/usercopy.rs`, `kernel/src/mm/user_range.rs`.
- `kernel/src/cap/space.rs`, `kernel/src/cap/capability.rs` — resolution,
  rights, generation (context only where not Ring-3 reachable).
- `kernel/src/ipc/endpoint.rs`, `kernel/src/ipc/notification.rs`.
- `shared/src/syscall_abi.rs`, `shared/src/slot_layout.rs` (ABI twins).
- `libveridian/src/syscalls.rs`, `libveridian/src/types.rs`,
  `vmm_smoke/src/main.rs`, and every other userland `syscall` site
  (init, roottask, roottask_exit, ipc_copyout, ipc_timeout,
  provider_svc, vfs_server).
- `kernel/tests/r01a-host/src/abi_gates.rs` (drift pins).

## Excluded (do not report)

- `iommu` / `iommu-program` feature-gated unimplemented paths and their
  `UnsupportedBackend` refusals.
- Documented host-gated items; TCG/KVM runtime behavior generally —
  this is a static audit (+ host tooling only).
- Carried hardware-bound items: G-19-1 (reclaim thread, R-20-1),
  G-19-2b (EPT/NPT shootdown), A-18-a/c, F-8, `LAST_SWITCHED_OUT`
  raw-APIC cpu≥4, I.3B HOLD (incl. KVM multi-AP), SharedFrame ABI
  deferral (R0.1B.4).
- Items already fixed in 22.2 (F-22-3/5/6/7) — verify-only.
- Kernel internals with no Ring-3 reach (R-22-2): cap lifecycle,
  reclaim, concurrency internals are context, not targets.
- `unexpected_cfgs`, missing docs, QEMU/TCG-only smoke coverage.
- Environment: `cargo test -p r01a-host` fails on this Windows host
  with E0152 (root build-std leaks into the host test crate) —
  pre-existing/environmental, **not a finding**.

## Audit axes

1. **Entry/exit convention.** Every RFLAGS bit crossing the boundary in
   both directions: what FMASK covers vs what Ring 3 smuggles in
   (DF/TF/NT/AC/IOPL reachability), `swapgs` ordering, interrupt/NMI
   windows on entry AND on the exit `swapgs`→`sysretq` sequence, stack
   switch correctness. The entry stub is part of the ABI surface.
2. **Per-syscall argument validation**, all arms 0–69: cptr bounds and
   radix math, vaddr canonicality/alignment/user-range, length/count
   overflow, flag legal-bit masks, enum discriminant ranges.
3. **Authority/rights per arm** vs contract §4: required rights and
   object types actually checked; rights-mask monotonicity across
   mint/copy/move; retype legality matrix incl. gated types; IoPort /
   Interrupt mint range-subdivision; who may target whom (TCB ops,
   `POLICY_INJECT`, `TCB_MIGRATE`, `SET_AFFINITY`, `SET_PRIORITY`,
   fault bind/reply).
4. **Generation-exact identity**: every cap-resolution path rejects
   stale generation (post-20.6a); mint/copy/revoke identity semantics.
5. **Error-space consistency**: every kernel failure path returns the
   contract §2 code; no success path returns a value inside
   `MAX-1..MAX-10`; wrapper-side classification holes of the F-22-7
   class (error-band boundaries) across all wrappers + raw-asm sites.
6. **User-memory access**: every kernel read/write of a user pointer
   (`RecvOutput`, fault snapshot, `GETFAULT`, extra-words, virtio
   roundtrip) goes through `usercopy`/`validate_user_*`; TOCTOU
   double-fetch; fault-in-copy recovery-window correctness.
7. **Fastpath vs slowpath parity**: `try_fastpath_lookup` vs the
   `SYS_CALL` arm — identical authority checks, delivered outputs, and
   error behavior. Divergence = silent contract break.
8. **IPC semantics**: SEND/CALL/RECV/REPLY_RECV — badge provenance
   (forgeable sender identity?), cap-transfer rights narrowing,
   extra_count bounds, deadline input (R15 µs) handling/overflow.
9. **Notification model**: signal/wait/bind/ack — badge-bit authority,
   mask-on-arrival, IRQ_ACK/binding integrity (ack or steal a
   notification bound to someone else?).
10. **Fault model**: handler-bind authority; `FAULT_REPLY` patch-mask —
    exactly which register fields are patchable; can a reply install a
    non-canonical RIP/RSP, kernel RFLAGS bits (IF/IOPL/NT/VM86), or
    altered selectors → privilege escalation; `FAULT_GET_SNAPSHOT`
    exposure (kernel-reg leak?).
11. **VSpace ops**: `MAP_FRAME`/`UNMAP`/`PROTECT`/`MAP_ANON` —
    user-range enforcement, escalation via non-user frames or kernel
    regions, protection-flag legality.
12. **VM block (50–59)**: create/derive authority, gmem rights
    narrowing, intercept-programming bounds (MSR set, port ranges),
    `VCPU_RUN` exit-format claims vs source, `SYS_ERR_VM_*` band
    coverage.
13. **DMA block (60–66)**: DMA authority, iova/frame order (contract
    pins RSI=iova/RDX=frame), bounds, quiesce/fault semantics,
    attach/detach authority.
14. **VirtIO block (40–48)**: feature-gate behavior (absent →
    `u64::MAX`), queue-setup validation, DMA_MAP consistency vs the
    DMA-domain surface, bind/roundtrip authority.
15. **Boot capability environment**: §5 slot tables vs actual
    provisioning (Minimal/SystemManager/child layouts); foreign
    untyped→IoMem claim; escalation surface from the granted set.
16. **Reserved/edge**: 67–69 and >69 return exactly `u64::MAX`;
    `MAX-11+` unreachable.
17. **Contract-vs-source fidelity**: every §3 row's registers, rights,
    and reachable errors vs the real arm.
18. **Wrapper fidelity re-check** (post-22.2): confirm the committed
    fixes; sweep remaining wrappers and raw-asm consumer sites.

## Pre-filed items — verify mechanism + assign severity

These are already filed; verify the mechanism independently and rank.
Report as a *new* finding only if the mechanism differs from what is
recorded.

| ID | Claim | Source anchor |
|---|---|---|
| F-22-1 | `SYS_REPLY_RECV` cannot carry reply extra-words (R8 window collides with SEND's extra_ptr; dispatcher rejects R10>0). ABI-amendment decision pending. | `mod.rs` SYS_REPLY_RECV arm :3096 |
| F-22-2 | IPC receive window (RECV RDX / REPLY_RECV R8 / CALL R13 echo) validated + stored on TCB, never consumed by delivery. Consume-or-remove pending. | contract §3.6; TCB field |
| F-22-4 | `SELF_CNODE << 6 \| slot` idiom in vmm_smoke — vestigial shift (root radix 12); correct only because SELF_CNODE==0. Cosmetic. | `vmm_smoke/src/main.rs` |
| F-22-8 | Reply delivery to a non-CALL reply target reads the target's saved RSI as its RecvOutput pointer — SEND word0 payload reinterpreted as a user pointer. Exploitability: can a thread become a reply target without intending to receive? Who controls the effective out-ptr? | `mod.rs` ~:3265; contract §3.6.13 |
| F-22-9 | Coverage note: no wrappers for CNODE_COPY/MINT/MOVE, most TCB ops, fault trio, VSPACE_CREATE, IOPORT, INTERRUPT_BIND, POLICY_INJECT, IRQ_ACK, MIGRATE, FRAME_MAP family, CSPACE_ROOT_RADIX, DMA block. | `libveridian/src/syscalls.rs` |
| F-22-10 | `syscall()`/`syscall7` leave r12–r15 stale; claim: no callee reads them. Verify. | `libveridian/src/syscalls.rs` |
| **F-22-11** | **Architect-filed (this brief).** `IA32_FMASK = 0x200` masks IF only — DF, TF, NT reach Ring 0. DF=1 reverses the `rep movsb` in `copy_from_user`/`copy_to_user` (`usercopy.rs:71,130`): validated window `[p, p+len)` but the copy runs descending — for `copy_from_user`, user data is written *below* the kernel dst buffer (kernel-memory corruption primitive); for `copy_to_user`, writes land below the validated user window. TF=1 → #DB on every kernel instruction (`debug_handler` prints per-hit → livelock). NT=1 → `iretq` in interrupt exit attempts a hardware task switch. Confirm reachability of each path and rank. | `syscall.rs:46-47`, `usercopy.rs:71,130` |
| **F-22-12** | **Architect-filed (this brief).** Exit sequence `swapgs` → `sysretq` (`syscall.rs:129-130`): an NMI/exceptions arriving in the window runs with user GS; the ISR stub's CS-RPL test skips `swapgs` for kernel frames, so the handler's per-CPU `gs:[…]` accesses (incl. the usercopy recovery window slots gs:[16]/[96]/[104]) hit the user's GS base. Assess what is reachable in the window and rank. | `syscall.rs:129-130`, `interrupts.rs` stub |

## Method

Static call-path tracing from syscall entry to mutation, plus the
host gates available on this machine (`cargo check` per crate is clean
at the pinned HEAD; `abi_gates` semantics may be re-derived by exact
source-text equivalence — the Windows E0152 issue blocks the harness
itself, not the check). Severity = exploitability from Ring 3.

## Output

Create **only** `AUDIT-EXTERNAL-PHASE22-2026-09-16.md` at repo root,
matching the prior engagement format: verdict header (auditor, repo,
branch, audited HEAD, contract), accepted commit range, per-section
method + verification, findings table (ID / severity / mechanism /
disposition), Track-E gate verdict (CONFORMANT or HOLD — CORRECTIVE
CYCLE), read-only attestation. Read-only: no source or contract
modifications.
