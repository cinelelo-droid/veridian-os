# External Adversarial Audit — Phase 22.3 Ring-3 ABI Surface

**Auditor:** GLM-5.3 (external, read-only)
**Date:** 2026-09-16
**Repository:** `veridian-os`
**Branch:** `hoplite/parion-f1e092d0`
**Audited HEAD:** `37f6fc5624249d9cbd589f48ca1c276deab461e3`
**Contract document:** `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (465 lines, post-22.2)

> **Note on tree state:** the working-tree HEAD at audit time was
> `0a3bfc99` (the brief-commit). The diff `37f6fc56..0a3bfc99` is
> `AUDIT-BRIEF-PHASE22-22.3.md` + a one-line `PLAN-PHASE22.md` tweak —
> no source, contract, or test changes. All source verification was
> performed against the tree content at the pinned HEAD.

---

## Verdict

**HOLD — CORRECTIVE CYCLE**

The Ring-3 ABI contract (`R0_E1_RING3_ABI_CONTRACT.md`) is
substantively faithful to the dispatcher: syscall numbers 0–69 are
dense and stable, the register convention matches source, the error
band is consistent, the fault-model patch-mask is correctly filtered,
and the fastpath/slowpath authority checks are at parity. The
contract-vs-source fidelity is high.

However, the Track-E gate cannot close while **F-22-11 (CRITICAL)**
remains unfixed: `IA32_FMASK = 0x200` masks only IF on `syscall`
entry, so a Ring-3 caller can set **DF=1** (`std`) before `syscall`
and the flag is carried into Ring 0 active. The `rep movsb` in
`copy_from_user`/`copy_to_user` then runs **descending** from the
buffer start — for `copy_from_user`, kernel memory *below* the
destination buffer is overwritten with user-controlled data (a
**kernel-memory corruption primitive from Ring 3**); for
`copy_to_user`, the kernel writes *below* the validated user window.
TF=1 is also reachable, causing a `#DB` on every kernel instruction
(`debug_handler` prints per-hit → livelock / DoS).

This is a pre-existing entry-stub defect surfaced by the architect
for this engagement; it is the gating finding.

---

## Accepted commit range

```
ab9f3f11  phase22 22.0: Track E plan — Ring-3 ABI contract + surface audit
9574476e  phase22 22.1: normative Ring-3 ABI contract + ABI_POLICY refresh
37f6fc56  phase22 22.2: wrapper-fidelity audit — libveridian + vmm_smoke vs contract
```

Range: `ab9f3f11..37f6fc56` (Phase 22.0 plan through 22.2
wrapper-fidelity audit). The brief commit `0a3bfc99` is
engagement-only (this report + brief); it is not part of the
accepted implementation range.

---

## 1. Entry/exit convention (Axis 1)

### Method

Read `arch/x86_64/syscall.rs` (entry stub, FMASK, fastpath, exit
sequence), `arch/x86_64/idt.rs` (ISR common stub, IST assignments),
`arch/x86_64/interrupts.rs` (handler bodies, `handle_user_fault`,
`usercopy_redirect_target`), and `mm/usercopy.rs` (`copy_from_user`/
`copy_to_user` asm). Traced every RFLAGS bit crossing the boundary
in both directions.

### FMASK

`IA32_FMASK = 0x200` (`syscall.rs:46-47`): only IF (bit 9) is
cleared on `syscall` entry. DF (bit 10), TF (bit 8), NT (bit 14),
AC (bit 18), and IOPL (bits 12–13) are **not** masked — they are
carried from Ring 3 into Ring 0 active.

### Entry stub

`syscall_entry` (`syscall.rs:66-178`): `swapgs` → save user RSP to
`gs:[0]` → load kernel RSP from `gs:[8]` → push `SyscallFrame` →
fastpath check → dispatch. The entry sequence is correct for the
nominal path. The `swapgs` is unconditional on entry (correct: the
user was running with user GS).

### Exit sequence (slowpath)

`syscall.rs:126-130`:
```asm
mov r11, [rsp + 8]     ; user RFLAGS
mov rcx, [rsp + 16]    ; user RIP
mov rsp, [rsp]         ; user RSP
swapgs
sysretq
```

After `mov rsp, [rsp]` the RSP is the user RSP; after `swapgs` the
GS base is the user GS. An exception or NMI arriving in the window
between `swapgs` and `sysretq` runs with:
- **user GS base** (the ISR stub checks `CS & 3`; CS is still the
  kernel CS because `sysretq` hasn't executed, so `CS & 3 == 0` and
  the stub skips `swapgs` — GS stays as user GS), and
- **user RSP** (non-IST exceptions push onto the current RSP, which
  is the user RSP; this can write the exception frame to user space
  or double-fault if the user RSP is unmapped).

NMI (vector 2) and #DF (vector 8) use IST, so their stacks are safe,
but the GS base is still wrong. The current Rust-level handlers do
not use `gs:[…]` addressing (they access `CPU_LOCAL` via direct array
indexing and `current_cpu_index()` via the LAPIC register), so the
user-GS exposure is latent rather than immediately exploitable in
the exception path. The user-RSP exposure is the more concrete risk:
a non-IST exception in this window pushes onto the user RSP.

