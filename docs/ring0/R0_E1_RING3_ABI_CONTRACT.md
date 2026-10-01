# R0.E1 — Ring-3 ABI Contract

**Status:** normative for conformance review (ruling R-22-1) — **not** a
freeze. The freeze is R0.12's job after Track C+E convergence. This
document is the single normative reference for what a Ring-3 component
can observe and invoke. Where it conflicts with any other source the
dispatcher (`kernel/src/syscall/mod.rs`) and this document win; stale
comments elsewhere are bugs to be corrected.

**Authority:** every register mapping, rights requirement, and error
code below was derived line-by-line from `kernel/src/syscall/mod.rs`
(the real dispatch arms), `kernel/src/syscall/helpers.rs` (the
lookup/validation funnel), `kernel/src/cap/space.rs` (capability
lifecycle), `kernel/src/arch/x86_64/syscall.rs` (the register-level IPC
fastpath), `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs`
(the ABI twins), and `shared/src/slot_layout.rs` (boot slot contract).

**Scope (R-22-2):** the Ring-3-visible surface only — syscall numbers,
registers, errors, boot-time capability environment, fault and
notification semantics, capability lifecycle as Ring-3 observes it.
Kernel internals are context, not contract.

---

## 1. Invocation convention (x86_64 `syscall`)

Entry is the `syscall` instruction; the kernel reads a saved
`SyscallFrame` (`kernel/src/syscall/abi.rs:276-295`).

| Register | Role |
|---|---|
| RAX | syscall number (in) / return value (out) |
| RDI | arg1 |
| RSI | arg2 |
| RDX | arg3 |
| R10 | arg4 |
| R8  | arg5 |
| R9  | arg6 (extended) |
| R12 | arg7 (extended) |
| R13 | **reserved — ignored (pass 0)** (was the receive-window input on CALL/REPLY_RECV; removed F-22-2, Phase 22.4e — the kernel never consumes it and stores 0 into the woken peer's frame) |
| R14 | IPC receive `RecvOutput` pointer (SYS_RECV / SYS_CALL / SYS_REPLY_RECV) |
| R15 | IPC deadline in **microseconds** — an **absolute instant** on the published scheduler clock `TelemetryData.sched_now_us` (IPC Fase 5; was a relative per-arm budget before) — on the blocking IPC syscalls (SEND, RECV, CALL, REPLY_RECV); `0` = block forever (unchanged sentinel); a deadline already reached expires **immediately** as `SYS_ERR_IPC_TIMEOUT` without queueing |

Rules:

- `RCX` and `R11` are clobbered by the `syscall` instruction itself.
- The kernel never preserves caller values in argument registers beyond
  the documented per-syscall outputs. Unlisted output registers are
  **undefined** on return.
- Reserved argument registers documented as "—" in the tables below
  MUST be zero where a dispatcher arm checks them
  (e.g. `SYS_TCB_CREATE` RDX, `SYS_TCB_FAULT_GET_SNAPSHOT` RDX/R10/R8/R9/R12,
  `SYS_REPLY_RECV` R10). Fail-closed: non-zero reserved arguments return
  `u64::MAX`.
- All capability-pointer (CPtr) arguments are indices into the calling
  thread's CSpace rooted at its root CNode (radix 12, guard 0): a CPtr
  `N < 4096` names root slot `N`; larger CPtrs walk into nested CNodes
  (each level consumes 12 bits, least-significant first).

### 1.1 Entry/exit flag contract (F-22-11 / F-22-12, Phase 22.4)

- `IA32_FMASK = 0x47700` masks IF|TF|DF|IOPL|NT|AC at `syscall` entry;
  `syscall_entry` additionally executes `cld` as its first instruction,
  and `isr_common_stub` executes `cld` after the conditional `swapgs`
  (IDT delivery clears TF/NT/RF but never DF). Userland may therefore
  hold DF=1 in Ring 3 (e.g. after `std`) without consequence — the
  kernel never inherits it. Note: QEMU TCG masks DF unconditionally at
  `syscall` (an emulation gap, not the hardware contract).
- **Exit-window invariant (residual, verified):** IF=0 at every
  `swapgs`→`sysretq` — FMASK masks IF at entry, all in-kernel `sti`
  sites are `was_enabled`-guarded restores, and IRQ delivery uses
  interrupt gates — so only non-maskable vectors (NMI/#MC/#DF,
  IST-stacked) can reach the window, where `GS.base` is already the
  user's. **Handlers reachable in the syscall-exit window must not
  perform gs-relative memory access.** The staged `RCX`/`R11` come only
  from entry-saved `SyscallFrame` fields (hardware-canonical) or
  validator-filtered values (`validate_user_thread_entry`,
  `validate_user_stack_top`, `validate_user_rflags`), so `sysretq`
  cannot `#GP` in-window.

## 2. Error convention

All failures return `u64::MAX` (`0xFFFF_FFFF_FFFF_FFFF`) or a typed
error in the reserved band `u64::MAX-1 ..= u64::MAX-26`: /* Re-aim (ipc-fase3): REPLY_LOST adjoins WOULD_BLOCK */

| Value | Name | Semantics |
|---|---|---|
| `u64::MAX` | *(generic)* | Unspecified failure: invalid cptr/type/rights, bad argument, object state, OOM, or any failure without a narrower code. Also the return for an unknown syscall number (any number not in the table below). |
| `MAX-1` | `SYS_ERR_IPC_TIMEOUT` | The R15 deadline fired while blocked on SEND / RECV / CALL / REPLY_RECV — or was **already reached at arm time** (`deadline ≤ sched_now_us`): the caller then returns the typed error on the same syscall without ever queueing (IPC Fase 5). The blocked operation did not complete; the caller was dequeued. |
| `MAX-2` | `SYS_ERR_IPC_COPYOUT` | Copyout-after-commit failure: the message (and any transferred caps) already committed; the receiver's `RecvOutput` buffer rejected the copy. **The message is lost; deposited caps REMAIN in the receiver's CSpace.** |
| `MAX-3` | `SYS_ERR_VM_UNSUPPORTED` | VM-family operation requires a backend/feature this build/host lacks (also: unimplemented `vmlaunch`/`vmrun` paths). |
| `MAX-4` | `SYS_ERR_VM_DENIED` | VM-family authority failure: missing/insufficient rights, wrong cap type, dead/recycled/authority-less cap, CDT ancestry rejection, cap-space/registry denial. |
| `MAX-5` | `SYS_ERR_VM_INVALID` | VM-family argument/state failure: bad GPA/perms, bad slot, duplicate or conflicting state. |
| `MAX-6` | `SYS_ERR_DMA_UNSUPPORTED` | DMA-domain operation not implementable in this build/profile (e.g. `SYS_DMA_ATTACH_DEVICE`/`DETACH_DEVICE` outside the host/virtio+broker profile; reserved numbers 67–69). |
| `MAX-7` | `SYS_ERR_DMA_DENIED` | DMA-domain authority failure: rights/type/CDT/cap-space/registry denial. |
| `MAX-8` | `SYS_ERR_DMA_INVALID` | DMA-domain argument failure: bad alignment, zero/overflowing length, overlapping mapping, frame/rights mismatch for the requested perms. |
| `MAX-9` | `SYS_ERR_RECLAIM_RETAINED` | `SYS_CNODE_REVOKE` success-with-information: authority was removed unconditionally, but at least one object was retained for deferred drain (e.g. a non-`Quiesced` DmaDomain). |
| `MAX-10` | `SYS_ERR_OBJECT_DESTROYED` | Woken because the endpoint/notification the thread was blocked on was destroyed (drain-and-fail). Distinct from timeout: the peer is gone. |
| `MAX-11` | `SYS_ERR_DEVICE_UNKNOWN` | `SYS_DEVICE_CLAIM`: the packed target names no record in the platform inventory (unknown namespace/id). |
| `MAX-12` | `SYS_ERR_DEVICE_CLAIMED` | `SYS_DEVICE_CLAIM`: a live claim generation already owns the device (exclusive conflict or duplicate claim — INV-DD-2/13). |
| `MAX-13` | `SYS_ERR_DEVICE_INDETERMINATE` | `SYS_DEVICE_CLAIM`: the previous generation is in `RevokeIndeterminate` — cleanup unconfirmed, re-claim blocked (GCP-6). |
| `MAX-14` | `SYS_ERR_DEVICE_FAILED` | `SYS_DEVICE_CLAIM`: the device is in the terminal `Failed` lifecycle state. |
| `MAX-15` | `SYS_ERR_CLAIM_INVALID` | `SYS_DEVICE_CLAIM`: malformed request — bad namespace/access value, occupied anchor or window slots, wrong caller profile, unwritable target CNode. |
| `MAX-16` | `SYS_ERR_MSI_IR_ABSENT` | `SYS_INTERRUPT_MSI_BIND`: interrupt remapping is absent or unarmed on the device's covering IOMMU unit — fail closed, never a compatibility-format message (P36-R3 / A-36-2). |
| `MAX-17` | `SYS_ERR_MSI_BAND_EXHAUSTED` | `SYS_INTERRUPT_MSI_BIND`: the covering unit's allocatable IRTE band (indices above the direct-mapped source-id ceiling) — or the reserved MSI vector band — has no free slot. |
| `MAX-18` | `SYS_ERR_MSI_KIND_ABSENT` | `SYS_INTERRUPT_MSI_BIND`: the claimed device's frozen record declares no message-signaled interrupt kind (MSI/MSI-X). |
| `MAX-19` | `SYS_ERR_IPC_CANCELLED` | A blocked IPC wait was cancelled by `SYS_TCB_SUSPEND` while the thread was suspended — the wait was revoked by capability authority (a-sch-corr, A-SCH-1-1). |
| `MAX-20` | `SYS_ERR_IPC_NO_RECV_SLOTS` | IPC Fase 1 (ADR-IPC-FASE1): a SEND/CALL carrying capabilities was refused before the rendezvous because the head receiver's declared receive window cannot hold them — delivered to the *sender* (a queued sender is woken with it; a live sender returns it; a `SYS_CALL` client never enters the reply wait). A receiver never observes this error. |
| `MAX-21` | `SYS_ERR_IRQ_VECTOR` | `SYS_IRQ_CONTROL`: the RSI vector is outside the servable window 33..=151 — exceptions <32, LAPIC timer vector 32 (line 0), the MSI band 152..=167, unrouted vectors 168..=249, the kernel IPI cluster 250..=254, and the spurious vector 255 all refuse here (A-EXP-IRQ-1). |
| `MAX-22` | `SYS_ERR_IRQ_BADGE` | `SYS_IRQ_CONTROL`: `badge`=0 — a zero-bits word can never wake a waiter, so the bind refuses before any state moves. |
| `MAX-23` | `SYS_ERR_IRQ_DENIED` | `SYS_IRQ_CONTROL`: cap/authority/registry refusal — control cap not an Interrupt cap or missing GRANT, dead CDT edge, `line` outside the control cap's encoded range, notification cap wrong type or missing WRITE, occupied `out_slot`, registry/dedupe failure, or IOAPIC RTE programming failure. |
| `MAX-24` | `SYS_ERR_IRQ_BOUND` | `SYS_IRQ_CONTROL`: the line is already bound — `BOUND_INTERRUPTS` holds a non-MSI binding on `line = vector - 32`. |
| `MAX-25` | `SYS_ERR_IPC_WOULD_BLOCK` | IPC Fase 2 (ADR-IPC-FASE2): a `SYS_NBSEND`/`SYS_NBRECV` non-blocking poll found no deliverable peer — the caller was never queued, stamped, or armed. **Distinct from `SYS_ERR_IPC_TIMEOUT`** (which implies a blocked wait was dequeued); a would-block resolution is the poll's normal empty-queue answer, not a wake class. Renumbered `MAX-21` → `MAX-25` at corr-ipc-fase2 — `MAX-21..24` is the fused `SYS_ERR_IRQ_*` band (F-IPC2-REV-1). |
| `MAX-26` | `SYS_ERR_IPC_REPLY_LOST` | IPC Fase 3 (ADR-IPC-FASE3): the caller's reply debt died before a reply was committed — the server was suspended, deleted, torn down by `SYS_PROCESS_EXIT` or `SYS_TCB_FAULT_REPLY`, or its reply channel died to a fault teardown while the client sat in `BlockedOnReply`. The client wakes with this code on its `SYS_CALL` resume path — **distinct from `SYS_ERR_IPC_CANCELLED`** (the caller's own wait revoked by suspend) **and `SYS_ERR_OBJECT_DESTROYED`** (the rendezvous object died): here the *reply peer* died. |
| `MAX-27` | `SYS_ERR_NOTIFICATION_UNBADGED` | IPC Fase 4 (ADR-IPC-FASE4): `SYS_SIGNAL` on a Notification cap whose `badge == 0` — signals are authenticated by the cap's badge, and a zero badge can never produce a distinguishable word, so the call refuses before any state moves. The cap stays valid for `SYS_WAIT`/mint/bind — only the signal leg is gated. New `LAPSE_BAND_FLOOR`. |

`u64::MAX-28` and below are **free/reserved** — not allocated. New error /* Re-aim (ipc-fase4): UNBADGED armed at MAX-27 */
codes are ABI amendments (R-22-2 / A-20-1 discipline): they require
architect review, never a silent allocation. The `SYS_ERR_IPC_CANCELLED`
row was allocated by a-sch-corr (A-SCH-1-1); `SYS_ERR_IPC_NO_RECV_SLOTS`
by IPC Fase 1 (ADR `docs/adr/IPC-FASE1.md`); `SYS_ERR_IPC_WOULD_BLOCK`
by IPC Fase 2 (ADR `docs/adr/IPC-FASE2.md`); `SYS_ERR_IPC_REPLY_LOST`
by IPC Fase 3 (ADR `docs/adr/IPC-FASE3.md`); `SYS_ERR_NOTIFICATION_UNBADGED`
by IPC Fase 4 (ADR `docs/adr/IPC-FASE4.md`). The `SYS_ERR_DEVICE_*` band
was allocated by Phase 23.3 (ADR-0011); the `SYS_ERR_MSI_*` band by
Phase 36 (A-36-2 — the kernel and shared twins carry it since Phase
36.3); the `SYS_ERR_IRQ_*` band by A-EXP-IRQ-1.

## 3. Syscall table (0–79)

Legend: **Auth** = required capability type + right on the *primary*
cptr argument. Additional caps and their required rights are listed in
the argument column. All errors are `u64::MAX` unless a typed code is
listed.

### 3.1 Core (0–39)

| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 0 | `SYS_YIELD` | — | 0 | none |
| 1 | `SYS_SEND` | RDI=ep, RSI=word0, RDX=label, R10=extra_words(0..7), R8=extra_ptr (**deprecated with bound IPC buffer** — envelope read from `send_words`), R9=extra_caps(0..3), R12=cptrs_ptr (**deprecated ibid.** — `send_cptrs`), R15=deadline | 0 on delivered; `SYS_ERR_IPC_NO_RECV_SLOTS` when the head receiver's declared window cannot hold the caps (Fase 1); on block: 0 or wake-time `SYS_ERR_IPC_TIMEOUT` / `SYS_ERR_OBJECT_DESTROYED` / send error | Endpoint+WRITE; each transferred cap needs GRANT. **Ownership gate (R0.8 §1.4):** a device-resource cap deposits only into the CSpace of its OwningRoot (receiver root == OwningRoot); `Authority` caps never transfer — reject is fail-closed `u64::MAX` before commit, no partial deposit |
| 2 | `SYS_RECV` | RDI=ep, RDX=**reserved — ignored (pass 0)**, **R14=out_ptr** (ignored when the TCB has a bound IPC buffer — output goes to `out_*`, Fase 1), R15=deadline | word0; `RecvOutput` copyout → R14 buffer or bound buffer; IPC_TIMEOUT / IPC_COPYOUT / OBJECT_DESTROYED | Endpoint+READ |
| 3 | `SYS_RETYPE` | RDI=ut_cptr, RSI=dest_slot (**root-CNode slot index**, not a walked cptr), RDX=obj_type, R10=size_bits, R8=count | 0 | Untyped+WRITE; dest slot must be empty; type gates per §7. **Ownership gate (R0.8 §1.3):** retype→IoMem over a range intersecting a *declared* device MMIO window requires the caller's root to own the device under a live claim generation — otherwise `u64::MAX`; undeclared foreign ranges unaffected |
| 4 | `SYS_PRINT` | RDI=str_ptr, RSI=len (≤4096) | 0 | none (debug) |
| 5 | `SYS_THREAD_ID` | — | caller tid | none |
| 6 | `SYS_THREAD_ARG0` | — | caller's creation arg0 | none |
| 7 | `SYS_CNODE_COPY` | RDI=src_cptr, RSI=dest_cnode_cptr, RDX=dest_slot | 0 | src: any non-Null + GRANT; dest cptr: CNode+WRITE; slot empty. **Ownership gate (R0.8 §1.4):** a device-resource cap copies only into the CSpace of its owning root; `Authority` caps are non-delegable — always rejected |
| 8 | `SYS_FRAME_MAP` | RDI=frame_cptr, RSI=vaddr, RDX=flags | 0 | Frame+READ; WRITE right needed if `FRAME_MAP_WRITE`, EXECUTE if `FRAME_MAP_EXEC`; cross-root mapping needs REVOKE; W^X enforced |
| 9 | `SYS_FRAME_UNMAP` | RDI=frame_cptr | unmapped vaddr | Frame+WRITE; non-owner roots may unmap only their own mappings and only with REVOKE |
| 10 | `SYS_FRAME_PROTECT` | RDI=frame_cptr, RSI=new_flags | 0 | Frame+READ (+WRITE/EXECUTE per requested flags); REVOKE for non-owner mappings |
| 11 | `SYS_CSPACE_ROOT_RADIX` | — | root CNode radix bits (12) | none |
| 12 | `SYS_TCB_BIND_CURRENT` | RDI=tcb_cptr | 0 | Tcb+WRITE; rebind over another thread needs REVOKE |
| 13 | `SYS_TCB_SET_PRIORITY` | RDI=tcb_cptr, RSI=priority (0..255) | 0 | Tcb+WRITE, bound, isolation (same-root or REVOKE) |
| 14 | `SYS_TCB_BIND_THREAD` | RDI=tcb_cptr, RSI=target_tid | 0 | Tcb+WRITE; target tid nonzero+live; isolation; rebind needs REVOKE |
| 15 | `SYS_TCB_SUSPEND` | RDI=tcb_cptr | 0 | Tcb+WRITE, bound, isolation; cancels in-flight blocking IPC first |
| 16 | `SYS_TCB_RESUME` | RDI=tcb_cptr | 0 | Tcb+WRITE, bound, isolation |
| 17 | `SYS_TCB_CONFIGURE` | RDI=tcb_cptr, RSI=entry, RDX=stack_top(0=auto), R10=vspace_root_phys(0=keep), R8=cspace_cptr(0=keep), R9=initial_rdi(0=none) | provisioned stack top (auto) or 0 | Tcb+WRITE, bound, isolation; R8 cap: CNode+READ; entry must be nonzero user-canonical; nonzero stack must be 16-byte aligned. R9 seeds the thread's initial RDI (R0.8 §3 DDENV delivery for loader-spawned driver domains; 0 preserves the legacy rdi=0 entry state) |
| 18 | `SYS_TCB_START` | RDI=tcb_cptr | 0 | Tcb+WRITE, bound, isolation |
| 19 | `SYS_TCB_CREATE` | RDI=tcb_cptr (must be **unbound**), RSI=arg0, RDX=0 | new tid | Tcb+WRITE; thread inherits caller's CSpace+VSpace roots and TCB-object priority |
| 20 | `SYS_TCB_DELETE` | RDI=tcb_cptr | 0 | Tcb+WRITE, bound, isolation; unbinds the TCB object after deleting the thread |
| 21 | `SYS_CNODE_MINT` | RDI=src_cptr, RSI=dest_cnode_cptr, RDX=dest_slot, R10=new_rights, R8=badge | 0 | src: non-Null + GRANT; dest: CNode+WRITE; slot empty; `new_rights` masked by source rights; badge semantics per §7. **Ownership gate (R0.8 §1.4):** device-resource caps mint only within the owning root's CSpace; `Authority` caps non-delegable |
| 22 | `SYS_CNODE_MOVE` | RDI=src_cptr, RSI=dest_cnode_cptr, RDX=dest_slot | 0 | src: non-Null + GRANT; dest: CNode+WRITE; slot empty; source slot cleared. **Ownership gate (R0.8 §1.4):** same as COPY/MINT — device-resource caps stay inside the owning root's CSpace; `Authority` caps non-delegable |
| 23 | `SYS_CNODE_REVOKE` | RDI=tgt_cptr | 0 or `SYS_ERR_RECLAIM_RETAINED` | target: any valid cptr in caller's root; CDT subtree invalidated; authority removed first, reclaim best-effort |
| 24 | `SYS_SIGNAL` | RDI=notif_cptr, RSI=**ignored** (IPC Fase 4 — the word the kernel ORs is the *cap's own `badge`*, never a caller-supplied value) | 0; `SYS_ERR_NOTIFICATION_UNBADGED` when `badge == 0` | Notification+WRITE + `badge != 0` |
| 25 | `SYS_WAIT` | RDI=notif_cptr | pending word (consume-and-clear); blocks if zero; **no timeout** | Notification+READ |
| 26 | `SYS_TCB_SET_FAULT_HANDLER` | RDI=tcb_cptr, RSI=ep_cptr | 0 | Tcb+WRITE, bound, isolation; Endpoint+WRITE; stored cap is generation-exact and revalidated per use |
| 27 | `SYS_TCB_FAULT_REPLY` | RDI=tcb_cptr, RSI=action, RDX/R10/R8/R9/R12 per action | 0 | Tcb+WRITE, bound, isolation; see §6 |
| 28 | `SYS_TCB_FAULT_GET_SNAPSHOT` | RDI=tcb_cptr, **RSI=out_ptr** to `FaultSnapshotAbi`, RDX/R10/R8/R9/R12=0 | 0 | Tcb+READ, bound, isolation |
| 29 | `SYS_VSPACE_CREATE` | — | new VSpace PML4 phys addr | none (registered to caller's root) |
| 30 | `SYS_VSPACE_MAP_FRAME` | RDI=frame_cptr, RSI=vspace_phys(0=self), RDX=vaddr, R10=flags | 0 | Frame **or** IoMem + WRITE; RAM→Frame only, non-RAM→IoMem only; cross-root needs REVOKE; vspace must be caller's or owned/TCB-authorized; W^X; `FRAME_MAP_WC` only affects non-RAM. **READ is not separately gated** — x86-64 has no user-write-only page (WRITE implies architectural readability); see §4 note |
| 31 | `SYS_IOPORT_ENABLE` | RDI=tcb_cptr, RSI=ioport_cptr | 0 | Tcb+WRITE + isolation; IoPort+READ; installs the cap's port range on the target TCB (max 4 ranges, idempotent) |
| 32 | `SYS_INTERRUPT_BIND` | RDI=interrupt_cptr, RSI=notif_cptr, RDX=badge | 0 | Interrupt+READ; Notification+WRITE. **Singleton requirement (R0.8 §5):** the cap's IRQ range must be exactly one line (start==end) — a multi-line range fails closed `u64::MAX`; subdivide by `SYS_CNODE_MINT` first. IRQ = the singleton line; fails if IRQ already bound or registry full (16) |
| 33 | `SYS_CALL` | SEND regs (R8/R12 deprecated with bound buffer, same as row 1) + R14=out_ptr, R15=deadline (R13 **reserved — ignored (pass 0)**) | reply word0; RDX=reply label, R9=cap count, R12=cap slot0; `SYS_ERR_IPC_NO_RECV_SLOTS` when the head receiver's window cannot hold the caps — the client never enters the reply wait (Fase 1); IPC_TIMEOUT / OBJECT_DESTROYED / IPC_COPYOUT | Endpoint+WRITE; GRANT per transferred cap. **Ownership gate (R0.8 §1.4):** identical to row 1 — device-resource caps deposit only into the OwningRoot's CSpace; `Authority` caps never transfer |
| 34 | `SYS_REPLY_RECV` | RDI=ep, **reply envelope = SYS_SEND verbatim** (IPC Fase 3): RSI=reply word0, RDX=reply label, R10=extra_words(0..7), R8=extra_ptr (unbuffered only — a buffered caller's words come from `send_words`), R9=reply_caps(0..3), R12=cptrs_ptr (unbuffered only — `send_cptrs` when buffered), R14=out_ptr (ignored with bound buffer — output goes to `out_*`), R15=deadline | next client's word0; wake: RDI=badge, RSI=sender_tid, RDX=label, R8≠0 iff extra words, R9=cap count, R12=cap slot0; copyout → R14 | Endpoint+READ; GRANT per reply cap. **Ownership gate (R0.8 §1.4):** identical to row 1 — reply device-resource caps deposit only into the OwningRoot's CSpace; `Authority` caps never transfer. **Fase 3:** reply caps deliver **verbatim** — no WRITE-narrow mint; a server that wants to hand less derives a reduced cap first |
| 35 | `SYS_POLICY_INJECT` | RDI=policy_cptr, RSI=user ptr to `PolicyRules`, RDX=tcb_cptr | 0 | Policy+WRITE; Tcb+WRITE, bound, isolation; `rules.target_tid` must equal the cap-bound tid (checked, never the lookup key); `new_period≠0`, `new_budget≤new_period` |
| 36 | `SYS_IRQ_ACK` | RDI=interrupt_cptr | 0 | Interrupt+READ; unmasks the bound IRQ. **Singleton requirement (R0.8 §5):** same as row 32 — multi-line range caps fail closed |
| 37 | `SYS_TCB_MIGRATE` | RDI=policy_cptr, RSI=target_tid, RDX=target_cpu, R10=tcb_cptr | 0 | Policy+WRITE; Tcb+WRITE, bound, isolation; `target_tid` must equal the cap-bound tid (checked, never the lookup key); target cpu live |
| 38 | `SYS_SET_AFFINITY` | RDI=tcb_cptr, RSI=cpu_mask | 0 | Tcb+WRITE, bound, isolation |
| 39 | `SYS_VSPACE_MAP_ANON` | RDI=vaddr, RSI=size, RDX=flags | 0 | feature `vspace-map-anon` only — otherwise `u64::MAX`; vaddr page-aligned ≤ `USER_CANONICAL_TOP`; W^X |

### 3.2 VirtIO block (40–48) — feature `virtio`; absent feature → `u64::MAX` (unknown-syscall path). Row 48's arm additionally requires `pci-program` (dual gate): under `virtio`-without-`pci-program` row 48 returns `u64::MAX` while rows 40–44 return the 0 no-op shape.

| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 40 | `SYS_VIRTIO_SETUP_QUEUE` | RDI=dev_cptr, RSI=queue_idx(u16), RDX=queue_size(u16), R10=desc_iova, R8=avail_iova, R9=used_iova | queue_notify_off (u16); `pci-program` absent → 0 (no-op) | VirtioDevice+WRITE, device active |
| 41 | `SYS_VIRTIO_NOTIFY` | RDI=dev_cptr, RSI=queue_idx | 0 | VirtioDevice+WRITE, device active |
| 42 | `SYS_VIRTIO_READ_ISR` | RDI=dev_cptr | ISR byte; 0 when no ISR cfg | VirtioDevice+READ, device active |
| 43 | `SYS_VIRTIO_GET_STATUS` | RDI=dev_cptr | device status byte | VirtioDevice+READ, device active |
| 44 | `SYS_VIRTIO_SET_STATUS` | RDI=dev_cptr, RSI=status(u8) | 0 | VirtioDevice+WRITE; setting `DRIVER_OK` (bit 2) runs feature negotiation (VERSION_1 + IOMMU_PLATFORM) and sets FEATURES_OK in the same write |
| 45 | `SYS_VIRTIO_DMA_MAP` | RDI=dev_cptr, RSI=vaddr, RDX=len, R10=perms(bit0=read,bit1=write) | 0 | VirtioDevice+WRITE; device-window authorize; page-aligned nonzero len; contiguous mapped phys backing |
| 46 | `SYS_VIRTIO_DMA_UNMAP` | RDI=dev_cptr, RSI=iova, RDX=len | 0 | VirtioDevice+WRITE; `iommu-program` required for real unmap |
| 47 | `SYS_VIRTIO_BIND` | RDI=dest_cnode_cptr, RSI=slot, R10=device_handle | 0 | dest CNode+WRITE; installs a `VirtioDevice` cap with `R|W|G|V` (rights fixed by policy, not caller-chosen). **Ownership (R0.8 §1.3):** claim-equivalent for handoff-table devices — binds ownership of the named device to the destination root; rejected when the device is owned by another root |
| 48 | `SYS_VIRTIO_ROUNDTRIP_RESULT` | RDI=dev_cptr, RSI=verdict, RDX=used_idx(unused), R10=FNV-1a checksum | 0 | VirtioDevice+WRITE; `virtio`+`pci-program` only; single-shot latch; kernel independently re-verifies device-visible memory before accepting PASS |

### 3.3 Process exit (49)

| # | Name | Args | Returns | Auth |
|---|---|---|---|---|
| 49 | `SYS_PROCESS_EXIT` | — | **never returns on success** | none; fail-closed `u64::MAX` if a sibling thread shares the CSpace or VSpace and is Running, if the pending-exit table is full, or if the CSpace still holds TCB caps. Teardown order: threads → CSpace → (switch away) → VSpace+TCB reaped post-switch |

### 3.4 VM family (50–59)

All VM syscalls return `0`/payload on success or a typed
`SYS_ERR_VM_*` error; `u64::MAX` only for malformed cptr plumbing that
precedes typed-error mapping. Legal rights on Vm/Vcpu/GuestMemory caps
are `READ|WRITE|GRANT|REVOKE` — `EXECUTE` is never legal.

| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 50 | `SYS_VM_CREATE` | RDI=authority_cptr, RSI=dest_cnode_cptr, RDX=dest_slot, R10=backend_hint(0=auto,1=VMX,2=SVM) | backend kind (`VM_BACKEND_*`) | `Authority` cap (type 18) +WRITE with grant class `VM_HOSTING` — kernel-issued via `SYS_DEVICE_CLAIM` on the inventory's virtualization record, mint-once, generation-exact, non-delegable (R0.8 §6); dest CNode+WRITE; fail-closed — probe/provision/authority failure creates nothing |
| 51 | `SYS_VCPU_CREATE` | RDI=vm_cptr, RSI=dest_cnode_cptr, RDX=dest_slot | vcpu table index | Vm+WRITE; dest CNode+WRITE |
| 52 | `SYS_VCPU_RUN` | RDI=vcpu_cptr | 0 + **RDX=exit kind, R8=payload0, R9=payload1** (`VCPU_RUN_EXIT_*`) | Vcpu+WRITE; runs on the calling thread (run-latched); the only blocking VM call |
| 53 | `SYS_VCPU_PAUSE` | RDI=vcpu_cptr | 0 | Vcpu+WRITE; cooperative — pause lands at next interceptable point |
| 54 | `SYS_GMEM_MAP` | RDI=gmem_cptr, RSI=frame_cptr, RDX=gpa, R10=perms(`GMAP_PERM_*`) | 0 | GuestMemory+WRITE; Frame+WRITE |
| 55 | `SYS_GMEM_UNMAP` | RDI=gmem_cptr, RSI=gpa | 0 | GuestMemory+WRITE |
| 56 | `SYS_VM_INJECT_INTERRUPT` | RDI=vm_cptr, RSI=vector(u8) | 0 | Vm+WRITE |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | RDI=vm_cptr, RSI=msr(u32), RDX=flags(u8, `MSR_INTERCEPT_*`) | 0 | Vm+WRITE |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | RDI=vm_cptr, RSI=port(u16), RDX=flags(u8, `IO_INTERCEPT_*`) | 0 | Vm+WRITE |
| 59 | `SYS_VM_DERIVE_GMEM` | RDI=vm_cptr, RSI=dest_cnode_cptr, RDX=dest_slot | 0 | Vm+**GRANT** (not WRITE); dest CNode+WRITE; GuestMemory cap lands as a CDT child of the Vm cap (one per Vm) |

There is deliberately **no VM destroy syscall** — teardown is
capability-lifecycle behavior (R0.5 §9): revoke the Vm cap.

### 3.5 DMA domain (60–66) + reserved (67–69)

All DMA syscalls return `0`/payload or a typed `SYS_ERR_DMA_*` error.
Legal rights on a DmaDomain cap are `READ|WRITE|GRANT|REVOKE` —
`EXECUTE` is never legal.

| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 60 | `SYS_DMA_DOMAIN_CREATE` | RDI=authority_cptr, RSI=dest_cnode_cptr, RDX=dest_slot | 1-based domain object id | `Authority` cap (type 18) +WRITE with grant class `DEVICE_DMA` **or** `VM_HOSTING`, **or** a `Vm` cap +WRITE; dest CNode+WRITE |
| 61 | `SYS_DMA_DOMAIN_QUIESCE` | RDI=domain_cptr | 0 | DmaDomain+WRITE; cooperative pre-verb before revocation |
| 62 | `SYS_DMA_MAP` | RDI=domain_cptr, RSI=iova, **RDX=frame_cptr**, R10=len, R8=perms(u8) | 0 | DmaDomain+WRITE; Frame cap whose rights cover the requested DMA read/write; iova+len page-aligned, len≠0, no overflow/overlap, len≤frame size. **The RSI=iova / RDX=frame order is ratified (R0.6 §2.6, F-6) and pinned by `abi_gates` — do not transpose.** |
| 63 | `SYS_DMA_UNMAP` | RDI=domain_cptr, RSI=iova, RDX=len | 0 | DmaDomain+WRITE |
| 64 | `SYS_DMA_ATTACH_DEVICE` | RDI=domain_cptr, R8=device_cptr | 0 | DmaDomain+WRITE; device: `VirtioDevice`+READ (a pure device handle — the retired `VM_AUTHORITY_TAG` overload no longer exists; non-test builds → `SYS_ERR_DMA_UNSUPPORTED`) |
| 65 | `SYS_DMA_DETACH_DEVICE` | RDI=domain_cptr, R8=device_cptr | 0 | same as attach |
| 66 | `SYS_DMA_DOMAIN_GETFAULT` | RDI=domain_cptr | 0 + **RSI=reason, RDX=iova, R10=device_attachment_id** when a fault is recorded; `u64::MAX` when none | DmaDomain+READ |
| 67 | `SYS_DMA_RESERVED_67` | — | `SYS_ERR_DMA_UNSUPPORTED` | reserved — never allocate without a design-doc amendment |
| 68 | `SYS_DMA_RESERVED_68` | — | `SYS_ERR_DMA_UNSUPPORTED` | reserved |
| 69 | `SYS_DMA_RESERVED_69` | — | `SYS_ERR_DMA_UNSUPPORTED` | reserved |

**Unallocated numbers** — anything ≥92 — take generic
`u64::MAX` via the unknown-syscall arm. Rows 70–77 are allocated in
§3.7; rows 67–69
return the typed `SYS_ERR_DMA_UNSUPPORTED` arm above, and rows
72/78/79 now return the same typed `SYS_ERR_DMA_UNSUPPORTED` refusal
(re-typed at a-shared-corr, F-SHARED-1-2 — a declared-but-unimplemented
door claims the same refusal class as 67–69; the `u64::MAX` tail
owns only genuinely undeclared numbers). Row 88 is armed —
`SYS_IRQ_CONTROL` claims it (A-EXP-IRQ-1), declared at the merged tip /* Re-aim (corr-ipc-fase2): the sibling lane's reservation landed */;
row 91 is armed — `SYS_REPLY` claims it (IPC Fase 3, ADR
`docs/adr/IPC-FASE3.md`); row 92 is armed — `SYS_TCB_BIND_NOTIFICATION`
claims it (IPC Fase 4, ADR `docs/adr/IPC-FASE4.md`). /* Re-aim (ipc-fase4): row 92 armed */

### 3.6 Explicit register-deviation list (vs the base RDI/RSI/RDX/R10/R8 pattern)

1. `SYS_RECV` output pointer is **R14**, not RSI. (The stale `RSI=out_buf_ptr` note in `shared/src/syscall_abi.rs`'s doc table and the `SYS_RECV` arm comment in `kernel/src/syscall/mod.rs` are corrected — R14 is authoritative.)
2. `R15` = IPC deadline on SEND/RECV/CALL/REPLY_RECV — **IPC Fase 5: an absolute instant in µs on the published scheduler clock `TelemetryData.sched_now_us`** (the BSP `local_ticks` face, byte offset 72 of the 80-byte repr(C) struct, RO on the n page at **`0x7FFF_FF00_0048`**): `0`=forever; `deadline ≤ sched_now_us` at arm time resolves the call immediately as `SYS_ERR_IPC_TIMEOUT` without queueing; a `SYS_CALL`'s single R15 binds the whole call (send leg + reply wait share the instant). `SYS_WAIT` has **no** deadline input. `SYS_NBSEND`/`SYS_NBRECV` leave R15 **unused** — the row itself is the zero-timeout (IPC Fase 2).
3. The receive-window inputs — `SYS_RECV` **RDX**, `SYS_CALL` **R13** — are **reserved — ignored (pass 0)** (F-22-2, Phase 22.4e): the window was validated and stored on the TCB but never consumed by delivery; the field, both stores, and the validation are removed. The kernel stores **0** into the woken peer's frame R13 rather than echoing the caller's value. `SYS_REPLY_RECV`'s R8 left the reserved set at IPC Fase 3 — it is the reply envelope's extra-words pointer for an unbuffered caller (item 17). /* Re-aim (ipc-fase3): R8 reallocated to the reply envelope */
4. `SYS_CALL` reply delivery reports like `SYS_RECV`: RAX=word0, RDX=label, RSI=server tid, RDI=0 (a reply carries no badge), R8≠0 iff the reply carried extra words, R9=cap count, R12=first deposited cap slot (0 when none), R13=R14=0. Extra reply words land verbatim in the client's `RecvOutput`/`out_*` (`out_words[1..]`) — ADR-0010's words-only rejection is revoked by IPC Fase 3. /* Re-aim (ipc-fase3): reply envelope is the send envelope */
5. `SYS_TCB_FAULT_GET_SNAPSHOT` copies out to **RSI** (pointer to `FaultSnapshotAbi`); all other arg regs must be 0.
6. `SYS_TCB_FAULT_REPLY` extended args: action 2 → RDX=new RIP; action 3 → RDX=mask, R10=RIP, R8=RSP, R9=RFLAGS, R12=RAX (see §6).
7. `SYS_VCPU_RUN` returns the VmExit in **RDX/R8/R9**.
8. `SYS_DMA_DOMAIN_GETFAULT` returns fault fields in **RSI/RDX/R10**.
9. `SYS_DEVICE_CLAIM` (a) packs its claim target into **RDI** (namespace in
   bits 63:56, id in bits 47:0 — §3.7; **bits 55:48 are reserved-zero —
   non-zero → `SYS_ERR_CLAIM_INVALID`**), and (b) returns the claim
   generation in **RDX** (`RAX=0` + `RDX=claim_generation`).

### 3.7 Device/broker block (70–79) — Provisional (Phase 23.3, ADR-0011)

| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 70 | `SYS_DEVICE_CLAIM` | RDI=target packed: bits 63:56=namespace (**0**=PCI-BDF, **1**=Platform device, **2**=Authority record), **bits 55:48=reserved-zero (non-zero → `SYS_ERR_CLAIM_INVALID`)**, bits 47:0=id (PCI: `bus<<16\|dev<<11\|fn<<8`; platform/authority: record id); RSI=target CNode cptr (caller-addressed); RDX=base slot (window start); R10=access (0=Exclusive, 1=Shared→resolves Exclusive per R0.8 §1.5); R8=anchor slot in the **caller's** root CNode; R9, R12–R15=0 (**R11 is never captured** — the CPU writes the RFLAGS image into R11 at `syscall` entry, so no reserved check applies to it) | `0` + **RDX=claim_generation**; typed `SYS_ERR_DEVICE_*`/`CLAIM_INVALID` (`MAX-11..15`), `u64::MAX` for cap/rights plumbing failures | **SystemManager root profile only.** Kernel mints the device's whole resource set into the target window — IoMem cap per declared MMIO window, singleton Interrupt cap per declared IRQ source, `DEVICE_DMA` Authority cap when the record declares DMA scope, pure `VirtioDevice` device handle — plus a revocable claim-anchor `Authority` cap (grant class `BROKER_FACING`) at R8; the entire installed set derives CDT-child of the anchor, so `SYS_CNODE_REVOKE(anchor)` is the release path (R0.8 §2/§4.2). All-or-nothing: any failure installs nothing |
| 71 | `SYS_VCPU_REGS` (**ALLOCATED** — A-29-1, Phase 30.1) | RDI=vcpu_cptr, RSI=op (`VCPU_REGS_OP_*`: 0=read, 1=write, 2=set-RIP, 3=read-NRIP — ops 2/3 ignore reg_id), RDX=reg_id (`VCPU_REG_*`, 0–18) in / value out (ops 0/3), R10=value in (ops 1/2) | `0` + **RDX=value** (ops 0/3); typed `SYS_ERR_VM_*`; `u64::MAX` for malformed cptr plumbing | Vcpu+WRITE; scalars in/out — no user pointer (DQ-30-2, P30-R4); parked, non-dying vcpu only (`Entered`→VcpuNotParked, dying→VcpuDying, unallocated op/reg-id & NRIP write→`SYS_ERR_VM_INVALID`); `VCPU_REG_END`=19 is the closed-extensible append point for A-30-1; §9.5 currency untouched by door ops |
| 72 | reserved — named for A-30-1 `SYS_VCPU_SREGS` | — | `SYS_ERR_DMA_UNSUPPORTED` (re-typed at a-shared-corr, F-SHARED-1-2) | named, not consumed — never allocate without an amendment |
| 73 | `SYS_GMEM_MAP_RANGE` (**ALLOCATED** — A-30-2, Phase 30.2) | RDI=gmem_cptr, RSI=window CNode cptr, RDX=gpa_base in / committed pages out, R10=perms (`GMAP_PERM_*`), R8=page_count, R9=slot_base | `0` + **RDX=pages committed** (the maximal contiguous-phys prefix of the window, ≤ page_count — the caller re-issues at `slot_base+=ret`, `gpa+=ret*4K`); typed `SYS_ERR_VM_*`; `u64::MAX` for malformed cptr plumbing | GuestMemory+WRITE; window CNode+WRITE holding live 4 KiB `Frame` caps; perms validated once up front; at most one tracker interval per call; partial failure unwinds the committed prefix in map-reverse order |
| 74 | `SYS_GMEM_MAP_IOMEM` (**ALLOCATED** — A-32-1, Phase 32.1) | — | — | allocated by A-32-1 at Phase 32 — normative text lives in `PLAN-PHASE32.md` §Amendments |
| 75 | `SYS_DEVICE_CFG` (**ALLOCATED** — A-32-4, Phase 32.1) — **bounded extension:** Phase-36.4 architect ruling, ratified 36.7 | RDI=device_cptr (the claim-minted `VirtioDevice` handle — both mints resolve: a working handle → `VIRTIO_DEVICES` entry BDF; a tagged-inert handle → packed-target decode, PCI namespace only), RSI=offset (dword-aligned, `< 0x1000`), RDX=dir (`DEVICE_CFG_DIR_*`: 0=read, 1=write), R10=value (writes) | `0` + **RDX=dword read** (dir 0); `u64::MAX` outside the permitted write mask | Reads reach any offset of the claimed function's config space over `pci::ecam`; writes are a read-modify-write gated to exactly two targets — `offset`=0x04 (the PCI_COMMAND/PCI_STATUS pair) with `value & !PCI_COMMAND_DOOR_MASK`==0 (mask `0x0407`: IO\|MEM\|BME\|INTX_DISABLE — the RMW means the status half never sees a write-1-to-clear), **or** `offset`=the function's walked MSI-X (`0x11`) capability base with `value & !MSIX_MSG_CTRL_DOOR_MASK`==0 (mask `0xC000_0000`: msg-ctrl Enable bit + Function Mask bit only — cap id/next/table-size never see the write; the bounded A-32-4 extension, Phase 36.4); every other offset and bit is a typed refusal. Ownership: the caller's root must own the handle's claim generation (CDT liveness + `ownership::owner_of` match — the same gate shape as A-32-1) covering every write before the BDF resolves; accepted writes are journaled (`SYS_DEVICE_CFG: msix mc bdf=… off=… enable=… fmask=…`) |
| 76 | `SYS_VCPU_KICK` (**ALLOCATED** — A-36-1, Phase 36.1) | RDI=vcpu_cptr (WRITE) | `0`; typed `SYS_ERR_VM_*` (denied: wrong cap type / missing WRITE / dead CDT ancestry; invalid: unknown or dying vcpu); `u64::MAX` for malformed cptr plumbing | Latches the kick flag on the vcpu — never spinning on the vcpu latch (`try_lock` only for the dying refusal). A resident vcpu (`Entered{cpu}` — the resident mirror names a cpu) additionally takes the kick IPI at `VCPU_KICK_IPI_VECTOR` (254) so the armed INTR intercept forces the in-flight `vmrun` out (DQ-36-1(a)); a parked vcpu consumes the flag at next run entry before backend dispatch. The consuming run reports `VCPU_RUN_EXIT_KICK`=16 — never a host-vector `ExternalInterrupt` (DQ-36-2(a)). Returns on latch+IPI — "current or next run observes the kick", no latency bound (P36-R2); a second kick on a latched flag coalesces to `Ok` |
| 77 | `SYS_INTERRUPT_MSI_BIND` (**ALLOCATED** — A-36-2, Phase 36.3) | RDI=device_cptr (the claim-minted `VirtioDevice` handle), RSI=MSI/MSI-X table index, RDX=notification_cptr (WRITE), R10=badge, R9=out_slot in the caller's root CNode | `0` + **RDX=remappable message address, R8=message data**; typed `SYS_ERR_MSI_*` (`MAX-16..18` — IR absent/unarmed on the covering unit → `MSI_IR_ABSENT`; IRTE/vector/binding band exhausted → `MSI_BAND_EXHAUSTED`; record declares no MSI/MSI-X kind → `MSI_KIND_ABSENT`) / `SYS_ERR_CLAIM_INVALID` (occupied out_slot, malformed index, duplicate `(claim,index)`); `u64::MAX` for cap/rights plumbing | VirtioDevice+WRITE under the claim-authority owner gate (CDT liveness + owner match — the `SYS_DEVICE_CFG` shape); Notification+WRITE; out_slot empty. Lazily mints a per-vector singleton `Interrupt` cap at out_slot bound to one table entry of the claimed function; the kernel owns the IRTE index band above the direct-mapped sid ceiling (DQ-36-4(a)) and the reserved IDT vector band above the IOAPIC ceiling (DQ-36-5(a)) — dispatch routes vector → binding → `signal_and_consume`; `SYS_IRQ_ACK` on the cap re-arms the binding slot (edge semantics, §7). The attach-time sid-indexed parked entry is untouched — never a compatibility-format message (P36-R3) |
| 78 | `SYS_SHAREDFRAME_PROTECT` (**ALLOCATED** — A-D1-4) | RDI=sf_cptr (SharedFrame+WRITE), RSI=window `gpa_base` (4 KiB-aligned, in-window), RDX=new `FRAME_MAP_*` rights word | `0` + **RDX=installs re-protected**; `u64::MAX` on cap/rights plumbing and the family's typed refusals | SharedFrame+WRITE; demote-only — `rights` must be a subset of every live install's recorded flags (widening refused before any PTE or record is touched); `FRAME_MAP_EXEC` refused; a named page with no installs refuses; per-record consult is the A-D1-1 sweep verbatim (Destroyed → stale pair drops; NeverRegistered → fail closed; pending-shootdown → retry leg; live → `reprotect_page_expect` under one edit hold); both paired records' `map_flags` rewrite in the pass |
| 79 | reserved | — | `SYS_ERR_DMA_UNSUPPORTED` (re-typed at a-shared-corr, F-SHARED-1-2) | never allocate without an A-20-1 amendment |

Semantics are normative in `docs/ring0/R0_8_DRIVER_DOMAINS.md` §2 — this
row fixes only the encoding. Generation-exact issuance, the re-claim
matrix, and GCP-6 indeterminate-revoke behavior are contract, not options.
9. `SYS_DMA_MAP` uses **RDX=frame_cptr, RSI=iova** (ratified non-obvious order, pinned by `abi_gates`).
10. `SYS_DMA_ATTACH_DEVICE`/`DETACH_DEVICE` carry the device cptr in **R8**.
11. `SYS_VIRTIO_SETUP_QUEUE` uses R9 (used_iova) — the only non-IPC syscall that consumes the extended arg registers besides the IPC family and `SYS_DMA_MAP`'s R8.
12. `SYS_RETYPE`'s RSI is a **root-CNode slot index**; `SYS_CNODE_*`'s RSI is a **walked CNode cptr**. Do not conflate them.
13. `SYS_REPLY_RECV`/`SYS_REPLY` reply delivery has **one
    reply-target semantics** (IPC Fase 3): the target is always a
    `SYS_CALL`-framed client — the pre-Fase-3 non-CALL arm
    (`tx_frame.rax != SYS_CALL`, a SEND-origin thread promoted to
    reply-blocked by chained delivery, whose saved **RSI** was
    repurposed as its `RecvOutput` pointer) is **removed**: the
    promotion path only ever binds CALL-framed clients, so the arm
    was dead by gate and is deleted rather than retained. The
    surviving semantics: the reply target is the implicit TCB state
    (server `reply_owed` ↔ client `reply_thread`), never a
    user-passed thread id; the client wakes with `RAX`=reply word0,
    `RDX`=reply label, `RSI`=server tid, `RDI`=0 (a reply carries no
    badge), `R9`/`R12` reply-cap count/slot0, `R8`≠0 iff extra words,
    `R13`=0, `R14`=0, and the full 8-word reply lands in the
    client's `RecvOutput`/bound-buffer `out_*` (item 4/17 — the
    buffered output write is the same infallible direct-map path as
    every other delivery). /* Re-aim (ipc-fase3): single reply semantics — RSI-as-out-ptr removed */
14. `SYS_DEVICE_CFG` returns the read dword in **RDX** (dir 0) — A-32-4.
15. `SYS_INTERRUPT_MSI_BIND` returns the authored remappable message
    address in **RDX** and the message data in **R8** — A-36-2.
16. `SYS_TCB_SET_IPC_BUFFER` (row 87, IPC Fase 1): `RDI=tcb_cptr`,
    `RSI=frame_cptr` (`0` = unbind), `RDX=user_vaddr` — the recorded
    user mapping; the kernel **never dereferences it** (all buffer
    access is via the pinned frame's physical address through the
    direct map). See the Fase-1 disposition below.
17. When a thread has a bound IPC buffer (row 87), the `SYS_SEND` /
    `SYS_CALL` / `SYS_REPLY_RECV` / `SYS_REPLY` envelope pointer
    registers **R8 and R12 are ignored** — extra words come from
    `IpcBufferAbi.send_words` and cap CPtrs from `send_cptrs` (counts
    stay in R10/R9). The register-path retirement scheduled at the
    close of Fase 3 is **deferred** (the reply leg now consumes
    R8/R12 exactly like the send legs for an unbuffered caller — the
    removal wants a consumer census and is a later phase's
    disposition; see the Fase-3 disposition below). /* Re-aim (ipc-fase3): register-path removal deferred — reply leg consumes it */
    Likewise `R14`'s `RecvOutput` out-ptr is **ignored** on a buffered
    receiver — the output lands in the buffer's `out_*` fields through
    an infallible direct-map write. Unbuffered threads keep the legacy
    register behaviour verbatim.
18. `SYS_IRQ_CONTROL` carries the notification cptr in **RDX**, the
    badge in **R10**, and the mint destination `out_slot` in **R9** —
    A-EXP-IRQ-1.

### 3.8 IRQ authority block (88) — A-EXP-IRQ-1
| # | Name | Args (in) | Returns | Auth |
|---|---|---|---|---|
| 88 | `SYS_IRQ_CONTROL` (**ALLOCATED** — A-EXP-IRQ-1) | RDI=control_cptr (Interrupt cap + **GRANT** whose encoded range covers `line = vector - 32` — the bootstrap global cap, a minted sub-range, or a claim-minted singleton all qualify), RSI=IDT vector (servable window **33..=151**, IOAPIC lines 1..=119), RDX=notification_cptr (WRITE — the signal right, matching rows 32/77), R10=badge (**nonzero** — stamped at bind; the ISR ORs only the recorded badge), R9=out_slot in the caller's root CNode | `0`; typed `SYS_ERR_IRQ_*` (`MAX-21..24` — vector outside window → `IRQ_VECTOR`; badge=0 → `IRQ_BADGE`; line already bound → `IRQ_BOUND`; cap/authority/registry/RTE refusal → `IRQ_DENIED`); `u64::MAX` for root/plumbing failures | Interrupt(control)+GRANT with line coverage; Notification+WRITE; out_slot empty. Mints the per-line IrqHandler object — a singleton `Interrupt` cap (`READ\|GRANT`, CDT child of the control cap's edge, authored INTx record propagated) — into `out_slot` and installs the binding masked in one door. Delivery reuses the §7 IRQ path verbatim (mask-on-arrival → `signal_and_consume(badge)` — bounded coalescing; generation + `ipc_block_seq` discipline untouched). `SYS_IRQ_ACK` on the minted cap re-arms (claim leg if claim-bound, singleton-edge liveness if unclaimed). Rows 32/77 byte-identical |
18. `SYS_NBSEND` (row 89, IPC Fase 2): the `SYS_SEND` register map
    verbatim (RDI=ep, RSI=word0, RDX=label, R10=extra_words, R8/R9/R12
    envelope, bound-buffer semantics identical), **R15 unused**.
    `SYS_NBRECV` (row 90): the `SYS_RECV` register map verbatim
    (RDI=ep, R14=out_ptr), RDX/R15 unused. See the Fase-2 disposition
    below.
19. `SYS_NBSEND`/`SYS_NBRECV` never enter the fastpath — rows 89/90
    resolve entirely on the slowpath (IPC Fase 2, disposition below).
20. `SYS_REPLY` (row 91, IPC Fase 3): the standalone reply leg —
    `RSI`=word0, `RDX`=label, `R10`=extra_words(0..7), `R8`=extra_ptr
    (unbuffered; `send_words` when buffered), `R9`=reply_caps(0..3),
    `R12`=cptrs_ptr (unbuffered; `send_cptrs` when buffered);
    `RDI`/`R14`/`R15` **reserved — ignored**. The reply target is the
    caller's own `reply_owed` TCB state — no endpoint cptr is read.
    Returns `0` on a committed reply, `SYS_ERR_IPC_NO_RECV_SLOTS` on
    a client-window refusal (binding restored, Fase-1 rule 6), or
    `u64::MAX` on misuse (no debt, torn target, moved frame).
    `SYS_REPLY` never enters the fastpath — row 91 resolves on the
    slowpath; replies carrying extra words or caps resolve on the
    slowpath on row 34 too (the REPLY_RECV fastpath stays gated to
    `R10`=`R9`=`R15`=0, serving word0+label replies only). /* Re-aim (ipc-fase3): row 91 armed; fastpath bound honest */
21. `SYS_TCB_BIND_NOTIFICATION` (row 92, IPC Fase 4): `RDI=tcb_cptr`
    (Tcb+WRITE, bound, isolation — the `SYS_TCB_SET_IPC_BUFFER` door
    verbatim), `RSI=notif_cptr` (Notification+READ; `0` = unbind).
    Binds the target thread to the notification 1:1 — the pairing
    installs atomically under one `CAP_SPACE -> THREADS[target]` hold
    (`Notification.bound_tcb` ↔ `Tcb.bound_notification`), refused
    (`u64::MAX`) while the target has a live `blocked_on`, is `dying`/
    `Suspended`, is already bound to another notification, or the
    notification is already bound to another thread. Unbind clears
    both sides when the pairing still matches. Refusals are `u64::MAX`,
    not typed — same class as the SET_IPC_BUFFER door.
22. **Signal delivery into a RECV-blocked bound thread** (IPC Fase 4):
    when a `SYS_SIGNAL` consult finds the notification's `bound_tcb`
    thread blocked in `BlockedOnReceive` on an endpoint (generation +
    `blocked_on` identity + `reply_thread.is_none()` + clean wait
    flags all rechecked under the same `CAP_SPACE` hold as the word
    OR), the thread is spliced out of that endpoint's queue by the
    standing `remove_thread` identity machinery and wakes with the
    **signal-class output**: `RAX`=word, `out_sender_tid = u64::MAX`
    (no thread sent it), `out_badge`=word, `out_label`=0,
    `out_length`=1, `out_words[0]`=word, `out_extra_caps_count`=0.
    The sender-tid `u64::MAX` sentinel is the receiver's
    signal-vs-message discriminator. The bound consult runs before
    the notification's own wait-queue pop; a runnable, send-blocked,
    reply-bound, or suspended bound thread is skipped and the signal
    falls through to the queue/accumulate path. A pending bound word
    is also consumed at `SYS_RECV` entry — the call returns the
    signal-class output without ever enqueueing.
    `SYS_INTERRUPT_BIND`/`SYS_IRQ_CONTROL` badge handling is unchanged
    (badge nonzero at bind, `SYS_ERR_IRQ_BADGE` on 0 — decision A
    rule 4's IRQ clause was already satisfied). /* Re-aim (ipc-fase4): bound notifications + authenticated badge bits */

## 4. Capability object types and rights

`CapType` discriminants (`kernel/src/cap/capability.rs`, mirrored by
`shared/src/syscall_abi.rs` `CAP_TYPE_*`):

| # | Type | Registry-backed | Retypeable | Legal rights | Notes |
|---|---|---|---|---|---|
| 0 | Null | — | no | none | absence of a cap |
| 1 | Untyped | yes | no | all | memory authority source |
| 2 | Tcb | yes | yes (size_bits=11) | all | thread-control object |
| 3 | CNode | yes | yes (radix 4..12) | all | CSpace node |
| 4 | Endpoint | yes | yes (6) | all | IPC rendezvous |
| 5 | Notification | yes | yes (6) | all | bitwise signaling |
| 6 | VSpace | no | no | all | created by `SYS_VSPACE_CREATE`, referenced by phys root |
| 7 | Frame | yes | yes (12, 21, 30) | all | 4 KiB/2 MiB/1 GiB RAM granule; mapping metadata + dma refcount |
| 8 | IoPort | no | no | all | object_ref packs `start|end<<16` port range |
| 9 | Interrupt | no | no | all | object_ref packs IRQ range |
| 10 | Policy | no | no | all | scheduler-policy authority |
| 11 | IoMem | yes | yes (12, foreign untyped only) | all | non-RAM/MMIO page |
| 12 | SharedFrame | yes | no | `R|W|G|V` | GPA-scoped delegated window over a GuestMemory's committed coverage — guest-RAM or claim-minted UC/IoMem intervals alike (A-D1-6) — minted by `SYS_SHAREDFRAME_DERIVE`, driven by `SYS_SHAREDFRAME_MAP`/`_UNMAP`/`_PROTECT` (A-D1-1, demote-only protect at A-D1-4) |
| 13 | VirtioDevice | no | no | `R|W|G|V` (fixed at bind) | broker-installed pure **device handle**; the `VM_AUTHORITY_TAG` authority overload is retired — see `Authority` (18) |
| 14 | Vm | yes | no | `R|W|G|V` | created by `SYS_VM_CREATE` |
| 15 | Vcpu | yes | no | `R|W|G|V` | created by `SYS_VCPU_CREATE` |
| 16 | GuestMemory | yes | no | `R|W|G|V` | derived by `SYS_VM_DERIVE_GMEM` |
| 17 | DmaDomain | yes | no | `R|W|G|V` | created by `SYS_DMA_DOMAIN_CREATE` |
| 18 | Authority | no | no | `R|W` (fixed at issuance) | kernel-issued only by `SYS_DEVICE_CLAIM`; `object_ref` packs an opaque u8 grant class — **1**=`VM_HOSTING`, **2**=`DEVICE_DMA`, **3**=`BROKER_FACING` (claim anchor). Non-retypeable, mint-once per claim, generation-exact to the claim, **non-delegable** (COPY/MINT/MOVE reject unconditionally) |

Rights bits: `READ=1<<0`, `WRITE=1<<1`, `EXECUTE=1<<2`, `GRANT=1<<3`,
`REVOKE=1<<4`, `ALL=0x1F`.

Non-registry types carry addressing/authority data in `object_ref`
(`IoPort`/`Interrupt` pack a range; `Policy`/`VirtioDevice`/`VSpace`/
`Null` have no registry generation).

`SYS_RETYPE` accepts only types `{Endpoint, Notification, CNode, Tcb,
Frame, IoMem}` (each with fixed `size_bits`/`count=1`; CNode takes radix
4..12). `Untyped`, `VSpace`, `IoPort`, `Interrupt`, `Policy`,
`SharedFrame`, `VirtioDevice`, `Vm`, `Vcpu`, `GuestMemory`, `DmaDomain`,
`Authority` are **not** retypeable — they are created by dedicated
syscalls or installed by the kernel/broker. `IoMem` may only be carved from a
"foreign" (non-usable-RAM) untyped; conversely usable-RAM untypeds
cannot produce `IoMem`.

**F-22-14 note (READ rights on frame mappings):** `SYS_VSPACE_MAP_FRAME`
(row 30) requires WRITE on the Frame/IoMem cap and does not separately
gate READ. On x86-64 this is complete, not a hole: the architecture has
no user-write-only page — a `WRITABLE|USER` PTE is architecturally
readable, so WRITE is necessary **and sufficient**; READ is implied.
`SYS_FRAME_MAP` (row 8) differs deliberately: it can express a
read-only mapping (flags without `FRAME_MAP_WRITE`), so it gates READ
up front and then requires WRITE/EXECUTE per requested flag. The two
surfaces are consistent — each gates exactly the rights the mapping
can express.

## 5. Boot capability environment

Every Ring-3 process starts with a root CNode of radix **12** (4096
slots, guard 0) installed as its CSpace root, addressed by CPtr 0 = the
self cap.

### 5.1 `RootCspaceProfile::Minimal` (ADR-0005 least privilege)

| Slot | Cap | Rights |
|---|---|---|
| 0 | self CNode | ALL |
| 1 | bootstrap Untyped (order-10 buddy block = **4 MiB**, RAM) | ALL |

Everything beyond these two must arrive by explicit grant.

### 5.2 `RootCspaceProfile::SystemManager` (the directly-loaded `init`)

| Slot | Cap | Provisioning |
|---|---|---|
| 0 | self CNode (ALL) | kernel `create_root_cspace` |
| 1 | bootstrap Untyped, 4 MiB RAM (ALL) | kernel (PMM order-10) |
| 2 | global IoPort, ports 0..65535 (ALL) | kernel |
| 3 | global Interrupt, IRQs 0..255 (ALL) | kernel |
| 20 | reserved/MMIO "foreign" Untyped, 4 KiB at first non-Usable bootinfo region (fallback `0xFEC00000`) | kernel from `BOOT_INFO` memory map |
| 21 | framebuffer "foreign" Untyped (only when bootinfo carries a framebuffer) | kernel from `BOOT_INFO` |
| 23 | dedicated frame Untyped, 4 MiB RAM | kernel |
| 24–28 | five agent-memory Untypeds, 4 MiB each (`AGENT_MEM_UNTYPED_SLOTS`) | kernel — the loader's pre-provisioning pool for child heaps/stacks |
| 30 | global Policy (ALL) | kernel |

Foreign untypeds cover non-usable physical memory and can only retype
to `IoMem` — they are the MMIO/framebuffer authority path.

### 5.3 Spawned-child CSpace (loader-provisioned; `shared/src/slot_layout.rs`)

| Slot | Cap |
|---|---|
| 0 | child self CNode |
| 1 | registry endpoint |
| 2 | scratch frame (ELF staging/messages) |
| 3 | child self endpoint (reply endpoint) |
| 4 | virtio provider TCB (driver agent) |
| 5 | virtio client endpoint (driver agent) |
| 256+ | LLM worker TCB window |
| 272+ | LLM worker start-notification window |
| 288 | LLM workers' shared done-notification |
| 320 | VirtioDevice cap (driver agent, broker-installed) |

Children get **mapped memory, not caps** — the loader maps agent heaps
from the slot-24..28 pool before start; a child cannot unmap, share, or
grow the grant.

## 6. Fault model (Ring-3 contract)

Three syscalls + the exception-delivery path
(`kernel/src/arch/x86_64/interrupts.rs::handle_user_fault`):

- **`SYS_TCB_SET_FAULT_HANDLER(tcb_cptr, ep_cptr)`** — installs the
  per-TCB handler endpoint. Requires Tcb+WRITE on a bound target under
  the same-root-or-REVOKE isolation rule, and Endpoint+WRITE. The stored
  handler is the full `Capability` — revalidated generation-exact at
  every fault delivery (a stale/revoked handler falls through to the
  default path).
- **Delivery** — on any Ring-3 exception (`cs&3==3`), the kernel:
  1. stores a `FaultSnapshot {vector, fault_addr, error_code, rax, rip, rsp, rflags}` on the faulted TCB;
  2. sends an IPC to the handler endpoint: `label=vector`, `length=4`, `words[0..4]=[rip, fault_addr, error_code, rflags]`, badge 0, no caps — the handler reads it with `SYS_RECV`/`SYS_REPLY_RECV` (`RecvOutput.sender_tid` = the faulted thread's tid);
  3. parks the faulted thread in `ThreadState::Faulted`.
  If no handler is installed or the handler cap is dead, the fault falls
  through to the default handler — **fail-closed halt** in this phase
  (no per-process kill exists yet; this is provisional development-stage
  behavior, not the final fault policy).
- **`SYS_TCB_FAULT_GET_SNAPSHOT(tcb_cptr, out_ptr)`** — copies the stored
  `FaultSnapshotAbi` to `out_ptr` (RSI). Tcb+READ. Fails if no fault is
  pending.
- **`SYS_TCB_FAULT_REPLY(tcb_cptr, action, ...)`** — resolves the fault.
  Tcb+WRITE + isolation. Actions:

  | Action | Name | Args | Effect |
  |---|---|---|---|
  | 0 | `FAULT_REPLY_RESTART` | all others 0 | faulted → `Inactive` (explicit reconfigure/start required) |
  | 1 | `FAULT_REPLY_RESUME` | all others 0 | faulted → `Ready`, retry current context |
  | 2 | `FAULT_REPLY_RESTART_AT` | RDX=new user RIP | rebuild context at entry, → `Ready` |
  | 3 | `FAULT_REPLY_PATCH_CONTEXT` | RDX=mask, R10=RIP, R8=RSP, R9=RFLAGS, R12=RAX | patch selected fields from the snapshot, → `Ready` |

  Patch-mask bits: `FAULT_PATCH_RIP=1<<0`, `RSP=1<<1`, `RFLAGS=1<<2`,
  `RAX=1<<3`. Mask must be non-zero and contain no unknown bits; an arg
  for an unselected field must be 0. Patched RIP must be user-canonical
  non-zero; patched RSP must be 16-byte aligned user-canonical (or the
  call fails); patched RFLAGS is filtered through
  `USER_RFLAGS_ALLOWED_BITS` (CF/PF/AF/ZF/SF/TF/IF/DF/OF/RF/AC/ID) with
  bit1 and IF force-set (`USER_RFLAGS_REQUIRED_BITS`).

## 7. Notification model

- **`SYS_SIGNAL(notif)`** — Notification+WRITE **with `badge != 0`**
  (IPC Fase 4): the kernel ORs the cap's `badge` into `word`; RSI is
  ignored. A `badge == 0` cap fails `SYS_ERR_NOTIFICATION_UNBADGED`
  (`MAX-27`) before any state moves — signal bits are *authenticated*
  (they prove which cap fired), not caller-supplied. If the
  accumulated word is non-zero and a waiter is queued — or the
  notification's bound thread is `BlockedOnReceive` on an endpoint —
  exactly one waiter receives the entire accumulated word and the
  word is cleared (atomic signal-and-consume, one `CAP_SPACE` hold —
  a signal wakes at most **one** waiter). The bound-thread consult
  runs first (item 22); the wait-queue pop is the fallback leg.
- **`SYS_WAIT(notif)`** — Notification+READ. If `word≠0`, returns it and
  clears it (non-blocking consume). Otherwise blocks in
  `BlockedOnNotification` until a signal delivers the accumulated word
  via RAX. **No timeout parameter** (no R15). Wake-by-destroy returns
  `SYS_ERR_OBJECT_DESTROYED`.
- **`SYS_TCB_BIND_NOTIFICATION(tcb, notif)`** (row 92) — Tcb+WRITE
  bound+isolation target, Notification+READ (or 0 to unbind). A bound
  thread that blocks in `SYS_RECV` stays sensitive to signals: a
  signal delivered while it is queued on the endpoint removes it and
  reports the signal class on the `RecvOutput` (item 22). The binding
  survives suspend/resume (a cancelled wait re-arms on the next RECV);
  TCB delete and notification destroy clear both halves of the
  pairing under their standing teardown holds.
- **`SYS_INTERRUPT_BIND(irq_cap, notif_cap, badge)`** — Interrupt+READ,
  Notification+WRITE, badge in RDX. Binds the IRQ named by the cap's
  range start to the notification. The binding retains the **full
  notification Capability** (generation + CDT edge) — a recycled slot or
  revoked binding can never be signalled. Registry capacity 16; duplicate
  IRQ binds fail.
- **`SYS_IRQ_CONTROL(control_cap, vector, notif_cap, badge, out_slot)`**
  — A-EXP-IRQ-1: Interrupt(control)+GRANT covering `line = vector - 32`,
  Notification+WRITE, nonzero badge in R10, empty `out_slot` in R9.
  Mint+bind in one door: the per-line IrqHandler (a singleton `Interrupt`
  cap, CDT child of the control edge) installs at `out_slot` and the
  binding records the notification + the stamped badge — the ISR ORs
  only that badge, never delivery-time bits. The binding installs
  masked; `SYS_IRQ_ACK` on the minted handler re-arms. Same registry,
  same retained-capability rule, same dedupe as `SYS_INTERRUPT_BIND`.
- **IRQ delivery** — on hardware IRQ `n` the IOAPIC masks the line and
  `trigger_hardware_interrupt` signals the bound notification with the
  bound **badge as the bits word**. The driver drains via `SYS_WAIT`.
- **`SYS_IRQ_ACK(irq_cap)`** — Interrupt+READ; unmasks the IOAPIC line.
  The protocol is mask-on-arrival → signal → WAIT → `IRQ_ACK` to
  re-arm. (Level-style discipline; the handler runs between mask and
  ack.) On an MSI/MSI-X cap minted by `SYS_INTERRUPT_MSI_BIND` there is
  no IOAPIC line: `SYS_IRQ_ACK` instead **re-arms the vector's binding
  slot** — edge semantics (a delivery consumed, the binding ready to
  fire again); the singleton rule is verbatim (A-36-2).
- Driver-facing signalers: IRQ bindings (badge bits) and any
  Notification+WRITE holder with `badge != 0`. `SYS_SIGNAL` wakes an
  endpoint-RECV-blocked thread **only** through the bound-notification
  pairing (item 22 — IPC Fase 4); it never wakes a send-blocked,
  reply-bound, or non-bound endpoint waiter; `SYS_SEND` never wakes
  notification-blocked threads — outside the bound pairing the two
  wait classes stay disjoint.

## 8. Capability lifecycle (Ring-3 view)

- **Identity is generation-exact.** A capability names `(type, object
  id, object generation)` plus a CDT edge `(cdt_node, cdt_gen)`. Every
  use re-validates the exact live instance inside the `CAP_SPACE` hold —
  a revoked cap, a recycled registry slot, or a dead CSpace root
  resolves as absent. Stale caps can never alias a new object.
- **`SYS_RETYPE`** carves objects out of an Untyped (WRITE). First caps
  get `created_cap_rights`: `R|W|G` intersected with the source
  untyped's rights, `REVOKE` always granted when legal for the family,
  `EXECUTE` from the family mask (Vm-family and DmaDomain never get X).
- **`SYS_CNODE_COPY`** clones a cap (same rights + badge) into an empty
  destination slot; source needs GRANT; the clone is a CDT child.
- **`SYS_CNODE_MINT`** derives `rights = source.rights ∩ requested` plus
  a badge. Source needs GRANT. For `IoPort`/`Interrupt` caps a non-zero
  badge is **range subdivision**, not an opaque badge: it encodes
  `child_start | child_end<<16`, must be a non-empty sub-range of the
  parent's, and the child's `object_ref` becomes the badge (the minted
  cap's badge resets to 0). For other types the badge is an opaque
  unforgeable token delivered to receivers on IPC send.
- **`SYS_CNODE_MOVE`** relocates a cap to an empty slot of another CNode
  (GRANT on source, WRITE on dest); the source slot is cleared.
- **IPC transfer** deposits *derived* caps into the receiver's CSpace:
  every transferred cap needs GRANT; deposited slots are reported in
  `RecvOutput.cap_slots`/`extra_caps_count`. **Ownership gate
  (R0.8 §1.4):** a device-resource cap (any cap carrying a
  `(DeviceId, claim_generation)` binding) deposits only when the
  receiver's CSpace root is the cap's OwningRoot; `Authority` caps are
  unconditionally non-transferable. Rejection is fail-closed inside the
  transactional deposit **before** message commit — the send returns
  `u64::MAX`, the message is not delivered, no partial deposit.
  Same-root (intra-domain) transfer stays legal. Committed transfers
  are never rolled back (C3 copyout contract, §2 `MAX-2`).
- **`SYS_CNODE_REVOKE`** invalidates the target's whole CDT subtree:
  authority is removed unconditionally first; reclamation is
  best-effort and deferred work is reported as
  `SYS_ERR_RECLAIM_RETAINED`. Revoking the root self-cap does not
  reclaim the live root.
- **Implicit teardown:** `SYS_PROCESS_EXIT` destroys the CSpace (with
  the sibling/TCB gates of §3.3); object teardown follows CDT
  invalidation — a revoked Vm/DmaDomain/endpoint stops resolving at the
  next use.

## 9. Versioning and stability classification

Per `docs/ring0/ABI_POLICY.md`: every public structure carries **ABI
major**, **ABI minor**, **feature bitmap**, architecture, backend
capabilities, security profile. Major breaks compatibility; minor adds
a compatible extension; patch never changes the contract;
experimental features are explicit and excluded from the stable
profile.

Feature-gated surface in this contract: `virtio` (40–48),
`pci-program` (40, 41, 42, 43, 44 real effects + 48's arm exists only
under it), `iommu-program` (45 real DMA map + 46 real unmap),
`vspace-map-anon` (39),
`r01b-runtime-ipc` (fault-injection test arm inside SYS_SEND —
test-only, never contractual), `pi-inheritance` (scheduling donation —
internal bookkeeping, invisible to the syscall contract itself),
`pi-inheritance-order` (implies `pi-inheritance`; **observable** —
delivery selects by effective priority, FIFO among equals — but
**best-effort**: an O(queue-length) `try_lock` scan per delivery
attempt that any contended node aborts; the miss defers, never
silently degrades to FIFO — IPC Fase 6). Neither PI gate is in the
default profile.

### Stability classification (R-22-1)

| Class | Surface |
|---|---|
| **Stable** (in use; numbers/discriminants fixed) | syscall numbers 0–39, 49; register convention §1; error codes `MAX`/`MAX-1`/`MAX-2`/`MAX-9`/`MAX-10`; cap types 0–11, 13; rights bits; boot slot layout §5; fault model §6; notification model §7; lifecycle §8 |
| **Provisional** (contracted but flagged pending in ABI_POLICY) | VirtIO block 40–48 (device-facing, `virtio`-gated); VM block 50–59 (`SYS_VM_CREATE`..`SYS_VM_DERIVE_GMEM` + `SYS_ERR_VM_*`); DMA block 60–66 (+`SYS_ERR_DMA_*`); **device/broker block 70–79 (`SYS_DEVICE_CLAIM` + `SYS_ERR_DEVICE_*`) and `Authority` cap type 18 — Phase 23.3/ADR-0011, land with the Phase-24 implementation**; `SYS_VSPACE_MAP_ANON` (feature-gated concession); `SYS_VIRTIO_ROUNDTRIP_RESULT` (single-shot test verb); pending decisions: exit formats, queue/event model, snapshots, dirty tracking, huge pages, nested virt, APICv/AVIC |
|| **Deferred** | `SharedFrame` (type 12) — the R0.1B.4 deferral lifted in part at A-D1-1: rows 81–83 mint/map/unmap the GPA-scoped delegated window with cap-only IPC transfer and the recorded-sweep uninstall discipline; row 78 (`SYS_SHAREDFRAME_PROTECT`, A-D1-4) demotes a window page's live installs; row 79 (`SYS_SHAREDFRAME_DMA_BIND`, A-D1-3) binds a window into a DMA domain; 2 MiB-backed windows landed at A-D1-2 as `SHAREDFRAME_MAP_HUGE` on row 82's `map_flags` (the D-1 first slice); 1 GiB-backed windows landed at A-D1-5 as `SHAREDFRAME_MAP_1G` on the same arg (the A-D1-2 named out-of-scope item — mutually exclusive with bit 3, and the row-81 `len_pages` bound lifted 1024 → 524288 so a leaf can sit at an interior window position; row-81 nested-window delegation landed at A-D1-6 — a GRANT-held `SharedFrame` cap is a legal derive source, minting a sub-window confined inside the parent's span that re-binds its bound gmem, CDT edge off the parent window cap; UC/IoMem-backed pages landed at A-D1-7 — a UC-covered extent installs through a live frame-registry object with the MMIO cache attribute (PWT|PCD, or PAT under `FRAME_MAP_WC`, including on PS leaves via `PAT_LARGE`); row 84 (`SYS_SHAREDFRAME_DMA_PROGRAM`, A-D1-8) wires a dma-bound window onto the bound domain's second-level page tables + the named VirtioDevice's context-table slot — the A-D1-3 named out-of-scope item; A-D1-11 widened row 84's program coverage to the whole bound device-set — every device carrying the bound DID's live assignment — consuming the "multi-device programming" residual while the anchor's cap/liveness/assignment gates and the RDX=installs-programmed out stay byte-identical; row 85 (`SYS_SHAREDFRAME_DMA_UNBIND`, A-D1-9) drains the installs' SLPT twins off the bound domain and clears the window's recorded program proof — the stamped-domain install refusal re-arms — the lifecycle counterpart to row 84; row 86 (`SYS_SHAREDFRAME_DMA_WIDEN`, A-D1-12) widens a live bound window's domain-visibility ceiling on its live binding — records-first ceiling re-stamp, per-install claim-row lockstep, SLPT-twin drain+replant through the recorded device-set — consuming the "rights widening" residual; the A-D1-11 named 'nested/shadow programming' residual landed at the record class (w9-iommu-nested-shadow): on coverage carrying the first-level arm (ECAP.NEST && ECAP.ECS on every covering unit) the row-84 door family plants a shadowed first-level `gva -> gpa` record per bound install, mirroring the second-level twin machinery — replant on map/commit and protect/bind-perms narrows, drain on unmap/unbind/destroy, capability-gated so coverage without the arm takes the byte-identical second-level-only path — while the shadow-FLPT leaf write + context-entry nested pointer arm stay honestly parked on this rig's `ECAP.NEST=0`/`ECS=0` emulated unit; true L2 nested gmem + EPT/NPT-side shadow sharing remain deferred). Reserved syscall numbers 67–69, 91+ and error codes `MAX-26+` /* Re-aim (corr-ipc-fase2): rows 89/90 armed + WOULD_BLOCK at MAX-25 — reserved bands re-scoped */. `SYS_TCB_MIGRATE`/`SYS_SET_AFFINITY`/`SYS_POLICY_INJECT` semantics are stable-surface but their scheduling effect is hardware-bound for full verification (I.3B) | /* Re-aim (merge-rev-ipc-fase2): union census at merged tip */
 || **Deferred** | `SharedFrame` (type 12) — the R0.1B.4 deferral lifted in part at A-D1-1: rows 81–83 mint/map/unmap the GPA-scoped delegated window with cap-only IPC transfer and the recorded-sweep uninstall discipline; row 78 (`SYS_SHAREDFRAME_PROTECT`, A-D1-4) demotes a window page's live installs; row 79 (`SYS_SHAREDFRAME_DMA_BIND`, A-D1-3) binds a window into a DMA domain; 2 MiB-backed windows landed at A-D1-2 as `SHAREDFRAME_MAP_HUGE` on row 82's `map_flags` (the D-1 first slice); 1 GiB-backed windows landed at A-D1-5 as `SHAREDFRAME_MAP_1G` on the same arg (the A-D1-2 named out-of-scope item — mutually exclusive with bit 3, and the row-81 `len_pages` bound lifted 1024 → 524288 so a leaf can sit at an interior window position); UC/IoMem-backed pages landed at A-D1-7 — a UC-covered extent installs through a live frame-registry object with the MMIO cache attribute (PWT|PCD, or PAT under `FRAME_MAP_WC`). The D-1 residual narrows to nested/shadow sharing and rights widening, which remain deferred. Reserved syscall numbers 67–69, 84+ and error codes `MAX-19+`. `SYS_TCB_MIGRATE`/`SYS_SET_AFFINITY`/`SYS_POLICY_INJECT` semantics are stable-surface but their scheduling effect is hardware-bound for full verification (I.3B) |

### Recorded dispositions (Phase 22.4e)

- **F-22-1 — formal deferral:** ADR-0010 register-only replies stand
  (`SYS_REPLY_RECV` extra reply words remain rejected; the receive
  direction's copyout is via `R14`). A multi-word reply channel would
  be an ABI amendment — deferred pending an ADR; no free register
  exists for a reply extra-words pointer without repurposing a
  reserved one.
- **F-22-2 — closed (removed):** the IPC "receive window" inputs are
  reserved — ignored (pass 0); see §3.6 item 3. The Provisional table
  no longer lists them — the semantic is deleted, not pending.
- **F-22-8 — closed (documented):** `SYS_REPLY_RECV` delivery to a
  non-CALL reply target interprets the target's saved RSI as its
  `RecvOutput` pointer — confirmed as the ratified semantic (§3.6
  item 13); no code change.
- **F-22-9 — deferred to R0.8:** many syscalls lack `libveridian`
  wrappers; wrapper coverage is completed where the consuming phase
  (R0.8 driver domains, which also consume the DMA surface) exercises
  it. Not a contract defect — the contract is normative regardless of
  wrapper coverage.

### Recorded amendments (Phase 23.3 — ADR-0011)

- **`SYS_DEVICE_CLAIM` = 70** allocated, device/broker block 70–79
  created (§3.7); `SYS_ERR_DEVICE_*` band `MAX-11..MAX-15` allocated
  (§2); `Authority` cap type 18 allocated (§4); ownership/singleton
  gates amended into rows 3, 7, 21, 22, 32, 36, 47, 50, 60.
- These rows are **contract-ahead-of-code**: no kernel, twin, wrapper,
  or `abi_gates` changes accompany them — implementation and pin
  updates land in Phase 24. Until then the amended rows describe the
  ratified target, not the running dispatcher.

### Recorded amendments (Phase 36 — A-36-1/A-36-2/A-36-3 + the bounded A-32-4 extension)

- **A-36-1 — `SYS_VCPU_KICK` = 76 allocated** (§3.7 — the async vCPU
  interrupt door; flag latch + resident `VCPU_KICK_IPI_VECTOR`=254 IPI +
  entry/fold consume). `VCPU_RUN_EXIT_KICK` = **16** appended to the
  `VCPU_RUN_EXIT_*` class table (additive after `UNKNOWN`=15). The kick
  IPI vector allocation (254 — 250 preemption, 251 TLB shootdown, 252
  pull-task, 253 `IRTE_ATTACH_VECTOR` host side, 255 APIC spurious) is
  kernel-internal, recorded here for allocation hygiene.
- **A-36-2 — `SYS_INTERRUPT_MSI_BIND` = 77 allocated** (§3.7 — the
  claim-authorized MSI/MSI-X bind door): lazy per-vector `Interrupt`
  singleton minted door-side into the caller's named slot against a
  claimed function's declared table entry (claim-time mint rejected —
  windows never carry per-vector caps, DQ-36-3(a)); the kernel owns the
  IRTE index band above the direct-mapped sid ceiling (`IrteBand`
  top-down free list, `SVT=ALL`/`SQ=FULL` bound to the real sid — a
  foreign index guesses at SID-verification fault) and the reserved IDT
  vector band `MSI_VECTOR_BASE`=152, `MSI_VECTOR_COUNT`=16 (above
  `IRQ_BASE`+`MAX_IRQ_LINE`, below the IPI cluster); authored IRTEs
  journal `IRTE authored … index … vector …` + IEC. The
  `SYS_ERR_MSI_*` band `MAX-16..18` allocated (§2). `SYS_IRQ_ACK`'s MSI
  branch = binding-slot re-arm, edge semantics (§7).
- **A-36-3 — INTx authored-config record (no row allocated):** platform
  inventory gains authored interrupt lines — MADT ISO records reach the
  verdict journal `Authored{gsi,trigger,polarity}` (ISO `Conforms` →
  ISA edge/high; ISO absent → PCI-INTx level/low; `dest`=0 — ISOs
  carry no destination field). The authored config rides the
  `Interrupt` cap's `object_ref` upper dword (`InterruptAuthored`:
  present/level/active-low/dest, preserved across `SYS_CNODE_MINT` —
  badge bits ≥32 discarded on Interrupt mints). `SYS_INTERRUPT_BIND` on
  an authored line programs the authored RTE shape
  (dest/trigger/polarity) instead of the fixed masked/physical/edge/high
  shape — masked-on-bind preserved.
- **Bounded A-32-4 extension — `SYS_DEVICE_CFG` MSI-X message-control
  write target (Phase 36.4 architect ruling, ratified at 36.7):** the
  write leg's permitted set extends from `{PCI_COMMAND @ 0x04,
  mask=0x0407}` to `{PCI_COMMAND @ 0x04, mask=0x0407} ∪ {the MSI-X
  message-control dword at the function's walked cap-`0x11` base,
  mask=`MSIX_MSG_CTRL_DOOR_MASK`=0xC000_0000}` — Enable (bit 15 →
  dword bit 31) + Function Mask (bit 14 → bit 30) only; off-target or
  off-mask values are the same typed refusal; the write is RMW through
  `pci::ecam` so cap id/next/table-size never see it; the same
  claim-authority owner gate covers all writes; every accepted write is
  journaled. **DQ-33-4's pt-shadow excision is lifted** — MSI (`0x05`)
  / MSI-X (`0x11`) are authored caps in the guest-visible chain
  (`MsiProgrammed` / `MsixMcForwarded` / `ReadOnly` write policy; the
  MSI-X table page is PASSTHROUGH per P36-R3). **Delivery floor,
  verbatim (T, TCG):** the arm reaches silicon state — `pt msi vblk
  msix arm mc=0x80000000 readback=0x80018411` through the
  claim+authority gate (`[SYSCALL] SYS_DEVICE_CFG: msix mc
  bdf=0000:00:03.0 off=0x98 enable=1 fmask=0`) — while delivery itself
  is never observed on TCG (`pt msi observed badges=0x0`, zero `pt msi
  inject` records): the committed floor is authored state + an armed
  function; the delivery leg is the named K leg on real silicon
  (`kernel/logs/r36-k/NOTES.md` 36-K2).

### Recorded amendments (Phase 38 — A-38-1)

- **A-38-1 — row 74 `SYS_GMEM_MAP_IOMEM` leaf-granule relaxation (no
  row allocated):** the claim may mint `IoMem` objects at
  `size_bits ∈ {12, 21, 30}` covering the maximal *admitted* aligned
  power-of-two chunks of a declared window (DQ-38-3(a) — 4 KiB PT /
  2 MiB PD-PS / 1 GiB PDPTE-PS granules; a misaligned or sub-granule
  tail degrades to the next admitted size honestly — a window of the
  e1000/vblk shape mints per-page exactly as before, P38-R3's floor).
  `SYS_GMEM_MAP_IOMEM` accepts `size_bits ∈ {12, 21, 30}` and installs
  the matching leaf level where *both* the object's phys base and the
  guest GPA are leaf-aligned; misaligned requests fail typed, never
  silently split. `SYS_GMEM_UNMAP` removes the covering leaf at any
  granularity (leaves are atomic); translate walks leaves at every
  level; the per-mapping tracker records leaf shape (`granule_bits`)
  and the mint budget re-expresses as a bound on chunk *mints*
  (`MAX_CLAIM_IOMEM_MINTS` = 192 — sized for the ptgpu program). The
  `SYS_RETYPE` `IoMem` gate admits the same {12,21,30} set. Owner-root
  + P32-R7 exclusivity (whole-extent overlap) + WRITE gates unchanged —
  the granule relaxes, never the authority. **DDENV v2** (a
  data-contract change, not a row — P38-R5): `DdenvMmio` occupancy is
  per-chunk — `cap_slot` names the window's first cap, `chunk_count`
  names the run length (never `len / 4096`); v1 readers refuse v2 on
  the version check. **ROM BAR (`0x30`)** joins the probe leg — the
  armed write holds the decode-enable bit CLEAR, originals restored
  verbatim, and a device carrying one authors an `MmioWindow` row like
  any memory BAR (`BarWindow`/`BarAbsent`/`BarUnsized` verdicts keyed
  at bar index 6). Rows 67–69 keep `SYS_ERR_DMA_UNSUPPORTED`
  (DQ-37-2(a)); row 72 stays `SYS_DEVICE_CFG`; rows 78–79 stay
  reserved. A-32-1's own block is never rewritten.

### Recorded dispositions (Phase 39.5)

- **F-22-1 — dispositioned, stays a formal deferral, named at its owner:**
  the register-only-replies deferral (ADR-0010, the Phase-22.4e
  record above) stands verbatim — `SYS_REPLY_RECV` extra reply words
  remain rejected; a multi-word reply channel remains an ABI amendment
  deferred pending an ADR. The deferral is named at its owner: the ABI
  freeze's venue, **Phase 40.2's wire review** — the freeze rules on the
  deferral there. Phase 39 records the disposition only — P39-R5:
  **zero ABI rows, zero contract text**; no door signature, wire
  shape, or contract clause changed, and the provisional-row table
  (rows 67–69/72/78–79) stays verbatim.

### Recorded dispositions (Phase 40.2)

- **F-22-1 — closed, ratified-as-is at the ABI freeze** (DQ-40-2(a)):
  the Phase-22.4e deferral's verdict is discharged at its named owner.
  ADR-0010 register-only replies are the frozen wire verbatim —
  `SYS_REPLY_RECV` replies carry word0 + label + ≤3 caps
  (RAX/RDX/R9/R12); R10=0 on request, extra reply words remain rejected
  fail-closed on both sides; the receive direction's copyout stays via
  R14. The 12.5 record stands: no free register exists for a reply
  extra-words pointer (RCX/R11 clobbered at entry; R13/R14/R15
  consumed; R8 is the receive-side window) — the freeze repurposes no
  reserved register. A future multi-word reply channel enters only
  through the amendment gate as a new ABI surface; no door opened here.
  The freeze statement is `docs/ring0/ABI-FREEZE-1.0.md` §9.
- **The wire freeze executed** (DQ-40-9/10): the served set is frozen
  verbatim in `docs/ring0/ABI-FREEZE-1.0.md` — 74 implemented rows
  (0–66, 70, 71, 73–77); reserved-typed 67–69 frozen as the
  `SYS_ERR_DMA_UNSUPPORTED` refusal; reserved-unknown 72/78/79 frozen
  as `u64::MAX` (later re-typed to `SYS_ERR_DMA_UNSUPPORTED` by the
  a-shared-corr corrective, F-SHARED-1-2 — recorded as an ABI-FREEZE
  §13 amendment row; §3.7 rows above carry the post-fix surface);
  A-30-1/A-37-1 named-not-consumed in their slots.
  Zero ABI rows allocated or consumed; zero contract text rewritten in
  place — the corrections above are the census-flagged doc-drift
  reconciliations (§2 error-band bound, §3.5 tail, §3.2 dual-gate,
  §9 feature list), not new contract.

### Recorded dispositions (Phase 40.6)

- **The amendment rule below is now mechanically enforced** (Phase
  40.4): `tools/freeze_manifest.py` re-derives the frozen surface into
  the committed `conformance/abi-freeze-1.0.manifest.txt` and
  `tools/check-abi-freeze.sh` fails any signature, discriminant, or
  wire-const drift that carries no amendment marker — a new row in the
  freeze artifact's §13 Amendment record or a new
  `docs/ring0/decisions/` file; `.github/workflows/abi-freeze.yml`
  runs it in CI. The freeze is effective from the architect's
  Phase-40.5 sign-off (`31dd2a84` — **R0.12 CLOSED** at the merge
  tip). This disposition records enforcement only: **zero rows, zero
  contract text changed** — the surface the rule guards stays verbatim
  in `docs/ring0/ABI-FREEZE-1.0.md`, and the doc-drift flag (a real
  `SYSCALL_TABLE.md` file was never present — the served surface is
  this contract plus the dispatch table) stands as the 40.1 audit's
  G1 record.

### Recorded dispositions (IPC Fase 0 — formal wait-state model)

- **The IPC wait lifecycle is now normatively named** (Fase 0 of the
  IPC evolution program, ADR `docs/adr/IPC-FASE0.md`): every blocking
  wait through `SYS_SEND`/`SYS_RECV`/`SYS_CALL`/`SYS_REPLY_RECV`
  (endpoint queues) and `SYS_WAIT` (notification queue) traverses the
  state machine `Queued -> Popped -> Validated -> Deposited ->
  Pending -> Delivered`, with the typed terminal resolutions
  `Cancelled` (`SYS_TCB_SUSPEND` mid-wait → `SYS_ERR_IPC_CANCELLED`),
  `Destroyed` (object drain → `SYS_ERR_OBJECT_DESTROYED`), and
  `TimedOut` (R15 deadline → `SYS_ERR_IPC_TIMEOUT`). This is a naming
  of existing mechanics — **zero wire change**: no syscall number,
  register, error code, structure, or door semantic is added, removed,
  or altered.
- **The six standing invariants are contract-level statements**, now
  checked mechanically over every reachable interleaving of the reduced
  model (3 TCB slots with generation recycling, 2 endpoints,
  1 notification — `kernel/tests/ipc-model/`, mirrored by directed
  tests on the production queue code):
  1. no capability is ever deposited without the corresponding
     committed message (deposit runs only inside the
     `CAP_SPACE -> THREADS[peer]` commit hold);
  2. no recycled TCB slot ever receives a stale delivery (the
     `(index, generation)` pair captured at pop is re-validated inside
     the commit hold);
  3. no waiter is ever present in two wait queues (a single intrusive
     link pair plus a single `blocked_on` binding);
  4. a cancellation never affects a later wait instance (`ipc_block_seq`
     is per wait instance; deferred purges key on `(blocked_on, seq)`);
  5. object destruction wakes every linked waiter exactly once
     (drain-by-node);
  6. a timeout never leaves deposited capabilities without the commit
     contract (`!ipc_timed_out` is re-validated inside the commit hold;
     the timeout resume consumes-and-clears pending state).
- **Each subsequent IPC phase must update the model** in the same
  change as its wire surface (new states/errors enter the machine, new
  interleavings enter the harness) before landing — the Phase-1
  window-failure invariant ("a failed receive window alters neither the
  receiver's queue nor the receiver's CSpace") is already recorded as
  the program's next addition.

### Recorded dispositions (IPC Fase 1 — per-TCB IPC buffer + explicit receive window)

**Normative under ADR `docs/adr/IPC-FASE1.md`** — decision A
(`SYS_ERR_IPC_NO_RECV_SLOTS`) with the seven binding rules recorded
there. Zero change to the wait-state machine's *state set*: the new
mechanics are a pre-pop consult plus a window-scoped deposit, exercised
inside the existing `Queued → … → Delivered` cycle.

- **`SYS_TCB_SET_IPC_BUFFER` (row 87).** `RDI=tcb_cptr` (Tcb+WRITE,
  bound to a live thread, caller/target isolation per the standing TCB
  doors), `RSI=frame_cptr` (a `Frame` cap with `READ|WRITE`, `0`
  unbinds), `RDX=user_vaddr` (recorded, never dereferenced — the
  kernel's only access path is the frame's `phys_base` through the
  direct map). The bound object carries `FrameObject.ipc_buffer_ref_
  count`: the frame is unfreeable while bound — `SYS_TCB_DELETE` /
  thread teardown releases the binding. Binding while the target sits
  in a blocking IPC wait refuses (`u64::MAX`).
- **`IpcBufferAbi`** (`shared/src/syscall_abi.rs`, `#[repr(C)]`,
  512 bytes): `send_words[7]` + `send_cptrs[3]` (send envelope;
  counts stay in R10/R9), `recv_dest_cnode` / `recv_first_slot` /
  `recv_slot_count` (receive window, `slot_count ≤ IPC_MAX_EXTRA_CAPS`),
  and the output block `out_sender_tid`, `out_badge`, `out_label`,
  `out_length`, `out_words[8]`, `out_extra_caps_count`,
  `out_cap_slots[3]` (the `RecvOutput` shape via phys).
- **A bound receiver's window is checked before the rendezvous pop**,
  inside the same `CAP_SPACE` hold the delivery commit takes: a head
  receiver whose window cannot hold the sender's caps stays queued and
  the sender gets `SYS_ERR_IPC_NO_RECV_SLOTS` — never a pop+requeue
  (FIFO and `ipc_block_seq` untouched), never receiver-skipping, and
  on `SYS_CALL` the client never enters the reply wait. A receiver
  *arriving* at queued senders whose caps overflow its declared window
  dequeues each such sender woken with `SYS_ERR_IPC_NO_RECV_SLOTS` and
  proceeds to the next — `RECV` itself never fails over a sender.
  Nothing is lost: the sender keeps its caps, no partial state exists.
- **The deposit commits through the window**: cap `i` lands at
  `recv_dest_cnode[recv_first_slot + i]` — the cptr resolves in the
  receiver's root to a live insert-writable CNode and every slot is
  empty at commit (the `SYS_CNODE_COPY` destination discipline
  verbatim). `cap_slots` report the window-relative indices the
  receiver declared. Receivers without a bound buffer keep the legacy
  path verbatim (free-slot scan from 16, `R14` copyout, the COPYOUT
  mitigation below).
- **`SYS_ERR_IPC_COPYOUT` mitigation (old-ABI receivers):** on copyout
  failure the woken thread's frame additionally carries `RDX=label`,
  `RDI=badge`, `R9=extra_caps_count`, `R12=first_slot` — enough for the
  receiver to revoke/clean the deposited caps.
- **Model obligation (Fase-0 rule):** invariant I7 — *a window failure
  alters neither the receiver's queue nor the receiver's CSpace* — is
  now mechanical over the reduced model's reachable interleavings, with
  the directed "receiver timeout racing the window check" interleaving
  pinned in the host harness.

### Recorded amendments (exp-irq — A-EXP-IRQ-1)

- **A-EXP-IRQ-1 — `SYS_IRQ_CONTROL` = 88 allocated** (§3.8 — the
  IRQ-authority mint+bind door for IOAPIC lines): the `IrqHandler`
  object type is the existing `Interrupt` discriminant (9) — no new
  `CapType` slot consumed. RDI names the authority (an Interrupt cap
  with GRANT whose encoded range covers the line — bootstrap global
  `IRQs 0..255`, a minted sub-range, or a claim-minted singleton); the
  minted per-line singleton `Interrupt` cap (`READ|GRANT`, CDT child of
  the control edge, authored INTx record propagated) lands at R9's
  `out_slot`; the binding installs masked and `SYS_IRQ_ACK` re-arms.
  Servable vectors **33..=151** (IOAPIC lines 1..=119): exceptions <32,
  the LAPIC timer vector 32 (line 0), the MSI band 152..=167, unrouted
  vectors 168..=249, the kernel IPI cluster 250..=254, and spurious 255
  all refuse `SYS_ERR_IRQ_VECTOR`. Badge stamps at bind — the ISR ORs
  only the recorded badge. The `SYS_ERR_IRQ_*` band `MAX-21..24`
  allocated (§2). IDT coverage extended: stubs now wire vectors
  48..=151 so every bound line dispatches instead of landing in
  `unhandled_interrupt`. Renumbered `87` → `88` / `MAX-20..23` →
  `MAX-21..24` at the corr-exp-irq re-merge — row 87 was
  IPC-FASE1's `SYS_TCB_SET_IPC_BUFFER`; the door's wire contract is
  unchanged (same register map, same success/refusal shapes).
### Recorded dispositions (IPC Fase 2 — non-blocking doors `SYS_NBSEND`/`SYS_NBRECV`)
**Normative under ADR `docs/adr/IPC-FASE2.md`.** Two additive rows out
of the previously unallocated space — row **88** is armed by
`SYS_IRQ_CONTROL` (A-EXP-IRQ-1) at the merged tip; rows 89/90 adjoin it /* Re-aim (corr-ipc-fase2): the reservation landed */.
- **`SYS_NBSEND` (row 89)** — the `SYS_SEND` register map verbatim
  (RDI=ep Endpoint+WRITE, RSI=word0, RDX=label, R10/R8/R9/R12 envelope,
  bound-buffer semantics identical — a buffered sender's words/caps
  ride `send_words`/`send_cptrs` exactly as on `SYS_SEND`), **R15
  unused**: the row itself is the zero-timeout, so no magic values are
  interpreted. A deliverable head receiver gets the identical
  rendezvous (same pop → revalidate → deposit/commit → unblock
  pipeline, same cap-transfer gates, same `SYS_ERR_IPC_NO_RECV_SLOTS`
  veto when the head receiver's window cannot hold the caps). With no
  deliverable peer the syscall returns `SYS_ERR_IPC_WOULD_BLOCK`
  (`MAX-25` /* Re-aim (corr-ipc-fase2): renumbered off the IRQ band */) and the caller is *never* queued, its TCB never stamped,
  no deadline armed — the caller's IPC state is byte-identical to a
  thread that never entered the door.
- **`SYS_NBRECV` (row 90)** — the `SYS_RECV` register map verbatim
  (RDI=ep Endpoint+READ, R14=out_ptr, buffered output identical),
  RDX/R15 unused. A buffered caller still runs the refused-sender
  sweep first — queued senders whose caps the caller's window cannot
  hold are evicted with `SYS_ERR_IPC_NO_RECV_SLOTS` exactly as on
  `SYS_RECV`. A surviving head sender delivers verbatim (CALL-sourced
  senders pair the reply link exactly like `SYS_RECV`). An empty send
  side returns `SYS_ERR_IPC_WOULD_BLOCK` — the caller never parks.
- **Error-code boundary (decision A-2):** `SYS_ERR_IPC_WOULD_BLOCK` is
  distinct from `SYS_ERR_IPC_TIMEOUT` — the timeout names a deadline
  that fired on a *blocked* wait; the would-block names a poll that
  found no peer and never blocked. `is_lapse_word` covers it
  (`LAPSE_BAND_FLOOR` re-pointed to `SYS_ERR_IPC_WOULD_BLOCK`,
  `MAX-25` /* Re-aim (corr-ipc-fase2) */).
- **Reply leg unchanged (Fase-2 §confirm):** the reply half of
  `SYS_CALL`/`SYS_REPLY_RECV` was already non-blocking — a reply to a
  dead or suspended client is discarded without affecting the server
  (the `reply_owed` take → revalidate → drop-on-fail leg). This phase
  *pins* that shape; it does not change it.
- **Model obligation (Fase-0 rule):** invariant I8 — *a non-blocking
  entry never leaves its caller blocked or queue-linked* — is now
  mechanical over the reduced model's interleavings (`Action::
  NbAttempt` + `Event::NbWouldBlock`), with directed pins in the host
  harness and the loom twin's atomicity leg.
### Recorded dispositions (IPC Fase 3 — symmetric reply `SYS_REPLY`)
**Normative under ADR `docs/adr/IPC-FASE3.md`.** One additive row —
91 is armed by `SYS_REPLY`; the reply envelope becomes the send
envelope verbatim and the reply leg stops minting rights down.
- **`SYS_REPLY` (row 91)** — the reply leg alone: `reply_owed` is
  the implicit target (no endpoint cptr read; `RDI`/`R14`/`R15`
  reserved — ignored). The register map is `SYS_SEND`'s minus the
  endpoint and the deadline: `RSI`=word0, `RDX`=label, `R10`=
  extra_words(0..7), `R8`=extra_ptr (unbuffered only — `send_words`
  when a buffer is bound), `R9`=reply_caps(0..3), `R12`=cptrs_ptr
  (unbuffered only — `send_cptrs` when buffered). `0` on a committed
  reply; `SYS_ERR_IPC_NO_RECV_SLOTS` on a client-window refusal
  (the binding is restored, Fase-1 rule 6 verbatim); `u64::MAX` on
  misuse (no debt, torn pairing, moved frame). A row-91 reply never
  blocks — same commitment shape as the REPLY_RECV reply half.
- **`SYS_REPLY_RECV` reply half upgraded** — `R10` is now
  extra_words(0..7) (ADR-0010's rejection is revoked; the POLICY
  block in `shared/src/syscall_abi.rs` is re-marked) and `R8` is the
  extra-words pointer for an unbuffered caller (F-22-2's reserved
  status ends for the reply leg). The client's output report is
  send-delivery-symmetric: `RAX`=word0, `RDX`=label, `RSI`=server
  tid, `RDI`=0 (no badge on a reply), `R8`≠0 iff extra words,
  `R9`/`R12` cap count/slot0, `R13`/`R14`=0 — `R10` is no longer
  echoed.
- **Rights preserved** — reply caps deposit **verbatim** (the
  `∩{WRITE}`/`{NONE}` reply-leg mint is removed); only the global
  gates still apply (GRANT per transferred cap, `Authority`
  non-transferable, device-resource caps only into the OwningRoot —
  that confinement stays kernel-side because it is an invariant of
  the ownership registry, not a transferable right; see the ADR's
  "porquê no kernel" section).
- **Single reply semantics** — §3.6 item 13 rewritten: the reply
  target is always `SYS_CALL`-framed; the RSI-as-out-ptr arm for
  non-CALL promoted targets is removed (dead by the CALL-only
  pairing gate).
- **Typed server-death wake** — `SYS_ERR_IPC_REPLY_LOST` (`MAX-26`):
  a `BlockedOnReply` client whose server dies, is suspended, or has
  its reply channel torn down (`SYS_TCB_DELETE`/`SYS_PROCESS_EXIT`/
  `SYS_TCB_SUSPEND`/`SYS_TCB_FAULT_REPLY`) wakes with this code —
  `reply_thread` consumed at arm time. `LAPSE_BAND_FLOOR` re-points
  to `MAX-26`; `is_lapse_word` covers it.
- **Fastpath bound (honest)** — the `SYS_REPLY_RECV` fastpath stays
  gated to `R10`=`R9`=`R15`=0 (word0+label replies only); a reply
  carrying extra words or caps resolves on the slowpath. Row 91 has
  no fastpath arm.
- **Model obligation (Fase-0 rule):** the reply-lost resolution is
  now mechanical over the reduced model's interleavings — the
  `flag_reply_lost` channel + `Event::ReplyLost` on `Suspend`/
  `Recycle` arms, consumed to `Erred` in the flag order; invariants
  I1–I8 all unweakened.
### Recorded dispositions (IPC Fase 5 — absolute deadline `sched_now_us`)

- **The clock is the scheduler's own.** `TelemetryData.sched_now_us`
  (AtomicU64, byte offset 72 of the 80-byte struct -- userland reads it
  RO at `0x7FFF_FF00_0048`; appended -- existing field offsets
  unchanged) publishes
  the BSP `CoreQueue.local_ticks` face: written by the single writer
  (logical cpu 0) at the single `local_ticks` mutation point, so the
  mirror is the BSP clock verbatim between ticks and monotonic by
  construction. It is literally the same clock every IPC wait already
  arms in (`TimerEvent.deadline`, `ipc_deadline`). A fully-idle BSP
  arms a 1 ms heartbeat (`IDLE_CLOCK_HEARTBEAT_US`) instead of masking
  the LAPIC so the face's lag stays bounded; non-BSP cores keep the
  mask. TSC was evaluated and rejected (CPUID 0x15/0x16 absent under
  the TCG profile, no retained frequency, no cross-core sync claim) —
  `docs/adr/IPC-FASE5.md` Decisão A.
- **R15 redefined, not flagged.** On SEND/RECV/CALL/REPLY_RECV the
  register is an absolute instant on `sched_now_us`: `0` = forever
  (unchanged sentinel), `deadline ≤ sched_now_us` = immediate
  `SYS_ERR_IPC_TIMEOUT` at arm time with no wait queued — the same
  typed value and consume path a mid-block lapse or a refused arm
  takes, no new error. `SYS_CALL`'s R15 binds the whole call — the
  reply leg's re-arm discounts elapsed time, so the per-leg budget
  restart (the retry-skew this phase kills) dies by construction.
- **Queue domain stays per-core.** `arm_ipc_timeout` converts
  `remaining = deadline − sched_now()` and arms at
  `local_ticks + remaining`; epochs across cores never compare, and
  rates are equal (shared `LAPIC_TICKS_10MS`). On the BSP the armed
  local deadline is the user's instant verbatim.
- **No regression pins.** `SYS_NBSEND`/`SYS_NBRECV` still never
  consult R15; `SYS_WAIT` still refuses R15≠0; the fastpath and
  reserved-arg gates are untouched. Every in-tree timeout call site
  derives the instant once at the door
  (`libveridian::ipc_deadline_after`), so the wire shape is the only
  thing that changed — `u64` in, µs out.
- **Model obligation (Fase-0 rule):** `Model.now` + `Action::Tick`,
  `Wait.deadline` (the armed instant), `TimerFire` gated on
  `deadline ≤ now`, a lapsed-at-bind leg that resolves with the
  timeout flag and no queue link, invariants I10/I11, and the
  retry-loop-skew interleaving the phase was named for — a shared
  absolute deadline bounds the retry chain while re-derived budgets
  double its span. Loom `now`/`deadline` twin + kani field.

### Recorded dispositions (IPC Fase 6 — priority-inheritance honesty + `CAP_SPACE` decision record)

Doc-heavy, code-light: no row, error, bit, feature, or semantic
changes — the phase aligns text with mechanics already committed
(`docs/adr/IPC-FASE6.md`).

- **PI delivery order is observable but best-effort.** Under feature
  `pi-inheritance-order` (non-default; implies `pi-inheritance`),
  delivery selection picks the live waiter with the highest
  `effective_priority`, FIFO among equals (C2-D5) — the queues stay
  FIFO-linked. The guarantee holds per successful scan only: the scan
  is a single `for _ in 0..MAX_THREADS` walk that `try_lock`s every
  node, and ONE contended node — even one the walk would itself skip
  (dying or foreign-bound) — aborts the whole selection. A failed
  scan delivers nothing: the blocking caller queues itself, the
  nonblocking doors take `SYS_ERR_IPC_WOULD_BLOCK`, fastpath leg 1
  returns 0 to the slowpath, and the REPLY_RECV chained leg's miss
  arm parks the server (`BlockedOnReceive` + `push_recv`) -- it does
  not fall back. A contended scan is indistinguishable from an empty
  queue at EVERY consult: the abort propagates as `None` into the
  same arm an empty queue takes, so already-queued live peers stay
  stranded while the caller parks. `push_send`/`push_recv` enqueue
  only -- neither drains the opposite queue -- so an endpoint can
  hold LIVE waiters on both queues at once, a state the FIFO path
  cannot produce. Nothing re-drives the stranded rendezvous:
  progress requires a new arrival on the endpoint or a parked
  waiter's own R15 deadline firing -- never a silent FIFO
  degrade. The
  `effective_priority` values compared are read per-node at different
  instants and recompute only on the closed D4 event set (bounded
  staleness, D8), and donation is priority-only — `SchedContext`
  stays the sole CPU-time authority (D6), so a donated-but-exhausted
  server still cannot run. In the default build delivery is the FIFO
  head as before.
- **"Head" reads as the delivery-selection candidate.** Everywhere
  the recorded text names the queue head for delivery purposes —
  "head receiver" in the `MAX-20` cells and the Fase-1/Fase-2
  dispositions, "head sender" in the Fase-2 legs — it names the FIFO
  head in the default build and the ordered pick under
  `pi-inheritance-order`. The Fase-1 veto rule is unchanged in shape:
  the selected candidate's window is consulted inside the delivery
  hold and a candidate whose window cannot hold the sender's caps
  stays queued while the sender takes `SYS_ERR_IPC_NO_RECV_SLOTS` —
  the veto never descends the queue hunting for a fit; ordered
  delivery may unlink a mid-queue receiver while the earlier
  receivers remain queued (no dequeue cascade).
- **No real-time guarantee exists anywhere in this contract.** A
  deadline (R15, absolute instant — IPC Fase 5) bounds the WAIT,
  never the wake order, delivery order, or service time; scheduling
  is priority-hint best-effort. The phase's audit found no sentence
  implying a hard bound — and none is added.
- **`CAP_SPACE` decomposition — the recorded decision NOT to do it.**
  `CAP_SPACE` is one global `spin::Mutex<CapabilitySpace>`: every
  capability operation and every IPC door's consult→pop→deposit→
  commit run under it (SYS_SEND takes it twice — the consult-pop
  hold, then the combined `CAP_SPACE -> THREADS[receiver]` commit
  hold). On SMP every cross-core IPC-with-caps serializes on this
  single mutex; accepted at `CORE_QUEUE_COUNT = 4` because the hold
  and the contender set are both bounded. Decomposition
  (per-CNode/per-endpoint locks or a read-side scheme) is GATED on
  the Fase-0 model first verifying a formal lock order for it — the
  model reproduces `CAP_SPACE -> THREADS[i]` verbatim and the
  Fase-0 rule covers lock topology, not only states. If MCS-style
  scheduling contexts (CPU-time authority as a separate object,
  beyond the per-TCB `SchedContext` of `sched/sc.rs`) are ever
  wanted, that is a separate ADR — named here, not written.
- **Model obligation (Fase-0 rule):** none — zero new states,
  actions, or invariants. The model's pop consult selects the first
  live waiter as the canonical representative of "a deliverable
  waiter"; selection order and priorities are deliberately
  unmodelled, and every invariant is stated over the wait lifecycle,
  not the selection index. The try_lock-abort outcome -- a caller
  parked while already-queued live peers stay stranded on the
  opposite queue -- is a production state the model likewise never
  enumerates; it is recorded as the unmodelled edge in `model.rs`'s
  `## Selection order` note and in the dispositions above. The
  assumption is now written in `kernel/tests/ipc-model`'s
  faithfulness map (IPC Fase 6).

### Amendment rule

New syscall numbers, new error codes, and new cap types are ABI
amendments requiring architect review (A-20-1 discipline) — never a
silent allocation. `abi_gates` enforces name-set parity between the ABI
twins, dense numbering, typed-error value equality, and the DMA
argument order.

---

*Normative source anchors: `kernel/src/syscall/mod.rs` (dispatch arms),
`kernel/src/syscall/helpers.rs`, `kernel/src/syscall/abi.rs`,
`shared/src/syscall_abi.rs`, `shared/src/slot_layout.rs`,
`kernel/src/cap/space.rs`, `kernel/src/cap/capability.rs`,
`kernel/src/ipc/notification.rs`, `kernel/src/ipc/endpoint.rs`,
`kernel/src/arch/x86_64/syscall.rs` (fastpath),
`kernel/src/arch/x86_64/interrupts.rs` (fault + IRQ delivery),
`kernel/tests/r01a-host/src/abi_gates.rs` (drift pins).*