### Verification of F-22-11 (architect-filed)

**CONFIRMED — CRITICAL.**

`copy_from_user` (`usercopy.rs:53-94`) and `copy_to_user`
(`usercopy.rs:104-160`) both use `rep movsb` with RSI and RDI loaded
at the **start** of the source/destination buffers:
```asm
mov rsi, {src}    ; user_ptr (start)
mov rdi, {dst}    ; dst_ptr  (start)
rep movsb
```

With DF=0 (normal): RSI/RDI increment — copies `[src, src+len)` →
`[dst, dst+len)`. With DF=1 (user-set via `std`): RSI/RDI
**decrement** — copies `src, src-1, … src-(len-1)` →
`dst, dst-1, … dst-(len-1)`.

- **`copy_from_user` (user → kernel):** the destination writes land
  at `dst-1, dst-2, … dst-(len-1)` — **below** the kernel
  destination buffer. For `SYS_SEND`/`SYS_CALL` extra-words the
  destination is `msg.words[1..]` on the kernel stack; for
  `SYS_POLICY_INJECT` it is a local `PolicyRules`; for `SYS_PRINT`
  it is a 256-byte stack buffer. Writing below the kernel stack can
  corrupt the `SyscallFrame`, return addresses, or other kernel
  state. This is a **kernel-memory corruption primitive from
  Ring 3**.

- **`copy_to_user` (kernel → user):** the destination writes land at
  `user_ptr-1, … user_ptr-(len-1)` — **below** the validated
  `[user_ptr, user_ptr+len)` window. The kernel writes to user
  memory that was never validated. This is confined to the user's
  own VSpace (Ring 3 → Ring 3), so it is less severe than the
  `copy_from_user` case, but it bypasses the validation gate.

No `cld` instruction exists anywhere in `kernel/src` (verified by
grep). DF is never explicitly cleared on the syscall path.

**Reachable `copy_from_user` sites** (kernel-memory corruption):
`SYS_SEND` extra-words (`mod.rs:135`), `SYS_CALL` extra-words
(`mod.rs:2710`), `SYS_PRINT` (`mod.rs:1804`),
`SYS_POLICY_INJECT` (`mod.rs:5490`).

**Reachable `copy_to_user` sites** (write-below-validated-window):
`SYS_RECV` copyout via `write_recv_output` (`mod.rs:640`),
`SYS_REPLY_RECV` chained copyout via `write_recv_output`
(`mod.rs:3426`).

Note: `SYS_CALL` and `SYS_REPLY_RECV` reply copyout use
`write_recv_output_to_vspace` → `copy_to_user_in_vspace`, which
uses `ptr::copy_nonoverlapping` (not `rep movsb`) and is **not**
affected by DF.

**TF=1 sub-finding:** `debug_handler` (`interrupts.rs:65-67`) prints
a line and returns — no halt. With TF=1 set before `syscall`, every
kernel instruction traps to `#DB`, printing a line per instruction.
This is a **DoS / livelock** from Ring 3. Severity: MEDIUM.

**NT=1 sub-finding:** the architect's filing states `iretq` would
attempt a hardware task switch. In **64-bit mode** (`iretq`),
task switching is not supported and `NT` is ignored by `iretq`.
The `isr_common_stub` exit uses `iretq`. NT=1 is therefore **not
exploitable** via `iretq` in this 64-bit kernel. The flag is still
carried into Ring 0 but has no effect on `iretq`. Severity: INFO
(refuted reachability for the stated mechanism).

### Verification of F-22-12 (architect-filed)

**CONFIRMED — MEDIUM.**

The window between `swapgs` and `sysretq` in the slowpath exit
(`syscall.rs:129-130`) and the fastpath exit (`syscall.rs:171-172`)
is a genuine exposure: an exception arriving in this window runs
with user GS and (for non-IST vectors) user RSP. The architect's
specific claim about `gs:[16]/[96]/[104]` (usercopy recovery slots)
being hit is **not directly accurate** — those slots are only
accessed by the `copy_from_user`/`copy_to_user` asm blocks, not by
exception handlers. The Rust-level exception handlers access
`CPU_LOCAL` via direct array indexing, not `gs:[…]`. However, the
underlying defect (user GS + user RSP in the exception window) is
real and is a latent risk: any future handler that uses `gs:[…]`
or any non-IST exception that pushes onto the user RSP is exposed.
The concrete risk is the user-RSP push for non-IST vectors (#PF,
#GP, etc.) in the window. Ranked MEDIUM: latent + user-RSP push,
not currently exploitable for privilege escalation but a kernel
stability/correctness defect.

---

## 2. Per-syscall argument validation (Axis 2)

### Method

Read all 70 dispatch arms in `syscall/mod.rs` (5529 lines) and the
validation funnel in `helpers.rs`. Three parallel subagent sweeps
covered arms 0–39, 40–69, and reserved/edge. Each arm was checked
for cptr bounds, vaddr canonicality/alignment, length/count
overflow, flag legal-bit masks, and enum discriminant ranges.

### Summary

The validation funnel is generally sound:
- `lookup_typed_cptr` enforces cap type + rights on every
  capability argument.
- `validate_user_page_vaddr` enforces non-zero, page-aligned,
  canonical, below `DIRECT_MAP_OFFSET`.
- `decode_frame_page_flags` masks to `FRAME_MAP_KNOWN_BITS`,
  enforces W^X, checks per-right.
- `validate_user_thread_entry`/`validate_user_stack_top`/
  `validate_user_rflags` enforce canonical/alignment/mask.
- `decode_priority` enforces `u8` range.
- `ensure_tcb_target_isolation` enforces same-root-or-REVOKE.

### Gaps found (new findings)

**F-22-13 — MEDIUM — `SYS_VSPACE_MAP_ANON` (39) missing
`vaddr + size` overflow check.** `mod.rs:4043-4044`:
```rust
let num_pages = size / PAGE_SIZE;
for i in 0..num_pages {
    let v = user_vaddr + i * PAGE_SIZE;
```
`user_vaddr` is validated (`<= USER_CANONICAL_TOP`), but
`user_vaddr + size` is not checked for overflow. A large `size`
can cause `v` to wrap past `USER_CANONICAL_TOP` into the direct-map
or canonical-upper half. `VirtAddr::new(v)` sign-extends bit 47,
potentially producing a kernel-range address. The feature is
gated (`vspace-map-anon`), but when enabled this is a
Ring-3-reachable overflow. Additionally: (a) anonymous pages are
not zeroed before mapping (stale physical content — information
disclosure, LOW); (b) partial failure does not roll back earlier
mappings (resource leak, LOW).

**F-22-14 — LOW — `SYS_VSPACE_MAP_FRAME` (30) checks only WRITE,
not READ.** `mod.rs:2349-2350`:
```rust
(cap.cap_type == CapType::Frame || cap.cap_type == CapType::IoMem)
    && cap.has_right(CapRights::WRITE)
```
The contract §3.1 row 30 says "Frame **or** IoMem + WRITE" — so
the source matches the contract. However, on x86 a mapped page
with `PRESENT|USER` is always readable regardless of PTE flags
(there is no user-mode write-only page). A WRITE-only Frame cap
mapped via this syscall becomes readable, bypassing the READ
right. This is a contract-design question, not a source defect
per se, but the READ-right semantics are unenforceable for
`SYS_VSPACE_MAP_FRAME`. `SYS_FRAME_MAP` (8) correctly requires
READ via `decode_frame_page_flags`.

**F-22-15 — LOW — `SYS_TCB_FAULT_REPLY` (27) dispatch does not
reject actions outside `{0,1,2,3}` before calling the scheduler.**
`mod.rs:2191-2303`: the catch-all `_` arm only zero-checks the
reserved registers; `frame.rsi` (action) is not range-checked in
the dispatch. The scheduler's `fault_reply_thread` rejects unknown
actions, so the behavior is fail-closed, but the dispatch
validation is weaker than the documented enum contract.

**F-22-16 — LOW — `SYS_TCB_MIGRATE` (37) does not bounds-check
`target_cpu`.** `mod.rs:3934`: `let target_cpu = frame.rdx as
usize;` — no check against the number of online CPUs. The
scheduler's `migrate_thread_core` / `request_current_thread_migration`
rejects out-of-range CPUs, so the behavior is fail-closed, but
the dispatch does not validate.

---

## 3. Authority/rights per arm (Axis 3)

### Method

Cross-checked every arm's required rights against contract §3 and
§4. Traced `lookup_typed_cptr` calls, `ensure_tcb_target_isolation`,
and cap-transfer GRANT requirements.

### Verification

All arms 0–69 enforce the documented authority:
- IPC arms (SEND/RECV/CALL/REPLY_RECV): Endpoint + WRITE/READ;
  cap transfer requires GRANT.
- TCB ops: Tcb + WRITE + isolation (same-root-or-REVOKE).
- Frame/VSpace ops: Frame/IoMem + WRITE; W^X enforced;
  cross-root needs REVOKE.
- VM block: Vm/Vcpu/GuestMemory + WRITE (GRANT for derive_gmem).
- DMA block: DmaDomain + WRITE/READ; authority from VirtioDevice
  or Vm.
- Fault model: Tcb + WRITE/READ; RFLAGS filtered through
  `USER_RFLAGS_ALLOWED_BITS` with IF and bit1 force-set — no
  privilege escalation via `FAULT_REPLY_PATCH_CONTEXT`.

### Rights-mask monotonicity

`SYS_CNODE_MINT` (`mod.rs:1834`): `CapRights::from_bits(frame.r10 as
u32)` masks to `0x1F` (ALL). Unknown bits are silently truncated
by `as u32` + `from_bits`, not rejected. This is a minor fidelity
issue (the contract says rights are masked by source rights in
`mint_cap_to_cnode_slot`), not a security gap — the source rights
are the upper bound regardless.

---

## 4. Generation-exact identity (Axis 4)

### Method

Traced `lookup_cptr` → `cap::space::lookup_cap` and
`cap_still_live` in `helpers.rs` and `cap/space.rs`. Checked
`lookup_slot_cap_gated` in the fastpath.

### Verification

Every cap-resolution path uses `lookup_cap` (which walks the CSpace
under `CAP_SPACE` hold) or `lookup_slot_cap_gated` (fastpath). Both
revalidate the exact live instance — a revoked cap, recycled
registry slot, or dead CDT edge resolves as absent. `current_cspace_root`
explicitly checks `cap_still_live(&root)` before returning. The
fault handler cap is revalidated generation-exact at every fault
delivery (`handle_user_fault` → `with_endpoint_mut` which checks
liveness). No stale-cap aliasing path was found.

---

## 5. Error-space consistency (Axis 5)

### Method

Verified all typed error constants in `abi.rs` and
`shared/src/syscall_abi.rs`. Checked every failure path in the
dispatch arms for correct error code usage. Confirmed `abi_gates`
drift pins (5 tests: dense numbering, name-set parity, typed-error
equality, DMA argument order, INV-POSIX).

### Verification

- `u64::MAX` (generic), `MAX-1` (IPC_TIMEOUT), `MAX-2`
  (IPC_COPYOUT), `MAX-3..5` (VM_*), `MAX-6..8` (DMA_*), `MAX-9`
  (RECLAIM_RETAINED), `MAX-10` (OBJECT_DESTROYED) are all
  consistently used and match the contract §2 table.
- `MAX-11+` are not allocated.
- Reserved arms 67–69 return `SYS_ERR_DMA_UNSUPPORTED` exactly.
- Unknown numbers (70+, unlisted) return `u64::MAX` via the `_` arm.
- No success path returns a value in `MAX-1..=MAX-10`.
- `abi_gates` tests (5) pin the drift surface; the Windows E0152
  environment failure blocks the harness execution but the
  source-text equivalence checks are verifiable by inspection.

---

## 6. User-memory access (Axis 6)

### Method

Read `mm/usercopy.rs`, `mm/user_range.rs`, and every kernel
read/write of a user pointer in the dispatch arms. Checked for
TOCTOU double-fetch and fault-in-copy recovery.

### Verification

- Every user-pointer access goes through `copy_from_user`/
  `copy_to_user` (which call `validate_user_window`) or
  `copy_to_user_in_vspace` (which calls `validate_user_bounds` +
  per-page translation) or `validate_optional_user_output`.
- The fault-in-copy recovery window (`gs:[16]/[96]/[104]`) is
  armed/cleared around every `rep movsb` region; the #PF/#GP
  handlers check `usercopy_redirect_target` before redirecting.
- No TOCTOU double-fetch was found: cap CPtrs are fetched once via
  `copy_from_user` into `msg.cap_transfer` and then resolved under
  `CAP_SPACE` hold.

**However:** the `rep movsb` paths are vulnerable to DF=1 (see
F-22-11 above). The `copy_to_user_in_vspace` path uses
`ptr::copy_nonoverlapping` and is not affected.

---

## 7. Fastpath vs slowpath parity (Axis 7)

### Method

Compared `try_fastpath_lookup` (`syscall.rs:277-864`) against the
`SYS_CALL` and `SYS_REPLY_RECV` slowpath arms in `mod.rs`.

### Verification

**`SYS_CALL` fastpath vs slowpath:**
- Fastpath checks: Endpoint + WRITE (`syscall.rs:318-326`),
  receiver is `BlockedOnReceive`, same-CPU, not migrating,
  `rx_frame.rax == SYS_REPLY_RECV`, `rx_frame.r14 == 0` (no
  out-struct → register-only delivery).
- Slowpath checks: Endpoint + WRITE (`mod.rs:2674-2680`), same
  receiver validation, copyout via `write_recv_output_to_vspace`
  when `rx_out_ptr != 0`.
- The fastpath is copyout-free by construction (register-only);
  the slowpath performs the vspace copyout with the typed
  `SYS_ERR_IPC_COPYOUT` contract. Divergence is intentional and
  documented (contract §3.6 item 4, `syscall.rs:376-383`).

**`SYS_REPLY_RECV` fastpath vs slowpath:**
- Fastpath checks: Endpoint + READ (`syscall.rs:593-605`),
  `frame.r10 == 0` (no extra words), `frame.r14 == 0` (no
  out-struct), reply target revalidation, chained client
  revalidation.
- Slowpath checks: same, plus copyout for non-CALL reply targets
  and chained delivery.
- Parity confirmed.

**Authority parity:** both paths check the same cap type and
rights. No authority bypass via the fastpath.

---

## 8. IPC semantics (Axis 8)

### Method

Read `SYS_SEND`, `SYS_RECV`, `SYS_CALL`, `SYS_REPLY_RECV` arms and
`ipc/endpoint.rs`. Checked badge provenance, cap-transfer rights
narrowing, extra_count bounds, deadline handling.

### Verification

- Badge provenance: the badge is the endpoint cap's badge
  (`endpoint_cap.badge`), set at mint time. The sender cannot forge
  a badge — it comes from the cap, not from a register.
- Cap-transfer rights: each transferred cap needs GRANT; deposited
  caps are derived (CDT children) with rights ≤ source.
- `extra_words` bounded to 0..7; `extra_caps` bounded to 0..3 via
  `resolve_send_caps`.
- R15 deadline in µs; `0` = block forever. `arm_ipc_timeout` is
  called before blocking; `ipc_timed_out()` checks after wake.

### Pre-filed items

**F-22-1 — LOW (confirmed, documented):** `SYS_REPLY_RECV` rejects
`R10 > 0` (reply extra-words) at `mod.rs:3136-3140`. The contract
§3.1 row 34 documents this ("R10=0 — extra reply words rejected —
ADR-0010"). ABI-amendment decision pending. Mechanism matches the
filing exactly.

**F-22-2 — LOW (confirmed, documented):** `ipc_receive_window` is
validated and stored on the TCB at `mod.rs:376` (SYS_RECV) and
`mod.rs:3129` (SYS_REPLY_RECV), but never read by any delivery
path (grep confirmed: only 2 write sites, 0 read sites in
`kernel/src`). The contract §9 lists this as "Provisional —
reserved semantics." Mechanism matches the filing.

**F-22-8 — LOW (confirmed, documented):** `SYS_REPLY_RECV` reply
delivery to a non-CALL reply target (`tx_frame.rax != SYS_CALL`)
uses `tx_frame.rsi` as the `RecvOutput` pointer (`mod.rs:3264-
3266`). For a SEND-origin thread promoted to reply-blocked, RSI
is the SEND word0 payload — an arbitrary u64. If non-zero and a
valid mapped user address in the target's VSpace, the kernel
writes reply data there via `write_recv_output_to_vspace` (which
validates canonical range + page mapping). The target did not
designate this address as a receive buffer. The contract §3.6.13
documents this behavior explicitly. The write is confined to the
target's own VSpace; the address is controlled by the target's
own SEND word0 (not the server). Exploitability is limited to a
self-confused-deputy within the target's VSpace. Mechanism
matches the filing; ranked LOW (documented semantic, validated
write, no cross-privilege escalation).

---

## 9. Notification model (Axis 9)

### Method

Read `SYS_SIGNAL`, `SYS_WAIT`, `SYS_INTERRUPT_BIND`, `SYS_IRQ_ACK`
arms and `ipc/notification.rs`.

### Verification

- `SYS_SIGNAL`: Notification + WRITE; `signal_and_consume` under
  one `CAP_SPACE` hold (F-20-7 fix). One waiter woken at most.
  `bits=0` is a no-op.
- `SYS_WAIT`: Notification + READ; non-blocking consume if
  `word ≠ 0`, else blocks. No timeout (no R15). Wake-by-destroy
  returns `SYS_ERR_OBJECT_DESTROYED`.
- `SYS_INTERRUPT_BIND`: Interrupt + READ, Notification + WRITE.
  Retains the full Notification `Capability` (generation-exact).
  Registry capacity 16; duplicate IRQ binds fail.
- `SYS_IRQ_ACK`: Interrupt + READ; unmasks the IOAPIC line.
- No path to steal a notification bound to another thread: the
  binding retains the full cap, and `SYS_SIGNAL` never wakes
  endpoint-blocked threads (disjoint wait classes).

---

## 10. Fault model (Axis 10)

### Method

Read `SYS_TCB_SET_FAULT_HANDLER`, `SYS_TCB_FAULT_REPLY`,
`SYS_TCB_FAULT_GET_SNAPSHOT` arms, `handle_user_fault`, and the
`USER_RFLAGS_ALLOWED_BITS`/`USER_RFLAGS_REQUIRED_BITS` filter.

### Verification

- Handler bind: Tcb + WRITE + isolation; Endpoint + WRITE. The
  stored cap is the full `Capability`, revalidated generation-exact
  per use.
- Delivery: `FaultSnapshot` stored on TCB; IPC to handler with
  `label=vector`, `words[0..4]=[rip, fault_addr, error_code,
  rflags]`, badge 0, no caps. Faulted thread parks in `Faulted`.
- `FAULT_REPLY_PATCH_CONTEXT` (action 3): patch-mask checked
  against `FAULT_PATCH_KNOWN_BITS` (RIP|RSP|RFLAGS|RAX). Patched
  RIP must be user-canonical non-zero; patched RSP must be
  16-byte aligned user-canonical; patched RFLAGS filtered through
  `USER_RFLAGS_ALLOWED_BITS` (CF/PF/AF/ZF/SF/TF/IF/DF/OF/RF/AC/ID)
  with bit1 and IF force-set. **No kernel RFLAGS bits (IOPL/NT/VM86)
  are patchable.** No privilege escalation via fault reply.
- `FAULT_GET_SNAPSHOT`: copies `FaultSnapshotAbi` to user pointer
  via `write_fault_snapshot_output` → `copy_to_user`. The snapshot
  contains `vector, fault_addr, error_code, rax, rip, rsp, rflags`
  — all user-visible values. No kernel register leak (the snapshot
  is the faulted thread's own context).

---

## 11. VSpace ops (Axis 11)

### Method

Read `SYS_FRAME_MAP`, `SYS_FRAME_UNMAP`, `SYS_FRAME_PROTECT`,
`SYS_VSPACE_MAP_FRAME`, `SYS_VSPACE_MAP_ANON` arms.

### Verification

- `SYS_FRAME_MAP` (8): Frame + READ; WRITE/EXECUTE per flags;
  W^X; cross-root needs REVOKE. `decode_frame_page_flags` masks
  to `FRAME_MAP_KNOWN_BITS`.
- `SYS_FRAME_UNMAP` (9): Frame + WRITE; ownership/REVOKE.
- `SYS_FRAME_PROTECT` (10): Frame + READ; per-flag rights;
  W^X; ownership/REVOKE.
- `SYS_VSPACE_MAP_FRAME` (30): Frame/IoMem + WRITE; W^X;
  cross-root needs REVOKE; VSpace ownership verified. See F-22-14
  for the READ-right concern.
- `SYS_VSPACE_MAP_ANON` (39): feature-gated; W^X. See F-22-13
  for the overflow concern.

---

## 12. VM block (Axis 12)

### Method

Read arms 50–59 and `vm.rs`, `cap/space.rs` VM-family functions.

### Verification

All VM arms return typed `SYS_ERR_VM_*` errors. Authority is
VirtioDevice (VM_CREATE), Vm (VCPU_CREATE, INJECT_INTERRUPT,
SET_MSR/IO_INTERCEPT, DERIVE_GMEM), Vcpu (VCPU_RUN/PAUSE),
GuestMemory (GMEM_MAP/UNMAP). `SYS_VM_DERIVE_GMEM` correctly
requires GRANT (not WRITE). `EXECUTE` is never legal on VM-family
caps. No VM destroy syscall (teardown via revoke).

**VCPU_RUN lifetime observation (not a finding — cap-lifecycle
context, excluded per brief R-22-2):** `VcpuRunContext` holds raw
`*mut` pointers to `VcpuObject`/`VmObject`/`GuestMemoryObject`
after `CAP_SPACE` is dropped. The objects live in static arrays
(`MAX_VMS=16`, `MAX_VCPUS=64`, `MAX_GMEMS=16`), so there is no
heap-deallocation UAF. The `ActiveVcpuGuard` + `dying` latch
prevent slot reuse during a run. This is cap-lifecycle internal
behavior, excluded from scope.

---

## 13. DMA block (Axis 13)

### Method

Read arms 60–66 and `dma_domain.rs`, `cap/space.rs` DMA functions.

### Verification

All DMA arms return typed `SYS_ERR_DMA_*` errors. Authority is
DmaDomain + WRITE/READ. `SYS_DMA_MAP` uses the ratified
RSI=iova/RDX=frame order (pinned by `abi_gates`). `SYS_DMA_ATTACH_DEVICE`/
`DETACH_DEVICE` return `SYS_ERR_DMA_UNSUPPORTED` in non-test builds
(feature-gated, excluded). Reserved 67–69 return
`SYS_ERR_DMA_UNSUPPORTED`. `SYS_DMA_DOMAIN_GETFAULT` returns `0` +
RSI/RDX/R10 on fault, `u64::MAX` when no fault (documented).

---

## 14. VirtIO block (Axis 14)

### Method

Read arms 40–48 and `virtio/` subsystem.

### Verification

Feature-gated (`virtio`); absent feature → `u64::MAX` (unknown-
syscall path). Authority is VirtioDevice + WRITE/READ. Errors are
`u64::MAX` (not typed — consistent with the older ABI). Queue
setup, notify, ISR, status, DMA map/unmap, bind, roundtrip all
check cap + device-active state. `SYS_VIRTIO_BIND` installs
`R|W|G|V` rights (fixed by policy, not caller-chosen).

**Observation (not a finding — device-facing, `virtio`-gated
Provisional):** `SYS_VIRTIO_SETUP_QUEUE` does not validate queue
IOVAs against the IOMMU domain before programming the device.
This is a device-facing concern within the `virtio` feature gate,
not a Ring-3 kernel-memory issue.

---

## 15. Boot capability environment (Axis 15)

### Method

Read contract §5 and `shared/src/slot_layout.rs`. Cross-checked
against `cap/space.rs` provisioning.

### Verification

- `RootCspaceProfile::Minimal`: slots 0 (self CNode ALL), 1
  (bootstrap Untyped 4 MiB RAM ALL). Matches source.
- `RootCspaceProfile::SystemManager`: slots 0–3, 20–21, 23–28,
  30. Matches source.
- Spawned-child CSpace: slots 0–5, 256+, 272+, 288, 320. Matches
  `slot_layout.rs`.
- Foreign untyped → IoMem only: enforced by `SYS_RETYPE` type
  gate. Usable-RAM untyped cannot produce IoMem.

---

## 16. Reserved/edge (Axis 16)

### Method

Read the dispatch `_` arm and reserved 67–69 arms.

### Verification

- 67–69: return `SYS_ERR_DMA_UNSUPPORTED` (`mod.rs:4818-4824`).
  Confirmed.
- 70+ and unlisted: return `u64::MAX` via `_` arm (`mod.rs:4827`).
  Confirmed.
- `MAX-11+` unreachable: no error code is allocated below
  `MAX-10`. Confirmed.

---

## 17. Contract-vs-source fidelity (Axis 17)

### Method

Cross-checked every §3 row's registers, rights, and reachable
errors against the real arm. Checked §3.6 deviation list, §4 cap
types, §6 fault model, §7 notification model, §8 lifecycle.

### Verification

- §1 register convention: matches source (RAX/RDI/RSI/RDX/R10/
  R8/R9/R12/R13/R14/R15). R14=RecvOutput confirmed for RECV/CALL/
  REPLY_RECV. R15=timeout confirmed for blocking IPC.
- §3.1–§3.5 tables: all 70 arms match the documented registers,
  rights, and errors.
- §3.6 deviation list: all 13 items verified (R14 for RECV, R15
  timeout, R8 for REPLY_RECV window, CALL register-only reply,
  FAULT_GET_SNAPSHOT RSI, FAULT_REPLY extended args, VCPU_RUN
  RDX/R8/R9, DMA_GETFAULT RSI/RDX/R10, DMA_MAP RDX=frame,
  DMA_ATTACH/DETACH R8, VIRTIO_SETUP_QUEUE R9, RETYPE RSI=root-
  slot, REPLY_RECV non-CALL RSI-as-out-ptr).
- §4 cap types: discriminants 0–17 match `parse_cap_type` in
  `helpers.rs`. Rights bits match. Retypeable set matches.
- §6 fault model: patch-mask bits, RFLAGS filter, action enum
  all match source.
- §7 notification model: signal/wait/bind/ack semantics match.
- §8 lifecycle: generation-exact identity, retype, copy/mint/move,
  IPC transfer, revoke all match source.

**No contract-vs-source discrepancies found** beyond the
pre-filed items (F-22-1/2/8) which are documented in the contract
itself.

---

## 18. Wrapper fidelity re-check (Axis 18)

### Method

Read `libveridian/src/syscalls.rs` and `vmm_smoke/src/main.rs`.
Checked every wrapper's register mapping, the `syscall()`/
`syscall7()` inline asm, and the `SELF_CNODE << 6` idiom.

### Verification of pre-filed items

**F-22-4 — INFO (confirmed, cosmetic):** `SELF_CNODE << 6 | slot`
appears 4 times in `vmm_smoke/src/main.rs` (lines 148, 158, 159,
188). `SELF_CNODE == 0`, so the shift vanishes and the result is
the bare slot index. The shift should be `<< 12` (root radix) if
`SELF_CNODE` were ever non-zero, but as-is it is correct. Cosmetic,
no runtime effect.

**F-22-9 — INFO (confirmed):** No wrappers exist for
CNODE_COPY/MINT/MOVE, most TCB ops, fault trio, VSPACE_CREATE,
IOPORT, INTERRUPT_BIND, POLICY_INJECT, IRQ_ACK, MIGRATE,
FRAME_MAP family, CSPACE_ROOT_RADIX, DMA block. Confirmed — these
syscalls are invoked via raw `syscall()` in test code or not at
all. No security impact (wrapper gap, not a kernel defect).

**F-22-10 — INFO (confirmed):** `syscall()` and `syscall7()` do
not initialize R12–R15 (stale). No callee reads them: non-IPC
syscalls don't consume R12–R15, and IPC syscalls have custom asm
blocks that explicitly set all needed registers. The
`preserves_flags` option on the inline asm is technically dubious
(`syscall`/`sysretq` modify RFLAGS via FMASK), but this is a
userland compiler-hint issue, not a kernel vulnerability.

### Wrapper register mapping

All wrappers correctly map arguments to the contract §1 register
convention. No wrapper passes an argument in the wrong register.
`virtio_bind` hardcodes `RDX=0` (rights) instead of exposing it
to the caller — a missing-argument fidelity issue, not a wrong-
register contract violation.

---

## Findings table

| ID | Severity | Mechanism | Disposition |
|---|---|---|---|
| **F-22-11** | **CRITICAL** | `IA32_FMASK=0x200` masks only IF; DF=1 from Ring 3 (`std`) reverses `rep movsb` in `copy_from_user`/`copy_to_user`. `copy_from_user` writes below the kernel dst buffer — kernel-memory corruption primitive. TF=1 causes `#DB` per instruction (DoS/livelock). NT=1 refuted for 64-bit `iretq` (task switching unsupported). | **Open — gating.** Fix: set `FMASK` to mask DF/TF/NT (minimum `0x200 \| (1<<10) \| (1<<8) \| (1<<14)` = `0x6400`), or emit `cld` at syscall entry. |
| **F-22-12** | MEDIUM | `swapgs`→`sysretq` exit window: exception/NMI runs with user GS + user RSP. NMI uses IST (stack safe) but GS is wrong; non-IST exceptions push onto user RSP. Latent: no current handler uses `gs:[…]`, but user-RSP push is a concrete stability risk. | **Open — follow-up.** Fix: move `swapgs` after `sysretq` is unavoidable (arch constraint); instead use IST for all non-NMI vectors, or keep kernel RSP until after `sysretq` via a trampoline. |
| **F-22-13** | MEDIUM | `SYS_VSPACE_MAP_ANON` (39): no `vaddr + size` overflow check; `v` can wrap past `USER_CANONICAL_TOP`. Sub-issues: no page zeroing (info disclosure, LOW); no rollback on partial failure (resource leak, LOW). | **Open — follow-up.** Fix: check `user_vaddr.checked_add(size) <= USER_CANONICAL_TOP`; zero pages before mapping; roll back on partial failure. |
| **F-22-14** | LOW | `SYS_VSPACE_MAP_FRAME` (30) checks only WRITE, not READ. Source matches contract (WRITE only), but x86 cannot enforce user-mode write-only pages — mapped page is always readable. READ-right semantics unenforceable. | **Open — contract-design question.** Either require READ (matching `SYS_FRAME_MAP`) or document that WRITE implies READ for Frame/IoMem. |
| **F-22-15** | LOW | `SYS_TCB_FAULT_REPLY` (27) dispatch does not reject `frame.rsi` outside `{0,1,2,3}` before calling scheduler. Scheduler rejects (fail-closed), but dispatch validation is weaker than documented enum. | **Open — hardening.** Add explicit `match frame.rsi { 0..=3 => _, _ => return u64::MAX }` in the dispatch. |
| **F-22-16** | LOW | `SYS_TCB_MIGRATE` (37) does not bounds-check `target_cpu` (`frame.rdx as usize`). Scheduler rejects (fail-closed). | **Open — hardening.** Add `target_cpu < ncpus` check in dispatch. |
| **F-22-1** | LOW | `SYS_REPLY_RECV` rejects `R10 > 0` (reply extra-words). Documented in contract §3.1 + ADR-0010. ABI-amendment pending. | **Pre-filed — confirmed.** Mechanism matches filing exactly. |
| **F-22-2** | LOW | `ipc_receive_window` stored on TCB but never consumed by delivery. Documented in contract §9 as Provisional. | **Pre-filed — confirmed.** Mechanism matches filing exactly. |
| **F-22-8** | LOW | `SYS_REPLY_RECV` non-CALL reply target: saved RSI reinterpreted as `RecvOutput` pointer. Documented in contract §3.6.13. Validated write, target's own VSpace, self-confused-deputy. | **Pre-filed — confirmed.** Mechanism matches filing; ranked LOW (documented, validated, no cross-privilege escalation). |
| **F-22-4** | INFO | `SELF_CNODE << 6 \| slot` in vmm_smoke — vestigial shift, correct because `SELF_CNODE==0`. | **Pre-filed — confirmed.** Cosmetic. |
| **F-22-9** | INFO | Missing wrappers for many syscalls. No security impact. | **Pre-filed — confirmed.** Wrapper gap. |
| **F-22-10** | INFO | `syscall()`/`syscall7` leave R12–R15 stale; no callee reads them. `preserves_flags` is dubious but userland-only. | **Pre-filed — confirmed.** No kernel impact. |

---

## Track-E gate verdict

**HOLD — CORRECTIVE CYCLE**

The Ring-3 ABI contract is conformant with the source on all
audited axes (register convention, error space, authority, fault
model, notification model, lifecycle, fastpath/slowpath parity,
contract-vs-source fidelity). The wrapper fidelity is high. The
pre-filed items F-22-1/2/4/8/9/10 are confirmed with mechanisms
matching the filings.

The gate cannot close due to **F-22-11 (CRITICAL)**: the entry
stub's `IA32_FMASK=0x200` allows DF=1 from Ring 3 to reverse
`rep movsb` in `copy_from_user`, producing a kernel-memory
corruption primitive. This is a single-register fix (widen FMASK
or emit `cld` at entry) but it is gating.

F-22-12 (MEDIUM) and F-22-13 (MEDIUM) are follow-up corrective
items. F-22-14/15/16 (LOW) are hardening items that can be
batched.

---

## Read-only attestation

I attest that this audit was performed read-only: no source,
contract, test, or generated-artifact file was modified. The
only file created is this report
(`AUDIT-EXTERNAL-PHASE22-2026-09-16.md`). `cargo check -p
veridian-kernel` was run as a read-only build verification (no
output artifacts retained). The `abi_gates` harness could not be
executed on this Windows host due to the pre-existing E0152
build-std environment failure (excluded per brief); the drift pins
were verified by source-text inspection instead.

---

*Normative source anchors: `kernel/src/syscall/mod.rs` (dispatch
arms), `kernel/src/syscall/helpers.rs`, `kernel/src/syscall/abi.rs`,
`kernel/src/arch/x86_64/syscall.rs` (entry stub, FMASK, fastpath),
`kernel/src/arch/x86_64/idt.rs` (ISR stub), `kernel/src/arch/x86_64/
interrupts.rs` (fault + IRQ delivery), `kernel/src/mm/usercopy.rs`,
`shared/src/syscall_abi.rs`, `libveridian/src/syscalls.rs`,
`vmm_smoke/src/main.rs`, `kernel/tests/r01a-host/src/abi_gates.rs`.*
