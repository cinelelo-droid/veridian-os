# VeridianOS ABI Freeze 1.0 — the wire freeze (Phase 40.2)

**Status:** RATIFIED-B — Phase 40.2, integration branch
`hoplite/parion-f1e092d0` (freeze point `dd71a12`).

**Authority:** `PLAN-PHASE40.md` row 40.2, rulings P40-R1..R8. This
document is the normative freeze statement for the R0.12 exit — "ABI
frozen with a CI guard; wire contracts versioned and frozen". The CI
guard itself lands in Phase 40.4; this text is the statement the guard
enforces.

**Basis:** the Phase 40.1 machine census
(`docs/audits/AUDIT-BRIEF-PHASE40-40.1.md` — dispatch-arm enumeration of
`kernel/src/syscall/mod.rs`, const-twin parity, served-set and
wire-shape inventories). Where this text and the census prose differ,
this text states the verified kernel truth (see §10 findings).

The normative contract for every row remains
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`; the freeze *pins* it — it does
not restate it. Per-row semantic references cite the contract section
that carries the row's normative text.

## 1. Scope and boundary (P40-R1)

**Frozen here:**

- The **syscall ABI** — rows 0–79 of the dispatch table: numbering,
  name, arg/register shape, return/out shape, error-code surface,
  capability-authority surface, and semantic contract (§3–§5).
- The **`shared/` wire structures** enumerated in §7 — their frozen
  versions and negotiated windows as recorded.

**Not frozen — contract-internal wires** (P40-R1): the D3 provider
protocol, the ASSIST door, the SPAWN door, CONSOLE, VB1, DDENV,
INVENTORY, G3, component-ABI and slot-layout constants version under
their own convention — the v2 precedent (additive minor inside a
negotiated window; a new window is a major amendment). §7 records each
wire's served set verbatim at freeze time; growth inside a pinned
window rides that wire's own amendment machinery, not this freeze's.

**Never contractual** (implementation-internal, observable but not
ABI): serial breadcrumb strings, log formats, dispatch-internal
ordering, `SyscallFrame` internals, and the behavior surface listed in
§6. Those are documented because they are *observable*; an amendment
does not have to re-litigate them.

## 2. The frozen set

- **75 implemented rows** — rows **0–66, 70–77**: every
  allocated row has a dispatch arm. Frozen with the arg/out/error/auth
  shape of §3–§4 verbatim. Ten more implemented rows exist outside
  the §3 table space — row **78** `SYS_SHAREDFRAME_PROTECT` (A-D1-4), row
  **79** `SYS_SHAREDFRAME_DMA_BIND` (A-D1-3), row
  **80** `SYS_TCB_EXIT_STATUS` (ADR-0013), rows
  **81–83** `SYS_SHAREDFRAME_{DERIVE,MAP,UNMAP}` (A-D1-1), row
  **84** `SYS_SHAREDFRAME_DMA_PROGRAM` (A-D1-8), row
  **85** `SYS_SHAREDFRAME_DMA_UNBIND` (A-D1-9), row
  **86** `SYS_SHAREDFRAME_DMA_WIDEN` (A-D1-12), and row
  **87** `SYS_IRQ_CONTROL` (A-EXP-IRQ-1) — each armed
  by its §13 amendment; their semantics live in the amendment records,
  not §3.
- **3 reserved-typed rows** — rows **67–69**: the
  reserved alternation arms return `SYS_ERR_DMA_UNSUPPORTED`
  (`u64::MAX-6`). Frozen *as a refusal shape*: the typed refusal is the
  contract for these numbers. (Amended at a-shared-corr — rows
  72/78/79 joined the typed refusal arm; re-aimed at a-30-1 — row 72
  is served; re-aimed at A-D1-3 — row 79 is served; re-aimed at
  A-D1-4 — row 78 is served, §13.)
- **0 reserved-unknown rows.** The `_` arm returning `u64::MAX` serves
  only numbers outside the declared set (≥88 and any
  undeclared number; rows 78–87 were served-armed by A-D1-4,
  A-D1-3, ADR-0013, A-D1-1, A-D1-8, A-D1-9, A-D1-12 and
  A-EXP-IRQ-1, §13).
- **1 named-not-consumed slot** — recorded in its slot, not
  allocated: **A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67** (name parked per
  DQ-37-2(a); `notification` field `None` everywhere). A parked name
  is a reservation marker, never a claim on the row — allocation
  still requires the amendment (§8). (A-30-1 `SYS_VCPU_SREGS` @72 was
  consumed at a-30-1, §13.)
- **0 dead rows.** Implemented-but-unserved rows are frozen honestly
  (§10).

Const twin: **97 `pub const SYS_*` names over 88 rows** — the
`SYS_DEVICE_RESERVED_*` aliases dual-name rows 71–79 beside their
served names (row 79's alias names `SYS_SHAREDFRAME_DMA_BIND`'s
row; deliberate allocation history — `abi_gates` asserts twin
parity).
**88 dispatch arm-pattern members** in the frozen `match` (amended at
a-shared-corr — the 72/78/79 reserved-door alternation arm; at
A-D1-1 — the three SharedFrame door arms; at A-D1-3 — the
`SYS_SHAREDFRAME_DMA_BIND` arm adjoined; at A-D1-4 — the
`SYS_SHAREDFRAME_PROTECT` arm adjoined and the now-empty 78|79
alternation arm removed outright; at A-D1-8 — the
`SYS_SHAREDFRAME_DMA_PROGRAM` arm adjoined; at A-D1-9 — the
`SYS_SHAREDFRAME_DMA_UNBIND` arm adjoined; at A-D1-12 — the
`SYS_SHAREDFRAME_DMA_WIDEN` arm adjoined; at A-EXP-IRQ-1 — the
`SYS_IRQ_CONTROL` arm adjoined, §13).
**88 dispatch arm-pattern members** in the frozen `match` (amended at
a-shared-corr — the reserved-door alternation arm; at A-D1-1 — the
three SharedFrame door arms; at a-30-1 — the `SYS_VCPU_SREGS` arm
adjoined and the alternation re-aimed; at A-D1-4 — the
`SYS_SHAREDFRAME_PROTECT` arm adjoined and the alternation re-aimed
again; at A-D1-8 — the `SYS_SHAREDFRAME_DMA_PROGRAM` arm adjoined;
at A-D1-9 — the
`SYS_SHAREDFRAME_DMA_UNBIND` arm adjoined; at A-D1-12 — the
`SYS_SHAREDFRAME_DMA_WIDEN` arm adjoined; at A-EXP-IRQ-1 — the
`SYS_IRQ_CONTROL` arm adjoined, §13).

Lineage of the twin census (recorded cells, §13): at the a-30-1
boundary — **87 `pub const SYS_*` names over 80 rows** /
**81 dispatch arm-pattern members** (row 72 armed,
`SYS_DEVICE_RESERVED_72` alias kept); at the A-D1-1 boundary —
**89 `pub const SYS_*` names over 83 rows** /
**84 dispatch arm-pattern members** (rows 80–83 armed); at the A-D1-8
boundary — **94 `pub const SYS_*` names over 85 rows** /
**85 dispatch arm-pattern members** (row 84 armed, past the SharedFrame
block); at the A-D1-11 boundary — unchanged (row 84's program coverage
widened to the bound device-set; the census figures carry verbatim);
at the A-D1-9 boundary —
**95 `pub const SYS_*` names over 86 rows** /
**86 dispatch arm-pattern members** (row 85 armed, past row 84's
program door); at the A-D1-12 boundary —
**96 `pub const SYS_*` names over 87 rows** /
**87 dispatch arm-pattern members** (row 86 armed, past row 85's
unbind door); at the A-EXP-IRQ-1 boundary —
**97 `pub const SYS_*` names over 88 rows** /
**88 dispatch arm-pattern members** (row 87 armed, past row 86's
widen door — `SYS_IRQ_CONTROL` adjoined, the four `SYS_ERR_IRQ_*`
band consts on both twins); the current set above —
each amended census replaces its predecessor.

## 3. Per-row freeze table

An amendment touching a row must state, against every frozen field:
**arg/register shape**, **error-code surface**,
**cap-authority surface**, **semantic contract**. Frozen
abbreviations: `MAX` =
`u64::MAX`; `MAX-n` = the typed code; `0` = success zero. R11 is never
an argument — the CPU stores the RFLAGS image there at `syscall`
entry; `SyscallFrame` carries no R11 field.

### 3.1 Core (0–39) — contract §3.1

| # | Name | Args (in) | Out | Errors | Authority | Semantics |
|---|---|---|---|---|---|---|
| 0 | `SYS_YIELD` | — | 0 | — | none | §3.1 |
| 1 | `SYS_SEND` | RDI=ep, RSI=word0, RDX=label, R10=extra_words(0..7), R8=extra_ptr, R9=extra_caps(0..3), R12=cptrs_ptr, R15=timeout | 0 delivered; block → 0 or wake error | MAX; MAX-1/MAX-10 on wake; MAX-2 post-commit copyout | Endpoint+WRITE; GRANT per transferred cap; R0.8 §1.4 ownership gate; Authority never transfers | §3.1 + §1 |
| 2 | `SYS_RECV` | RDI=ep, RDX=**reserved–ignored**, R14=out_ptr, R15=timeout | word0 + `RecvOutput` copyout→R14 (sender_tid/label/length/badge/words/extra_caps_count/cap_slots) | MAX; MAX-1/MAX-2/MAX-10 | Endpoint+READ | §3.1 + §3.6.1 |
| 3 | `SYS_RETYPE` | RDI=ut, RSI=dest_slot(root-CNode index), RDX=obj_type, R10=size_bits, R8=count | 0 | MAX | Untyped+WRITE; slot empty; §7 type gates; R0.8 §1.3 ownership gate | §3.1 + §3.6.12 |
| 4 | `SYS_PRINT` | RDI=str_ptr, RSI=len≤4096 | 0 | MAX | none | §3.1 |
| 5 | `SYS_THREAD_ID` | — | caller tid | — | none | §3.1 |
| 6 | `SYS_THREAD_ARG0` | — | caller arg0 | — | none | §3.1 |
| 7 | `SYS_CNODE_COPY` | RDI=src, RSI=dest_cnode, RDX=dest_slot | 0 | MAX | src non-Null+GRANT; dest CNode+WRITE; slot empty; ownership gate; Authority non-delegable | §3.1 |
| 8 | `SYS_FRAME_MAP` | RDI=frame, RSI=vaddr, RDX=flags | 0 | MAX | Frame+READ (+WRITE/EXECUTE per flags); cross-root REVOKE; W^X | §3.1 |
| 9 | `SYS_FRAME_UNMAP` | RDI=frame | unmapped vaddr | MAX | Frame+WRITE; non-owner unmaps own mappings only w/ REVOKE | §3.1 |
| 10 | `SYS_FRAME_PROTECT` | RDI=frame, RSI=new_flags | 0 | MAX | Frame+READ (+WRITE/EXECUTE per flags); REVOKE for non-owner | §3.1 |
| 11 | `SYS_CSPACE_ROOT_RADIX` | — | radix bits (12) | — | none | §3.1 |
| 12 | `SYS_TCB_BIND_CURRENT` | RDI=tcb | 0 | MAX | Tcb+WRITE; rebind needs REVOKE | §3.1 |
| 13 | `SYS_TCB_SET_PRIORITY` | RDI=tcb, RSI=priority(0..255) | 0 | MAX | Tcb+WRITE, bound, isolation | §3.1 |
| 14 | `SYS_TCB_BIND_THREAD` | RDI=tcb, RSI=target_tid | 0 | MAX | Tcb+WRITE; target live; isolation; REVOKE for rebind | §3.1 |
| 15 | `SYS_TCB_SUSPEND` | RDI=tcb | 0 | MAX | Tcb+WRITE, bound, isolation; cancels in-flight IPC | §3.1 |
| 16 | `SYS_TCB_RESUME` | RDI=tcb | 0 | MAX | Tcb+WRITE, bound, isolation | §3.1 |
| 17 | `SYS_TCB_CONFIGURE` | RDI=tcb, RSI=entry, RDX=stack_top(0=auto), R10=vspace_root(0=keep), R8=cspace_cptr(0=keep), R9=initial_rdi(0=none) | provisioned stack top or 0 | MAX | Tcb+WRITE, bound, isolation; R8 cap CNode+READ; entry nonzero user-canonical; stack 16-byte aligned | §3.1 |
| 18 | `SYS_TCB_START` | RDI=tcb | 0 | MAX | Tcb+WRITE, bound, isolation | §3.1 |
| 19 | `SYS_TCB_CREATE` | RDI=tcb(unbound), RSI=arg0, RDX=0 | new tid | MAX | Tcb+WRITE; inherits caller CSpace+VSpace+priority | §3.1 |
| 20 | `SYS_TCB_DELETE` | RDI=tcb | 0 | MAX | Tcb+WRITE, bound, isolation; unbinds after delete | §3.1 |
| 21 | `SYS_CNODE_MINT` | RDI=src, RSI=dest_cnode, RDX=dest_slot, R10=new_rights, R8=badge | 0 | MAX | src non-Null+GRANT; dest CNode+WRITE; rights masked by source; badge §7; ownership gate | §3.1 |
| 22 | `SYS_CNODE_MOVE` | RDI=src, RSI=dest_cnode, RDX=dest_slot | 0 | MAX | src non-Null+GRANT; dest CNode+WRITE; source cleared; ownership gate | §3.1 |
| 23 | `SYS_CNODE_REVOKE` | RDI=tgt | 0 or MAX-9 | MAX; MAX-9 informational | any valid cptr in caller root; CDT subtree invalidated; reclaim best-effort | §3.1 |
| 24 | `SYS_SIGNAL` | RDI=notif, RSI=bits | 0 | MAX | Notification+WRITE | §3.1 |
| 25 | `SYS_WAIT` | RDI=notif | pending word (consume-and-clear); blocks if zero; **no timeout** | MAX | Notification+READ | §3.1 + §7 |
| 26 | `SYS_TCB_SET_FAULT_HANDLER` | RDI=tcb, RSI=ep | 0 | MAX | Tcb+WRITE, bound, isolation; Endpoint+WRITE; generation-exact revalidate | §3.1 |
| 27 | `SYS_TCB_FAULT_REPLY` | RDI=tcb, RSI=action, RDX/R10/R8/R9/R12 per action | 0 | MAX | Tcb+WRITE, bound, isolation | §3.1 + §6 + §3.6.6 |
| 28 | `SYS_TCB_FAULT_GET_SNAPSHOT` | RDI=tcb, RSI=out_ptr `FaultSnapshotAbi`, RDX/R10/R8/R9/R12=0 | 0 | MAX | Tcb+READ, bound, isolation | §3.1 + §3.6.5 |
| 29 | `SYS_VSPACE_CREATE` | — | new PML4 phys addr | MAX | none (registered to caller root) | §3.1 |
| 30 | `SYS_VSPACE_MAP_FRAME` | RDI=frame, RSI=vspace_phys(0=self), RDX=vaddr, R10=flags | 0 | MAX | Frame or IoMem+WRITE; RAM→Frame, non-RAM→IoMem; cross-root REVOKE; vspace caller/owned/TCB-authorized; W^X | §3.1 + §4 |
| 31 | `SYS_IOPORT_ENABLE` | RDI=tcb, RSI=ioport | 0 | MAX | Tcb+WRITE+isolation; IoPort+READ; ≤4 ranges, idempotent | §3.1 |
| 32 | `SYS_INTERRUPT_BIND` | RDI=interrupt, RSI=notif, RDX=badge | 0 | MAX | Interrupt+READ; Notification+WRITE; singleton IRQ only; registry ≤16 | §3.1 + §5 |
| 33 | `SYS_CALL` | SEND regs + R14=out_ptr, R15=timeout, R13=**reserved–ignored** | reply word0; RDX=reply label, R9=cap count, R12=cap slot0; server wake: RDI=badge, RSI=sender_tid, RDX=label, R8≠0 iff extra words, R9/R12 cap surface | MAX; MAX-1/MAX-2/MAX-10 | Endpoint+WRITE; GRANT per cap; ownership gate | §3.1 + §3.6.3/4 |
| 34 | `SYS_REPLY_RECV` | RDI=ep, RSI=reply word0, RDX=reply label, R10=0 (extra reply words rejected — ADR-0010), R8=**reserved–ignored**, R9=reply_caps, R12=cptrs_ptr, R14=out_ptr, R15=timeout | next client word0; wake: RDI=badge, RSI=sender_tid, RDX=label, R8 flag, R9 cap count, R12 slot0; copyout→R14 | MAX; MAX-1/MAX-2/MAX-10 | Endpoint+READ; GRANT per reply cap; ownership gate; non-CALL-target RSI copyout per §3.6.13 | §3.1 + §3.6.13 |
| 35 | `SYS_POLICY_INJECT` | RDI=policy, RSI=`PolicyRules` ptr, RDX=tcb | 0 | MAX | Policy+WRITE; Tcb+WRITE, bound, isolation; `target_tid`==cap-bound tid; new_period≠0; budget≤period | §3.1 + §13 d-CG-1 |
| 36 | `SYS_IRQ_ACK` | RDI=interrupt | 0 | MAX | Interrupt+READ; unmasks bound IRQ; singleton rule | §3.1 + §7 |
| 37 | `SYS_TCB_MIGRATE` | RDI=policy, RSI=target_tid, RDX=target_cpu, R10=tcb | 0 | MAX | Policy+WRITE; Tcb+WRITE, bound, isolation; `target_tid`==cap-bound tid; target_cpu online | §3.1 + §13 d-CG-1 |
| 38 | `SYS_SET_AFFINITY` | RDI=tcb, RSI=cpu_mask | 0 | MAX | Tcb+WRITE, bound, isolation | §3.1 |
| 39 | `SYS_VSPACE_MAP_ANON` | RDI=vaddr, RSI=size, RDX=flags | 0 | MAX | feature `vspace-map-anon` only, else MAX; aligned ≤ `USER_CANONICAL_TOP`; W^X | §3.1 — **implemented-unserved** (§10) |

### 3.2 VirtIO block (40–48) — contract §3.2

Gate: `virtio`; absent → all 9 rows return MAX. Row 48's arm
additionally requires `pci-program` (dual gate — under
`virtio`-without-`pci-program` row 48 returns MAX while 40–44 return
the 0 no-op; §5 pins the full matrix).

| # | Name | Args (in) | Out | Errors | Authority | Semantics |
|---|---|---|---|---|---|---|
| 40 | `SYS_VIRTIO_SETUP_QUEUE` | RDI=dev, RSI=queue_idx(u16), RDX=queue_size(u16), R10=desc_iova, R8=avail_iova, R9=used_iova | queue_notify_off(u16) | MAX | VirtioDevice+WRITE, device active | §3.2 |
| 41 | `SYS_VIRTIO_NOTIFY` | RDI=dev, RSI=queue_idx | 0 | MAX | VirtioDevice+WRITE, active | §3.2 |
| 42 | `SYS_VIRTIO_READ_ISR` | RDI=dev | ISR byte; 0 when no ISR cfg | MAX | VirtioDevice+READ, active | §3.2 |
| 43 | `SYS_VIRTIO_GET_STATUS` | RDI=dev | device status byte | MAX | VirtioDevice+READ, active | §3.2 |
| 44 | `SYS_VIRTIO_SET_STATUS` | RDI=dev, RSI=status(u8) | 0 | MAX | VirtioDevice+WRITE; DRIVER_OK write runs negotiation + FEATURES_OK | §3.2 |
| 45 | `SYS_VIRTIO_DMA_MAP` | RDI=dev, RSI=vaddr, RDX=len, R10=perms | 0 | MAX | VirtioDevice+WRITE; device-window authorize; aligned nonzero len; contiguous backing | §3.2 — real impl `iommu-program`-gated |
| 46 | `SYS_VIRTIO_DMA_UNMAP` | RDI=dev, RSI=iova, RDX=len | 0 | MAX | VirtioDevice+WRITE | §3.2 — real unmap `iommu-program`-gated; **implemented-unserved** (§10) |
| 47 | `SYS_VIRTIO_BIND` | RDI=dest_cnode, RSI=slot, R10=device_handle | 0 | MAX | dest CNode+WRITE; mints VirtioDevice cap R\|W\|G\|V; claim-equivalent bind | §3.2 |
| 48 | `SYS_VIRTIO_ROUNDTRIP_RESULT` | RDI=dev, RSI=verdict, RDX=used_idx(unused), R10=FNV-1a checksum | 0 | MAX | VirtioDevice+WRITE; `all(virtio,pci-program)` arm; single-shot latch; kernel re-verifies before PASS | §3.2 + §6 |

### 3.3 Process exit (49) — contract §3.3

| 49 | `SYS_PROCESS_EXIT` | — | **never returns on success** | MAX on sibling-shared CSpace/VSpace Running, full pending-exit table, or retained TCB caps | none | §3.3 |

### 3.4 VM family (50–59) — contract §3.4

Typed `SYS_ERR_VM_*` (MAX-3/4/5) on all rows; MAX only for pre-mapping
plumbing failure. No VM destroy verb — teardown is cap lifecycle
(revoke the Vm cap). When no vCPU backend is built, rows return
`SYS_ERR_VM_UNSUPPORTED`-class verdicts — arm unconditional, verdict
runtime.

| # | Name | Args (in) | Out | Errors | Authority | Semantics |
|---|---|---|---|---|---|---|
| 50 | `SYS_VM_CREATE` | RDI=authority, RSI=dest_cnode, RDX=dest_slot, R10=backend_hint(0/1/2) | backend kind (`VM_BACKEND_*`) | MAX-3/4/5; MAX plumbing | Authority(18)+WRITE grant-class `VM_HOSTING` (kernel-minted via row 70, mint-once, non-delegable); dest CNode+WRITE; fail-closed | §3.4 |
| 51 | `SYS_VCPU_CREATE` | RDI=vm, RSI=dest_cnode, RDX=dest_slot | vcpu table index | MAX-3/4/5 | Vm+WRITE; dest CNode+WRITE | §3.4 |
| 52 | `SYS_VCPU_RUN` | RDI=vcpu | 0 + **RDX=exit kind, R8=payload0, R9=payload1** (`VCPU_RUN_EXIT_*`) | MAX-3/4/5 | Vcpu+WRITE; calling-thread run-latch; the only blocking VM call | §3.4 + §3.6.7 |
| 53 | `SYS_VCPU_PAUSE` | RDI=vcpu | 0 | MAX-3/4/5 | Vcpu+WRITE; cooperative | §3.4 |
| 54 | `SYS_GMEM_MAP` | RDI=gmem, RSI=frame, RDX=gpa, R10=perms | 0 | MAX-3/4/5 | GuestMemory+WRITE; Frame+WRITE | §3.4 |
| 55 | `SYS_GMEM_UNMAP` | RDI=gmem, RSI=gpa | 0 | MAX-3/4/5 | GuestMemory+WRITE | §3.4 |
| 56 | `SYS_VM_INJECT_INTERRUPT` | RDI=vm, RSI=vector(u8) | 0 | MAX-3/4/5 | Vm+WRITE | §3.4 |
| 57 | `SYS_VM_SET_MSR_INTERCEPT` | RDI=vm, RSI=msr(u32), RDX=flags(`MSR_INTERCEPT_*`) | 0 | MAX-3/4/5 | Vm+WRITE | §3.4 |
| 58 | `SYS_VM_SET_IO_INTERCEPT` | RDI=vm, RSI=port(u16), RDX=flags(`IO_INTERCEPT_*`) | 0 | MAX-3/4/5 | Vm+WRITE | §3.4 |
| 59 | `SYS_VM_DERIVE_GMEM` | RDI=vm, RSI=dest_cnode, RDX=dest_slot | 0 | MAX-3/4/5 | Vm+GRANT; dest CNode+WRITE; GuestMemory CDT-child of Vm | §3.4 |

### 3.5 DMA domain (60–66) — contract §3.5

Typed `SYS_ERR_DMA_*` on all rows; DmaDomain rights `R|W|G|V` (never
EXECUTE).

| # | Name | Args (in) | Out | Errors | Authority | Semantics |
|---|---|---|---|---|---|---|
| 60 | `SYS_DMA_DOMAIN_CREATE` | RDI=authority, RSI=dest_cnode, RDX=dest_slot | 1-based domain object id | MAX; MAX-6..8 | Authority(18)+WRITE `DEVICE_DMA`/`VM_HOSTING`, **or** Vm+WRITE; dest CNode+WRITE | §3.5 |
| 61 | `SYS_DMA_DOMAIN_QUIESCE` | RDI=domain | 0 | MAX; MAX-6..8 | DmaDomain+WRITE | §3.5 |
| 62 | `SYS_DMA_MAP` | RDI=domain, RSI=iova, **RDX=frame_cptr**, R10=len, R8=perms(u8) | 0 | MAX; MAX-6..8 | DmaDomain+WRITE; Frame rights cover DMA perms; alignment/no-overlap/len≤frame gates; **RSI=iova / RDX=frame order ratified, `abi_gates`-pinned** | §3.5 + §3.6.9 |
| 63 | `SYS_DMA_UNMAP` | RDI=domain, RSI=iova, RDX=len | 0 | MAX; MAX-6..8 | DmaDomain+WRITE | §3.5 |
| 64 | `SYS_DMA_ATTACH_DEVICE` | RDI=domain, R8=device | 0 | MAX; MAX-6..8 | DmaDomain+WRITE; device VirtioDevice+READ; non-test builds → MAX-6 | §3.5 + §3.6.10 |
| 65 | `SYS_DMA_DETACH_DEVICE` | RDI=domain, R8=device | 0 | MAX; MAX-6..8 | same as attach | §3.5 |
| 66 | `SYS_DMA_DOMAIN_GETFAULT` | RDI=domain | 0 + **RSI=reason, RDX=iova, R10=attachment id**; MAX when none | MAX | DmaDomain+READ | §3.5 + §3.6.8 |

### 3.6 Device/broker block (70–77) — contract §3.7

| # | Name | Args (in) | Out | Errors | Authority | Semantics |
|---|---|---|---|---|---|---|
| 70 | `SYS_DEVICE_CLAIM` | RDI=packed target (ns 63:56; reserved-zero 55:48; id 47:0), RSI=target CNode, RDX=base slot, R10=access, R8=anchor slot; **R9/R12–R15 must be 0 — fail-closed checked** (`SYS_ERR_CLAIM_INVALID`) | 0 + **RDX=claim_generation** | MAX-11..15; MAX | SystemManager root profile; all-or-nothing mint set; anchor-CDT release | §3.7 + §3.6.9a |
| 71 | `SYS_VCPU_REGS` (A-29-1) | RDI=vcpu, RSI=op(0..3), RDX=reg_id(0–18) in / value out (ops 0/3), R10=value in (ops 1/2) | 0 + **RDX=value** (ops 0/3) | MAX-3/4/5; MAX plumbing | Vcpu+WRITE; scalars only — no user pointer; parked non-dying vcpu; `VCPU_REG_END`=19 closed-extensible | §3.7 |
| 72 | `SYS_VCPU_SREGS` (A-30-1) | RDI=vcpu, RSI=op(0–1), RDX=sreg_id(19–58) in / value out (op 0), R10=value in (op 1) | 0 + **RDX=value** (op 0) | MAX-3/4/5; MAX plumbing | Vcpu+WRITE; scalars only — no user pointer; parked non-dying vcpu; `VCPU_SREG_*` block appended at `VCPU_REG_END` unrenumbered, `VCPU_SREG_END`=59 closed | §3.7 |
| 73 | `SYS_GMEM_MAP_RANGE` (A-30-2) | RDI=gmem, RSI=window CNode, RDX=gpa_base in / pages out, R10=perms, R8=page_count, R9=slot_base | 0 + **RDX=pages committed** | MAX-3/4/5; MAX plumbing | GuestMemory+WRITE; window CNode+WRITE; ≤1 interval/call; unwind on partial failure | §3.7 |
| 74 | `SYS_GMEM_MAP_IOMEM` (A-32-1 + A-38-1 text) | RDI=gmem, RSI=iomem, RDX=gpa(aligned), R10=perms(`GMAP_PERM_READ\|WRITE`; EXEC refused) | 0 | MAX-3/4/5 | GuestMemory+WRITE; IoMem+WRITE; CDT valid; `owner_cspace_root == caller root` (live claim generation); P32-R7 exclusivity — a second `GuestMemory` on the hpa → typed refusal | §3.7 + A-32-1/A-38-1 — one claim-minted IoMem object at its granule (`size_bits ∈ {12,21,30}`) installed UC (PWT\|PCD); `SYS_GMEM_UNMAP`(gpa) removes |
| 75 | `SYS_DEVICE_CFG` (A-32-4 + 36.4 bounded extension) | RDI=device, RSI=offset(<0x1000 dword-aligned), RDX=dir(0/1), R10=value | 0 + **RDX=dword** (dir 0) | MAX | VirtioDevice claim handle; write mask = COMMAND/STATUS pair (`0x0407`) or MSI-X msg-ctrl (`0xC000_0000`) only; ownership gate; journaled | §3.7 |
| 76 | `SYS_VCPU_KICK` (A-36-1) | RDI=vcpu | 0 | MAX-3/4/5; MAX plumbing | Vcpu+WRITE; latch + kick IPI 254 for resident; coalesce on re-kick; `VCPU_RUN_EXIT_KICK`=16 | §3.7 |
| 77 | `SYS_INTERRUPT_MSI_BIND` (A-36-2) | RDI=device, RSI=table index, RDX=notification(WRITE), R10=badge, R9=out_slot | 0 + **RDX=msg addr, R8=msg data** | MAX-16..18; MAX-15; MAX | VirtioDevice+WRITE owner-gated; Notification+WRITE; out_slot empty; singleton Interrupt cap mint; edge semantics | §3.7 + §7 |

## 4. Reserved and named rows

| # | Slot | Return | Frozen disposition |
|---|---|---|---|
| 67 | `SYS_DMA_RESERVED_67` — named for A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` | `SYS_ERR_DMA_UNSUPPORTED` (MAX-6) | keep-reserved verbatim; allocate only via A-37-1 |
| 68 | `SYS_DMA_RESERVED_68` | MAX-6 | keep-reserved verbatim |
| 69 | `SYS_DMA_RESERVED_69` | MAX-6 | keep-reserved verbatim |


## 5. Feature-conditional return matrix (pinned verbatim — F-40-1-4)

The fail-open degrade class is *frozen as shipped*, stated per row so
no reader infers fail-closed where the kernel is fail-open:

| Build profile | Rows | Frozen return |
|---|---|---|
| `virtio` absent | 40–48 | `u64::MAX` (arm absent) |
| `virtio` present, `pci-program` absent | 40, 41, 42, 43, 44 | **0 — success-shaped no-op** (only row 40's contract text documented this pre-freeze) |
| `virtio` present, `pci-program` absent | 48 | `u64::MAX` (arm gated `all(virtio, pci-program)`) |
| `iommu-program` absent | 45 | `u64::MAX` (stub fails closed) |
| `iommu-program` absent | 46 | 0 (unmap block skipped) |
| `iommu-program` absent | 64, 65 | `SYS_ERR_DMA_UNSUPPORTED` (MAX-6) via `UnsupportedBackend` fallback — real impl `all(not(test), iommu-program, virtio, r02b-i1-logical-topology)`; `#[cfg(test)]` path aside |
| `vspace-map-anon` absent | 39 | `u64::MAX` (cfg-paired arm) |
| no vCPU backend built | 50–59 | `SYS_ERR_VM_*` typed verdicts (runtime, arm unconditional) |

## 6. Documented behavior surface (observable, non-contractual)

Pinned as "what the kernel does" — amendments need not re-litigate:

- **Dispatch-prelude fault drain**: under `iommu-program`, rows 60–69 —
  including the *reserved* 67–69 — run `crate::iommu::drain_faults()`
  before dispatch (F-40-1-8). Side-channel-visible timing; harmless;
  frozen as observed.
- **Serial breadcrumbs**: `[SYSCALL]`/`[DMA]` error-path prints are
  observable but never contractual.
- **IRQ_ACK re-arm**: row 36 unmasks/re-arms the bound IRQ (edge
  semantics, §7 singleton rule).
- **Row-48 latch**: single-shot; kernel independently re-verifies
  device-visible memory before accepting PASS.
- **Copyout-after-commit** (C3): on copyout failure the message is
  lost, deposited caps REMAIN, the woken side gets `SYS_ERR_IPC_COPYOUT`.
- **Register zeroing on wake**: woken peer's R13 stores 0 (F-22-2 —
  the caller's value is never echoed); non-CALL-target REPLY_RECV
  delivery echoes R8/R10/R14 verbatim.
- **`entry.window` residual** — see §10 known divergence.
- **Checked-zero vs ignored** reserved args stay distinct: row 70
  fail-closed checks R9/R12–R15; the F-22-2 set (RECV RDX, REPLY_RECV
  R8, CALL/REPLY_RECV R13) is ignored-but-0-by-convention; rows 75/77
  per §3.7.

## 7. `shared/` wire-structure verdicts

Recorded verbatim at freeze time. "Frozen at vN" means the wire's
*served set* at freeze; growth inside a pinned window rides the wire's
own amendment convention (the v2 precedent), never a silent reshape.
The guard watches the values this section quotes: each `.rs` source
below contributes its `pub const` surface to the derived manifest
(Phase 40-rev-corr watch extension, ADR-0012) — a const drift fails
the gate exactly like a §3 row drift; the wire's own version window
stays contract-internal (P40-R1) and is *not* gated here.

| Wire | Verdict | Version / window | Frozen content |
|---|---|---|---|
| `syscall_abi.rs` (const twin) | frozen | — | 92 `SYS_*` names / 84 rows; error band MAX-1..=MAX-18; `VCPU_REG_*` 0–19; `CAP_TYPE_*` 0–18; rights bits; `AGENT_MEM_UNTYPED_SLOTS` |
| `d3_contract.rs` (D3 device ops) | frozen at v1 | served v1 | ops 0x30–0x39 {HELLO, LOAD_RANGE, CHUNK, STORE_CHUNK, STORE_RANGE, DONE, ACK, ERR, NEXT, CLOSE}; A-31-BLK v1.1 semantics |
| `d3_contract.rs` (D3_VFS ops) | frozen at v2 | window [1,2] | ops 0x40–0x4B + typed `D3_OP_ERR|(code<<32)`; `D3_VFS_ERR_*` 1..=13; `D3_VFS_ATTR_*` attr alphabet (tmpfs-exec); `D3_VFS_MAX_SESSIONS`=4, `D3_VFS_MAX_FDS`=8 (A-U6-VFS v2) |
| `d3_session.rs` | frozen (D3-adjacent) | — | multi-session table discipline: bind/find/release, per-session fds[8] + pull cursor; internals contract-internal |
| `spawn_contract.rs` | frozen at v2 | window [1,2] | ops HELLO 0x70..CLOSE 0x75 + v2 KILL 0x79/BUDGET 0x7A; replies ACK 0x76/ERR 0x77/DONE 0x78; ERR 1..=15; states LIVE/EXITED/KILLED |
| `assist_contract.rs` | frozen at v2 | window **[1,2]** (G9 merged — recorded verbatim) | req v1 0x50–0x57 ×8 + v2 SAVE 0x5E; replies 0x58–0x5D; ERR 1..=10; `ASSIST_MAX_SESSIONS`=4; PROMPT 1024B / OUT 2048B / NEW_TOKENS 256 / TRANSCRIPT 8192B |
| `console_contract.rs` | frozen at v1 | window [1,1] | ops 0x60–0x64; replies 0x65–0x68; ERR 1..=7 |
| `vbridge_contract.rs` (VB1) | frozen at v1 | window [1,1] | `VB_MAGIC`="VB1\0"; vsock port 1024, CIDs 2/3; CTL 0x0001–0x000D; FUNC 0x0001/0x0002; classes BLK=1/NET=2; ERR 1..=11; HDR 16B / payload 64KiB / inflight 64 |
| `ddenv.rs` | frozen at v2 | — | "DDEV", DDENV_VERSION=2 (A-38-1 per-chunk `DdenvMmio`); MAX 8 dev / 4 MMIO / 2 IRQ; `DDENV_MAP_VADDR`; slot `0xFFFF`; classes 0–4 |
| `inventory.rs` | frozen at v2 | — | "INVT", INVENTORY_VERSION=2; `INVENTORY_MAP_VADDR`; bounds 16/8/4/2 |
| `slot_layout.rs` | frozen | — | self-declared FROZEN bands: `BOOTSTRAP_ROOT_*`, `CHILD_CSPACE_*`, `DOMAIN_SERVICE_*` (96–103 + 73), blk-provider 6–10, `VFS_MBX_CHILD_VADDR` |
| `g3_contract.rs` | frozen | — | `G3_DMA_VADDR_BASE`/`WINDOW_LEN`/`QUEUE_SIZE`=8; ring offsets OFF_DESC..OFF_STATUS 0xB00; `DATA_LEN_MAX`=2048; `D3_MAX_SECTORS`=4 |
| `component_abi.rs` | frozen at v1.0 | — | `COMPONENT_ABI_V1`=(1,0); `ComponentRole` 1–4 |
| `boot_info.rs` | frozen | — | `MAGIC`="VERIDIAN"; `MAX_MEMORY_MAP_ENTRIES`=256; `MemoryRegion` repr(C); `MemoryRegionKind` enum |
| `sched_gate.rs` | **not ABI** | — | contract-internal shared decision fn (P40-R2) |
| `r05_vm_policy.rs`, `r06_iommu_policy.rs` | **not ABI** | — | doc-level policy notes, no consts |
| `n1_contract.rs` | **named-absent** | — | file does not exist (DQ-40-5); the VB1 FUNC-class net export is the surviving net-provider surface |

## 8. Amendment gate (P40-R3)

- The served set is pinned verbatim: a **new row**, a **changed arg or
  out shape**, a **new error code**, or a **new cap type** is an **ABI
  amendment** — an `ARCH-DECISION`-style ratified record under
  `docs/ring0/decisions/` (the A-NN-N series),
  never a silent allocation (A-20-1 discipline, R-22-2).
- **Compat policy** (concrete, per `ABI_POLICY.md` now frozen):
  changes are **additive-only until ABI 2.0**; an unused or replaced
  row is **deprecated** — kept functional at its pinned shape for the
  deprecation window — never silently recycled; every post-freeze
  change carries its companion amendment file naming the rows, fields,
  and shapes it touches.
- Contract-internal wires (§7) grow inside their negotiated windows
  under their own convention; a *new window* or a reshape of a pinned
  set is a major amendment through this gate.
- **The enforcement guard landed in Phase 40.4** —
  `tools/check-abi-freeze.sh` diffs the derived surface
  (`tools/freeze_manifest.py` → `conformance/abi-freeze-1.0.manifest.txt`)
  against the committed manifest and requires a §13 record row or a new
  `docs/ring0/decisions/` file when they differ; the
  `.github/workflows/abi-freeze.yml` step runs it in CI, and the `r40_4`
  pins assert it stays armed. Since Phase 40-rev-corr the watch set
  includes every §7 `.rs` source's `pub const` surface and non-`pub`
  fields inside the watched wire structs (ADR-0012) — a wire-const or
  private-field drift now fails the gate, and the CI workflow
  additionally runs the `abi_gates` host pins against arm-body
  semantic drift.
- **The marker check is scope-checked since a-evid-corr** (F-EVID-1-1):
  a marker legitimizes only the drift it *names* — a §13 row's "Surface
  touched" cell or a decision file's "Surface touched"/"Referenced rows"
  section must reference both the drifted row's source (`path`/`§N`) and
  its key (const/decl name, `SYS_*` arm, row number); a marker that
  covers nothing — an empty file, an unrelated amendment — does not
  pass the gate (`tools/check_abi_scope.py`). And the manifest watches
  far more than consts (F-EVID-1-2): every watched `.rs` source's `pub`/
  `pub(...)` consts, type aliases, structs (field lists + `#[repr]`),
  enums (variants + discriminants + reprs), fns (impl-qualified
  signatures), statics and trait names; each dispatch arm's normalized
  body sha256 and the `match syscall_num` site count; every freeze-doc
  section's prose sha256 outside the row-extracted tables; and every
  decision file's *content* sha256 — an edited or emptied decision file
  is drift now, not just a new filename. The scope check's `§N` binding
  is literal (evid-r1-corr): a marker locates a doc row by its real
  `§N` — a generic `abi-freeze`/doc-name substring names nothing — and
  a `§N sha256:` row is covered only when the marker names that
  section; a malformed (<3-cell) §13 row names nothing and fails
  closed. The deriver's named residual bounds — the classes the
  manifest cannot see (none live in the watched set today):
  implementation-private decls (no `pub` marker), macro-generated
  items, `use` decls, fn-local items, `derive`/`doc` attr content,
  comment-only body edits, `pub union`s, lowercase `pub const`/
  `pub static` names, `pub extern` blocks, `impl` heads spanning lines
  or carrying generics (the impl never registers — members skipped
  wholesale), and `pub struct`/`pub enum` heads whose `{` lands on a
  later line (emitted as `NAME ;` unit rows — fields invisible).

## 9. F-22-1 discharge — verdict: **ratified-as-is**

The 39.5 deferral's verdict is discharged here, at its named owner.
The deferral record (contract §9, Phase-22.4e dispositions + 39.5
tail) stands verbatim:

> **F-22-1 — formal deferral:** ADR-0010 register-only replies stand
> (`SYS_REPLY_RECV` extra reply words remain rejected; the receive
> direction's copyout is via `R14`). A multi-word reply channel would
> be an ABI amendment — deferred pending an ADR; no free register
> exists for a reply extra-words pointer without repurposing a
> reserved one.

**Verdict — closed, ratified-as-is** (DQ-40-2(a)): the frozen
contract's standing text is the verdict. `SYS_REPLY_RECV` replies are
register-only — word0 + label + ≤3 caps (RAX/RDX/R9/R12); R10=0 on
request, extra reply words rejected fail-closed on both sides; the
receive direction's copyout stays via R14 (ADR-0010's R8 window). The
12.5 record stands: no free register exists for a reply extra-words
pointer (RCX/R11 clobbered at entry; R13/R14/R15 consumed; R8 is the
receive-side window) — the freeze repurposes no reserved register. A
future multi-word reply channel enters only through the §8 amendment
gate as a new ABI surface; no new door is opened here.

## 10. 40.1-finding dispositions

| Finding | Disposition |
|---|---|
| F-40-1-1 (L) | corrected in contract §2 — band is `MAX-1..=MAX-18` |
| F-40-1-2 (L) | corrected in contract §3.5 tail — §3.7 allocates 70–77; only unallocated numbers (72 pending its named amendment, 78–79, ≥80) take the `_`→MAX arm (superseded at a-shared-corr: 72/78/79 re-typed to `SYS_ERR_DMA_UNSUPPORTED`, §13; the `_` arm now serves only ≥84 and undeclared numbers, superseded again at A-D1-1 §13) |
| F-40-1-3 (L) | corrected in contract §9 feature list — 42/43 named under `pci-program`, 45 under `iommu-program`; §5 matrix pins the full per-row truth |
| F-40-1-4 (M) | **pinned per-row in §5** — the freeze explicitly freezes the fail-open degrade shape; no corrective row named (the shape is the ratified wire) |
| F-40-1-5 (M) | **known divergence — recorded verbatim**: `SYS_VIRTIO_DMA_UNMAP` unmaps the IOMMU iova and flushes but never clears the recorded `entry.window` (`virtio/handoff.rs:362` `get_or_insert` — first window wins, no removal path). The freeze pins the residual-record shape *as-is* today; a corrective row may rewrite the residual's lifecycle in a later phase (flagged for a 41.x follow-up). This clause asserts the divergence *exists* — its resolution is not frozen here. (Re-dispositioned at 40.7 — **carried-to-owner: a 41.x corrective row**, the 40.5 sign-off's verbatim assignment; PLAN-PHASE40's Carries table names it.) (Re-dispositioned at 41.6 — **owner row id named verbatim**: **`41-corr`** (scheduled — post-freeze §8-gated fix; subject: `entry.window` clear on UNMAP), per P42-R4(b) resolved at `0131c321`; PLAN-PHASE41's Carries table names it — the fix remains a §8-gated change whenever its lane lands.) |
| F-40-1-6 (L) | **closed at 40.4** — §3.6 row 74 now carries A-32-1's arg/gate text inline (A-38-1's `size_bits ∈ {12,21,30}` relaxation verbatim; verified against the `mod.rs` arm); recorded in §13 |
| F-40-1-7 (I) | **closed at 40.4** — `shared/src/syscall_abi.rs`'s `//!` register-map extended from ~44 to all 74 allocated rows (+ the reserved set); doc-hygiene only — zero const drift, recorded in §13 |
| F-40-1-8 (I) | recorded in §6 — drain prelude on 60–69 including reserved rows is part of the frozen observed wire |
| F-40-1-9 (I) | no action — 86-name/80-row twin census is deliberate; `abi_gates` pins parity |
| F-40-1-10 (L) | corrected in contract §3.2 intro — row 48's dual gate named; §5 pins it |

**Census-note correction (drafted, not a finding):** the census's S5
shorthand "cap-count writes on 2/33/34 (`RDX=cap count`)" resolves to
the verified shape — **R9=cap count / R12=slot0** on the 33/34 wake
deliveries and inside the `RecvOutput` copyout on 2; **RDX carries the
label**, never the cap count (delivery arms + fastpath + libveridian
wrappers agree). §3 pins the true shape.

## 11. Versioning and stability transition

- **Provisional → frozen** (DQ-40-10): at freeze the Provisional class
  retires — the whole class set collapses into the served set. Only
  what is frozen counts, and the numbers are stable. The Stable /
  Deferred rows keep their classification; everything previously
  Provisional is now either in this freeze's pinned set or reserved.
- `docs/ring0/ABI_POLICY.md` carries a status tail citing this freeze
  artifact (DQ-40-9: this document is the single normative freeze
  artifact).
- Version axes unchanged: ABI major/minor, feature bitmap, arch,
  backend capabilities, security profile (contract §9).

## 12. Reproduction (for the 40.4 guard)

The frozen set is machine-derived: enumerate the dispatch `match`
arm-pattern members in `kernel/src/syscall/mod.rs` (88 members),
cross-check the const twins (`shared/src/syscall_abi.rs` ≡
`kernel/src/syscall/abi.rs` under `abi_gates`), classify each row
implemented / reserved-typed / reserved-unknown by its return shape,
and diff the served set against `libveridian` + raw-`syscall` call
sites. Method + full per-row arm map:
`docs/audits/AUDIT-BRIEF-PHASE40-40.1.md` §2–§5, reproduction appendix.

## 13. Amendment record

The gate §8 describes is enforced mechanically: when the derived surface
(`tools/freeze_manifest.py` → `conformance/abi-freeze-1.0.manifest.txt`)
differs from the committed manifest, `tools/check-abi-freeze.sh` requires
a marker — a new row in this table naming the touched surface, or a new
`ARCH-DECISION`-style file under `docs/ring0/decisions/` — and fails
otherwise. A legitimate amendment lands its record here *with* the
change, then regenerates the committed manifest as its own bookkeeping.

| Record | Landed | Surface touched | Disposition |
|---|---|---|---|
| — freeze baseline — | Phase 40.2 (`dd71a12`) | the whole §2 set | zero post-freeze amendments at freeze point |
| F-40-1-6 discharge | Phase 40.4 | §3.6 row 74 text — A-32-1 + A-38-1 verbatim | record-class: contract snapshot inline; no surface change |
| F-40-1-7 discharge | Phase 40.4 | `shared/src/syscall_abi.rs` `//!` register-map | record-class: doc-hygiene; no const change |
| m-40rev-1/m-40rev-2 discharge | Phase 40-rev-corr | the guard itself: `tools/freeze_manifest.py` watch-set extension (§7 wire `.rs` `pub const` surface now extracted; `FIELD_RE` non-`pub` fields watched; `//`-comment const swallow fixed) + `.github/workflows/abi-freeze.yml` `abi_gates` CI step | record-class: guard-hardening (ADR-0012); zero ABI rows, zero wire values changed — the same pinned surface, now mechanically watched |
| a-i1-corr (A-I1-1) | corr/a-i1 | `shared/src/spawn_contract.rs` — `SPAWN_ERR_STALE_BINDING` `16` adjoined; `SPAWN_ERR_CODES_V2` `[u64; 5]` → `[u64; 6]` | §8 additive contract-internal wire: a new KILL refusal code, contiguous under the spawn contract's own amendment convention — no existing op's wire shape changed |
| a-sch-corr (A-SCH-1-1) | corr/sched-1 | `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` — `SYS_ERR_IPC_CANCELLED` `u64::MAX - 19` adjoined under the `SYS_ERR_*` tail band | §8 additive core wire: a new typed refusal — an IPC wait cancelled by `SYS_TCB_SUSPEND` now reports the typed code instead of a success-shaped return; contiguous under the error-band convention, no existing op's wire shape changed |
| a-shared-corr (F-SHARED-1-1/2/4) | corr/shared-1 | `kernel/src/syscall/mod.rs` — `SYS_DEVICE_RESERVED_72/78/79` adjoined to a second typed reserved arm → `SYS_ERR_DMA_UNSUPPORTED`; `shared/src/syscall_abi.rs` — `LAPSE_BAND_FLOOR` const + `is_lapse_word` adjoined; `CSPACE_*_SLOT` RHS re-pointed to `crate::slot_layout::BOOTSTRAP_ROOT_*` (literal-equal aliases); §2 census + §4 rows 72/78/79 text | §8 reserved-row re-typing + record-class const surface: reserved doors 72/78/79 return the same typed refusal as 67–69 instead of the `_`-tail `u64::MAX` — an intentional wire-shape change for three never-implemented rows (same claim ⇒ same shape); the lapse floor is a userland-side classification bound, not a wire value; the slot aliases carry identical literals — no implemented row's wire shape changed |
| a-evid-corr (F-EVID-1-1/1-2) | corr/evid-1 | the guard itself: `tools/check_abi_scope.py` marker↔drift scope check replacing the presence-only `comm` loop in `tools/check-abi-freeze.sh`; `tools/freeze_manifest.py` watch-set extension — every watched `.rs`'s `pub`/`pub(...)` consts/type-aliases/structs(field lists+`#[repr]`)/enums(variants+discriminants+reprs)/fns(impl-qualified sigs)/statics/trait-names, dispatch `body` sha256 rows + `match-sites`, freeze-doc `§N` prose hashes, `docs/ring0/decisions/` file *content* hashes; `conformance/abi-freeze-1.0.manifest.txt` regenerated | record-class: guard-hardening under the F-EVID-1 corrective — zero wire values changed; the same pinned surface, now enumerating far more of it, and a fabricated/unrelated marker no longer legitimizes drift it does not name |
| evid-r1-corr (F-EVID-REV-1-1/1-2 + notes) | corr/evid-rev-1 | the guard itself: `tools/freeze_manifest.py` FN_RE signature-span depth accounting (multi-line `pub fn` sigs no longer underflow — the recovered surface now enumerated in `kernel/src/syscall/abi.rs`: `SyscallFrame`, `RecvOutput`, `reap_dead_bound_interrupts`, `msi_rearm`, `irq_ack_allowed`; and in `kernel/src/syscall/mod.rs`: `deferred_proofs_self_test`, `cspace_dispatch_self_test`, `trigger_hardware_interrupt`); `tools/check_abi_scope.py` real-`§N` doc refs, `§N sha256:` row keys, fail-closed malformed §13 rows, non-`SYS_*` arm-key fallback; `tools/verify-r02b-ilc-log.sh` left-anchored `mask=`/`target_count=`; recursive `docs/ring0/decisions/` census + comment-exact `match-sites`; `ABI-FREEZE-1.0.md` §8 §N-binding + residual-bounds clause; `conformance/abi-freeze-1.0.manifest.txt` regenerated | record-class: guard-hardening under the evid-rev-1 review — zero wire values changed; the same pinned surface, now correctly enumerated incl. the ABI's own `SyscallFrame`/`RecvOutput` `#[repr(C)]` layouts the underflow hid |
| a-fp-corr (F-FP-1-3) | corr/fp-1 | `kernel/src/syscall/mod.rs` — the `SYS_CNODE_MINT` dispatch arm body: the rights-bits decode `CapRights::from_bits(frame.r10 as u32)` → `u32::try_from(frame.r10)` then `CapRights::from_bits(bits)`, with a typed `u64::MAX` refusal + serial log on ≥2³² (dispatch `body` sha256 + `match-sites` drift only; `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment) | record-class: decoder-convention hardening under the F-FP-1 corrective — the door's wire contract is unchanged (same args, same success/refusal shape); a ≥2³² rights word now refuses instead of truncating before the rights mask — an inert-or-stricter change on a door that never accepted those bits |
| a-mm-corr (F-MM-1-6/1-7/1-8) | corr/mm-1 | `kernel/src/syscall/mod.rs` — three dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_VSPACE_MAP_ANON` refuses `map_flags & !FRAME_MAP_KNOWN_BITS` with the siblings' `u64::MAX` + serial log (F-MM-1-6 unknown-bits rejection); `SYS_FRAME_UNMAP` and `SYS_FRAME_PROTECT` derive `selected` from `crate::cap::space::MAX_MAPPINGS` instead of the literal `4` (F-MM-1-7 — the constant carries the same bound); `SYS_FRAME_PROTECT`'s unmap→map pair is replaced by `vmm.reprotect_page_expect` under ONE page-table edit hold, with `ExpectReprotect` outcomes replacing `ExpectUnmap`'s and the re-map arm removed (F-MM-1-8); `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment | §8 record-class on a refuse-now/atomic-now surface: MAP_ANON's wire contract gains a refusal on bits it never honoured (same shape as the sibling frame doors — inert-or-stricter); PROTECT's success/refusal wire shape is unchanged — the change closes the TOCTOU window between hold-drop and hold-retake where a racing installer could claim the freed VA, and no longer reports "page not re-mapped" on a shootdown failure (the page is re-flagged, the invalidation stays pending); the UNMAP bound is literal-equal — no implemented row's wire shape changed |
| a-class-corr (F-CLASS-1-1/1-4/1-5) | corr/class-1 | `kernel/src/syscall/mod.rs` — three dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_SEND` and `SYS_CALL` bound `extra_words > crate::ipc::message::MAX_MSG_WORDS - 1` instead of the literal `7` (F-CLASS-1-5 — the constant carries the same bound); `SYS_IOPORT_ENABLE` iterates `0..crate::sched::tcb::MAX_IO_RANGES` instead of the literal `4` (F-CLASS-1-4 — same bound) | record-class: named-constant substitution under the audit-class-1 corrective — every door's wire contract is unchanged (same args, same bounds, same refusal shape) |
| u4 (n-U-2 claimed-UART print gate) | u/4-uart-gate | `kernel/src/syscall/mod.rs` — the `SYS_IOPORT_ENABLE` dispatch arm body: one added call `crate::serial::uart_claim_poll()` on the grant-success arm — re-polls the claim invariant (`UART_CLAIMED` true iff a live thread's `tcb.allowed_io_ranges` covers COM1 0x3F8..=0x3FF) and emits the once-per-transition wire markers (dispatch `body` sha256 drift only; `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment) | §8 record-class — the door's wire contract is unchanged (same args, same success/refusal shape, same range-table effect); the hook publishes the claim edge to the kernel-serial gate, inert on doors that never grant COM1 |
| a-wave4-corr (m-WAVE4-3 read-only probe + n-WAVE4-2 bound wording) | a/wave4-corr | `kernel/src/syscall/mod.rs` — two dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_TCB_BIND_CURRENT` and `SYS_TCB_BIND_THREAD` return `tcb_obj.configured_priority()` (`None` while the TCB carries the retype default — `priority_configured` flips only in `set_priority`) and apply `set_thread_priority` only in the `Some` arm, so a never-configured probe scratch binds read-only on the live holder (wave-4 review m-WAVE4-3; live-vs-dead discrimination is unchanged — the bind still fails iff the tid has no live thread); `docs/ring0/decisions/A-U5-1-ASSIST-EPOCH-TAG.md` — the n-WAVE4-2 wording records the 2^24-mint epoch horizon verbatim (content sha256 drift only) | §8 record-class — both doors' wire contracts are unchanged (same args, same success/refusal shape, same bind semantics); the probe semantic narrows from apply-retype-default to read-only by construction — an inert-or-stricter change on doors whose wire shape never moved |
| a-class-rrc-corr (R-CLASS-REV-CORR-1-1..5) | corr/class-rrc | `kernel/src/syscall/mod.rs` — three dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_CNODE_MOVE` runs the IoPort sweep when an IoPort cap leaves a root slot (R-CLASS-REV-CORR-1-2); `SYS_PROCESS_EXIT`'s destroy door consumes `report.removed_ioport` to drive the same sweep (R-CLASS-REV-CORR-1-2); `SYS_IOPORT_ENABLE`'s cross-root arm now refuses a range the TARGET's root does not itself grant (R-CLASS-REV-CORR-1-3); `recompute_ioport_ranges` gains `pub(crate)` visibility for the two component-teardown doors (R-CLASS-REV-CORR-1-2) | record-class: semantic hardening under the class-rrc review corrective — every door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error); the sweep's own failure tail now clears captured threads' ranges rather than stamping a stale snapshot |
| a-class-rrc-rev-corr (R-CLASS-RRC-REV-1-1..5) | corr/class-rrc-rev | `kernel/src/syscall/mod.rs` — two dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_CNODE_MOVE` takes the `moved_ioport` verdict from `move_cap_between_slots`' own in-hold return instead of a pre-move `lookup_cap` probe (R-CLASS-RRC-REV-1-3); `SYS_IOPORT_ENABLE`'s cross-root arm computes the target-root coverage and writes the grant under ONE combined `CAP_SPACE` → `THREADS[target]` hold, revalidating the target's root identity in-hold (R-CLASS-RRC-REV-1-4) — plus the `recompute_ioport_ranges` helper body: the retry/exhaustion design is replaced by a single continuous `CAP_SPACE` hold spanning per-thread capture, compute and stamp (R-CLASS-RRC-REV-1-1/-1-2; the `IOPORT_MUTATION_EPOCH` machinery in `kernel/src/cap/space.rs` and its `kernel/src/cap/cnode.rs` call sites are gone — non-watched files) | record-class: semantic hardening under the class-rrc-rev-1 review corrective — every door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error); the in-hold `moved_ioport` flag and the fused coverage/write close the two TOCTOU windows without changing refusal semantics |
| a-class-rrc-rev-c-corr (R-CLASS-RRC-REV-C-1/-2/-4/-5) | corr/class-rrc-rev-c | `kernel/src/syscall/mod.rs` — one dispatch arm body (dispatch `body` sha256 drift only): `SYS_IOPORT_ENABLE`'s two-arm root split is replaced by ONE fused path — `CAP_SPACE` outer, `THREADS[target]` inner — that revalidates generation AND root identity and gates the grant on target-root coverage for the same-root case too (R-CLASS-RRC-REV-C-1); the `grant_io_range`/`recompute_ioport_ranges` helper bodies carry the capacity-refusal and deterministic-truncation documentation, and the write-only `CAP_MUTATION_EPOCH` machinery is gone from `kernel/src/cap/space.rs` + `kernel/src/cap/cnode.rs` (R-CLASS-RRC-REV-C-4 — non-watched files) | record-class: semantic hardening under the rev-class-rrc-rev-c findings — the door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error; the capacity refusal already returned `u64::MAX`, now guaranteed by the single path); no lock added, removed, or reordered |
| a-conf-corr (F-CONF-1-1..11) | corr/conformance-1 | `tools/check-abi-freeze.sh` — the identical-manifest short-circuit no longer precedes the scope check: identical now runs the regen-provenance leg (the last manifest-touching commit's transition is replayed through the scope rules, `git show`-resolved corpora; shallow history FAILs) and any committed≠derived state FAILs as stale-manifest or uncovered drift (F-CONF-1-1/1-2); `tools/check_abi_scope.py` — where-needles are path-boundary-aware (`syscall/mod.rs` tails a path, bare `mod`/`dispatch` substrings removed), arm-family SYS_* rows run a per-member census with `SYS_X_72/78/79` shorthand expansion (F-CONF-1-3/1-4), decision `where` binds to `docs/ring0/decisions/` alone and its corpus ends at the next heading, capped (F-CONF-1-5/1-6); `tools/freeze_manifest.py` — `--amend` gated write (refuses uncovered drift) + latent deriver gaps closed (comma-less last field, `{`-next-line heads, lowercase const/static names, multi-line impl heads — all inert at HEAD); `kernel/tests/r01a-host/src/lib.rs` `successor_admits` ROWS drops the non-lane table shapes (`| --- |`, `| Item |`, `| README |`, `| CI |`, …) and the eight admit-then-skip pin sites field-check their own row wherever it sits (F-CONF-1-7); `tools/run-*.sh` — `xn` fails closed, `TOOL_SPLICED` window close domain-anchored, fail-pattern hits gate `overall_status`, `scan_chain` empty-guard + post-prev occurrence binding (F-CONF-1-8/1-9); `conformance/assist/src/cases.rs` — the 13 link-free legs are named at the attestation boundary (F-CONF-1-10); `.github/workflows/abi-freeze.yml` — `fetch-depth: 0` for the provenance leg; `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment | §8 record-class — conformance/evidence-machinery hardening under the audit-conformance-1 corrective: the frozen surface's rows are unchanged (this row's own bake carries the u4 and a-wave4-corr markers to the manifest — F-CONF-1-2); every door's wire contract is unchanged (same args, same success/refusal shape) |
| wave4-r2-corr (W4CR-1) | corr/wave4-r2 | `kernel/src/syscall/mod.rs` — the `SYS_IOPORT_ENABLE` dispatch arm body: `drop(space)` before the `match result` plus one `crate::serial::uart_claim_poll()` call restored on the grant-success leg, positioned before the `enable_io_port` TSS loop (dispatch `body` sha256 drift only); `recompute_ioport_ranges` gains the same post-hold poll at its single exit — the chokepoint every range-stripping door (PROCESS_EXIT destroy, CNODE_MOVE, CNODE_REVOKE, both component-teardown callers) funnels through; `kernel/src/sched/mod.rs` ipc probe's `set_cspace` gains a post-hold poll; both CSpace-dispatcher self-test `set_cspace` sites poll post-hold — restoring the merge-5034c8e9 loss of all five pre-loss mod.rs sites and covering the two writers class-rrc added without polls (dispatch `body` sha256 drift on `SYS_IOPORT_ENABLE` only; `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment) | §8 record-class — the door's wire contract is unchanged (same args, same success/refusal shape, same range-table effect); the hook re-publishes the claim edge the `u4` amendment installed and the merge dropped — inert on doors that never grant COM1 |
| a-class2-corr (F-CLASS-2-2/2-4) | corr/class-2 | `kernel/src/syscall/abi.rs` — `MsiRoute` adjoins `irte_owner_tag: u64` (kernel-internal bookkeeping only — the struct is never marshalled on the wire; the field names the IRTE band slot's mint-time generation so ISR-side `quiesce_msi_route` can prove ownership across the registry-drop→write window); `kernel/src/syscall/mod.rs` — two dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_SEND` and `SYS_CALL` serial-refusal strings derive `crate::ipc::message::MAX_MSG_WORDS - 1` instead of baking `7` (F-CLASS-2-4 — same logged bound) | record-class: named-constant substitution + a kernel-internal generation field — every door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error); `MsiRoute` never leaves the kernel, so no marshalled wire layout moved |
| class2-r2-corr (R-CLASS2-CORR-1-1/1-2) | corr/class-2-r2 | `kernel/src/syscall/abi.rs` — three new kernel-internal rows: `fn orphan_msi_route(route: MsiRoute) (pub(crate))`, `fn drain_orphaned_msi_routes() cfg(any(feature = "iommu-program", test))`, `fn orphaned_msi_route_count() -> usize (pub(crate)) cfg(test)`, plus `static ORPHANED_MSI_ROUTES: Mutex<heapless::Vec<MsiRoute, 16>>` — the bounded deferred-release queue the dead-notification ISR sweep parks evicted routes on (the sweep cannot take `SMOKE_MANAGER` under IRQ); both release paths (`unbind_irq_lines_for_claim`, `reap_dead_bound_interrupts`) drain it. `kernel/src/iommu/mod.rs` — `quiesce_msi_route`'s body: the present-bit `write_volatile` moved inside the `SMOKE_MANAGER` try-lock closure (non-frozen body, no signature or wire change) | record-class: kernel-internal bookkeeping only — none of the new rows is reachable from a door; `MsiRoute` still never leaves the kernel, every door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error), and no dispatch `body` or `match-sites` row moved |
| class2-r3-corr (R-CLASS2-R2-1-1/-2/-3) | corr/class-2-r3 | `kernel/src/syscall/abi.rs` — `const BOUND_INTERRUPTS_MAX: usize = 16 (pub(crate))` and `fn orphaned_msi_routes_dropped() -> u64 (pub(crate)) cfg(test)` adjoined; the `BOUND_INTERRUPTS`/`ORPHANED_MSI_ROUTES` static rows re-spelled to the named capacity consts (literal-equal aliases — 16 both); `kernel/src/iommu/mod.rs` — `release_msi_route` gains the owner-verdict `-> bool` return in both the inherent and free forms (non-frozen signatures — iommu/mod.rs is not a watched file; `fn` rows enumerate abi.rs only) | record-class: kernel-internal bookkeeping only — the new rows are unreachable from a door, the static re-spellings carry identical literals, and every door's wire contract is unchanged (same args, same success/refusal shape, `u64::MAX` on error); no dispatch `body` or `match-sites` row moved |
| exit-status-1 (ADR-0013 kernel-carried exit status) | feat/exit-status-1 | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_TCB_EXIT_STATUS` `80` adjoined past the device/broker block, `EXIT_CLASS_EXITED`/`EXIT_CLASS_KILLED`/`EXIT_CLASS_FAULTED`, `EXIT_REASON_TCB_DELETE`; the `SYS_PROCESS_EXIT` doc row's arg cell `—` → `code††` + `††` register-map note. `kernel/src/syscall/mod.rs` — three dispatch arm bodies + the `match` site count: `SYS_PROCESS_EXIT` reads `frame.rdi` (masked to low-32, `EXITED<<32` OR-ed, recorded after `mark_dying_commit_pending_exit`), `SYS_TCB_DELETE` records `KILLED` post-delete, new `SYS_TCB_EXIT_STATUS` arm (cap-gated READ, generation-exact reap-once read via the `TcbObject.dead_thread` breadcrumb). `kernel/src/sched/scheduler.rs` — `EXIT_STATUS` 8-slot bounded table + `record_exit_status`/`take_exit_status`/`exit_status_self_test`. `kernel/src/cap/space.rs` — `TcbObject.dead_thread` field/accessor + `bind_thread`/`unbind_thread` bodies. `kernel/src/arch/x86_64/interrupts.rs` — `park_faulted` body (FAULTED record). `kernel/src/main.rs` — `run_bringup_self_tests` body. `shared/src/spawn_contract.rs` — `SPAWN_STATE_FAULTED` `4` adjoined + `SPAWN_ROW_WORDS` word-1 packing note (§7 contract-internal growth; row shape unchanged). `init/src/proc_table.rs` — `ProcRow.exit_status`, `mark_exited`/`mark_killed`/`row_word`. `init/src/spawn_door.rs` — `reap_dead_band`/KILL-dead leg consume the record. `libveridian/src/syscalls.rs` — `exit`/`tcb_exit_status` adjoined, `process_exit` delegates to `exit(0)`. `docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md` + the doc-hash row for this amendment | **§8 amendment** — `SYS_PROCESS_EXIT` gains an arg (RDI reserved-ignored pre-amendment, proven: the arm read no register; `0` still means exit 0 — additive-in-fact, no caller breaks); one new served row 80 in previously-`_`-arm space; the capability-gated read was chosen over a notification-badge channel for scope (new-syscall justification in the ADR); kill/fault classes are kernel-assigned, unforgeable from userland |
| exit-status-r1-corr (REVIEW-EXIT-STATUS-1 corrective, F-ES1-1..6) | corr/exit-status-1-r1 | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `EXIT_REASON_KERNEL_TEARDOWN` `1` and `EXIT_REASON_FAULT_REPLY_PARK` `2` adjoined under the KILLED-class reason space (const rows drift only). `kernel/src/syscall/mod.rs` — the `SYS_TCB_DELETE` dispatch arm body: routes through `scheduler::delete_thread_door` and corrects the post-delete observability comment (dispatch `body` sha256 drift only). `kernel/src/sched/scheduler.rs` — `delete_thread_impl` gains `kill_reason` (the erase tail stamps a KILLED-class word carrying that reason on non-reaping deletes), `record_exit_status` becomes first-terminal-wins, `delete_thread_door` adjoined, the fault-reply park records a KILLED-class word with FAULT_REPLY_PARK (non-watched internals; the SYS_TCB_EXIT_STATUS row's wire shape is unchanged). `init/src/spawn_door.rs` + `init/src/proc_table.rs` — the `band_dead_status` probe consults `SYS_TCB_EXIT_STATUS` on the still-bound leg; `op_kill` consumes the record post-delete; `mark_exited` maps KILLED → `SPAWN_STATE_KILLED`, `mark_killed` consumes the record's own reason (userland-internal, non-watched). `docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md` — ordering policy + corrected observability + pop-on-READ authority model (content sha256 drift), plus the doc-hash row for this amendment | §8 record-class — no door's wire contract changed (same args, same success/refusal shapes): the new reason consts live inside the KILLED class's already-amended low-32 code space, and every new write site is kernel-internal bookkeeping on the existing row-80 channel |
| exit-status-r2-corr (REVIEW-EXIT-STATUS-R1 corrective, F-ES1R1-1..3) | corr/exit-status-1-r2 | `kernel/src/sched/scheduler.rs` — the non-reaper `delete_thread_impl` KILLED stamp moved inside the erase's CQ+THREADS hold ahead of `*thread = None` (stamp-then-erase — non-watched internals; the `SYS_TCB_EXIT_STATUS` row's wire shape is unchanged). `kernel/src/syscall/mod.rs` — the `SYS_TCB_DELETE` dispatch arm body's comment re-pointed at the in-erase stamp (comment-only — the dispatch `body` sha256 is unchanged). `docs/ring0/decisions/ADR-0013-EXIT-STATUS-CHANNEL.md` — the write-site list enumerates the fifth site (the arm's own refresh) and gains the stamp-then-erase ordering + the orphan and live-forever residual classes (content sha256 drift), plus the doc-hash row for this amendment | §8 record-class — no door's wire contract changed (same args, same success/refusal shapes): the moved stamp is kernel-internal bookkeeping on the existing row-80 channel |
||||||| ee1cbf3a
| wave-a-c3 (Track U Wave A step 3) | feat/wave-a-c3 | `shared/src/slot_layout.rs` — eleven `pub const` rows adjoined: `BOOTCHECK_IOPORT_SLOT`/`BOOTCHECK_INTERRUPT_SLOT`/`BOOTCHECK_MMIO_RESERVED_SLOT`/`BOOTCHECK_FRAME_UNTYPED_SLOT`/`BOOTCHECK_POLICY_SLOT` (literal-equal aliases of the `BOOTSTRAP_ROOT_*` masters so the moved legs resolve unchanged), `BOOTCHECK_RX_TWIN_TCB_SLOT` `44`, `BOOTCHECK_WORKER_TWIN_TCB_SLOT` `45`, `BOOTCHECK_INV_SCRATCH_SLOT` `46`, `BOOTCHECK_PROBE_SCRATCH_SLOT` `47`, `BOOTCHECK_READY_SLOT` `48`, `BOOTCHECK_R01B3_MODE_SLOT` `49` | §8 additive contract-internal surface — userland-only slot numbers inside the bootcheck domain's own CSpace; no kernel door, no wire value, no existing row's shape changed |
| class3-r3-corr (R-CLASS3-R2-1/-2/-3) | corr/class-3-r3 | `kernel/src/syscall/mod.rs` — the `SYS_PROCESS_EXIT` dispatch arm body: the rollback's `release_pending_exit` call is keyed on the occupant triple `(self_idx, own_vspace, own_vspace_generation)` instead of the bare index (dispatch `body` sha256 drift only). `kernel/src/sched/scheduler.rs` — the sweep's `dying && Inactive` reap arm is `*committed`-gated (R-CLASS3-R2-1); `release_pending_exit` clears rows matching `(idx, vspace, vspace_generation)` (R-CLASS3-R2-2); the `match reaping` `true` arm stamps `KILLED | EXIT_REASON_KERNEL_TEARDOWN` inside the erase hold (R-CLASS3-R2-3 — non-watched internals; the `SYS_TCB_EXIT_STATUS` row's wire shape is unchanged), plus the doc-hash row for this amendment | §8 record-class — no door's wire contract changed (same args, same success/refusal shapes): the keyed release is kernel-internal bookkeeping on the pending-exit table, and the stamped reasons live inside the KILLED class's already-amended low-32 code space |
| wave-a-c4 (Track U Wave A step 4) | feat/wave-a-c4 | `shared/src/slot_layout.rs` — seventeen `pub const` rows adjoined: `BOOTCHECK_TCG_I2D_SLOT` `450` / `BOOTCHECK_TCG_D2I_SLOT` `451` / `BOOTCHECK_TCG_CHOREO_TCB_SLOT` `452` / `BOOTCHECK_TCG_UART_IOPORT_SLOT` `453`, `BOOTCHECK_SVC_I2D_SLOT` `454` / `BOOTCHECK_SVC_D2I_SLOT` `455` / `BOOTCHECK_SVC_CHOREO_TCB_SLOT` `456` / `BOOTCHECK_SVC_DRAIN_SLOT` `457`, `BOOTCHECK_PT_I2D_SLOT` `494` / `BOOTCHECK_PT_D2I_SLOT` `495` / `BOOTCHECK_PT_CHOREO_TCB_SLOT` `496` / `BOOTCHECK_PT_DRAIN_SLOT` `497`, `BOOTCHECK_CHOREO_DOORBELL_SLOT` `50`, and the doorbell mask bits `BOOTCHECK_CHOREO_TCG_BIT` `1<<0`, `BOOTCHECK_CHOREO_SVC_BIT` `1<<1`, `BOOTCHECK_CHOREO_PT_BIT` `1<<2`, `BOOTCHECK_CHOREO_PTVBLK_BIT` `1<<3`, `BOOTCHECK_CHOREO_PTGPU_BIT` `1<<4` — the numbers are literal-equal to the slots the moved choreo band already carried inside init's root | §8 additive contract-internal surface — userland-only slot numbers inside the bootcheck domain's own CSpace plus the doorbell's userland-local bit payload on an existing door (`SYS_SIGNAL`); no kernel door, no wire value, no existing row's shape changed |
| tmpfs-exec (Track-U Wave B ruling 5) | feat/tmpfs-exec | `shared/src/d3_contract.rs` — `D3_VFS_ATTR` `0x4B` adjoined `[op, name0..3, set_mask, attrs]` with the `D3_VFS_ATTR_EXEC` `1` / `D3_VFS_ATTR_KNOWN` attr alphabet and `D3_VFS_ERR_PERMISSION` `13` under the `D3_VFS_ERR_*` tail; §7 D3_VFS row text re-aimed (ops 0x40–0x4B, errs 1..=13). `tmpfs/src/main.rs` — `TFile.attrs` + the ATTR serve arm (boot-class write via the kernel-stamped badge, query class-neutral; `malformed`/`permission`/`not-found` lattice). `shell/src/main.rs` — `fs_attr` leg, `chmod` verb, the `u26_run_file` exec gate | §8 additive contract-internal wire: one new op + one new err code contiguous under the D3_VFS band's own conventions — no existing op's wire shape changed; the exec grant is a boot-class act the wire now carries, not an implication of write authority |
| spawn-runv (Track U Wave B1 — RUNV argv/envp transport) | feat/spawn-runv | `shared/src/spawn_contract.rs` — `SPAWN_OP_RUNV` `0x7B` `[op, name_w0..w3, argc, envc]` and `SPAWN_OP_ARG` `0x7C` `[op, seq, str_w0..w3]` adjoined (request band 0x70..=0x7C); RUNV arms a bounded inbound staged-entry sequence, each string packed little-endian across 4 words, NUL-terminated, printable-ASCII, ≤32 bytes; hard caps `SPAWN_ARGV_MAX`/`SPAWN_ENVP_MAX` `8` + `SPAWN_ARG_BYTES` `32` + request/entry geometry `SPAWN_RUNV_WORDS` `7`, `SPAWN_ARG_WORDS` `6`, `SPAWN_ARG_FIELD_WORDS` `4`; `SPAWN_VERSION` 2→3 (`SPAWN_VERSION_MAX` `3`, MIN unchanged) and `SPAWN_REQUEST_OPS_V3` adjoined; entry codec `spawn_entry_pack`/`spawn_entry_decode` adjoined. `shared/src/ddenv.rs` — `DDENV_VERSION` 2→3; `DdenvArgs` record appended at offset 1104 (`+528` bytes → `Ddenv` 1632B; page-fit unchanged) gated by `DDENV_ARGS_MAGIC` `"ARGV"`/`DDENV_ARGS_VERSION` `1` with argc/envc + argv/envp 8×32B fields and `arg`/`env` accessor fns. `init/src/spawn_door.rs` — RUNV/ARG dispatch arms + `ArgStage` (bounds-check before spawn; malformed → typed `SPAWN_ERR_*` refusal, never partial spawn; refuse arms revoke deposits). `init/src/loader.rs` — `spawn_driver_domain` gains `args: Option<&DdenvArgs>`; the DDENV leg stamps `env.args` before the write (userland-internal doors — not kernel-syscall rows). `libveridian/src/syscalls.rs` — `spawn_runv` builder. `shell/src/main.rs` — `run` verb rides RUNV (argv[0]=name + tail tokens); `user/fetch` — argv[1] path override consumer. `docs/ring0/ABI-FREEZE-1.0.md` doc-hash row for this amendment | **§8 amendment** — RUNV/ARG adjoin in previously unreserved op space (`0x7B`/`0x7C`); every existing op's wire shape is unchanged (RUN still `[op, name_w0..w3]`). The version gate makes pre-v3 sessions refuse RUNV/ARG with `SPAWN_ERR_UNSUPPORTED_VERSION` rather than mis-parse, and RUNV's entries ride the door's established staged-word discipline (reverse-direction mirror of the NEXT pull — bounded, sequence-checked). DDENV's args record occupies tail space inside the same single mapped page — additive, magic+version-gated, `argc==0` is the honest no-argv record |
| wave-a-c5 (Track U Wave A step 5) | feat/wave-a-c5 | `shared/src/slot_layout.rs` — three `pub const` rows adjoined: `BOOTCHECK_REGISTRY_ENDPOINT_SLOT` `51`, `BOOTCHECK_REGISTRY_AGENT_TCB_SLOT` `201`, `BOOTCHECK_REG_DOOMED_TCB_SLOT` `141` — literal-equal aliases of the `CPTR_REGISTRY_ENDPOINT`/`AGENT_TCB_SLOT` provisioning sources and the doomed-probe TCB slot the moved leg already carried | §8 additive contract-internal surface — userland-only slot numbers delivered into the bootcheck domain's own CSpace; no kernel door, no wire value, no existing row's shape changed |




---

| registry-lease (Track U wave C — lease/death cleanup) | feat/registry-lease | `libveridian/src/ipc.rs` — `OP_NOTIFY_EXIT` `4` adjoined to the registry wire alphabet (janitor death hint: `words[1]` carries a caller-claimed dead tid the registry re-proves with its own scratch-TCB probe before any lease falls); `registry/src/main.rs` — tombstone lease lifecycle + the notify arm (unwatched internals); `init/src/spawn_door.rs` — `notify_registry_exit` deadline-armed report + `sweep_dead_domains` janitor pass (unwatched internals) | §8 additive userland wire surface — a new op adjoining the frozen REGISTER/LOOKUP/PROCESS set on the registry's own alphabet; no existing op's wire shape or status word changed — every refusal is a new typed status on the new op alone |
| w2-sharedframe-d1 (A-D1-1 SharedFrame delegated window — first D-1 slice) | feat/w2-sharedframe-d1 | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_DERIVE` `81`, `SYS_SHAREDFRAME_MAP` `82`, `SYS_SHAREDFRAME_UNMAP` `83` adjoined contiguous past `SYS_TCB_EXIT_STATUS` `80` (const rows + `//!` register-map rows + A-D1-1 note). `kernel/src/syscall/mod.rs` — three new dispatch `match` arm/`body` rows in previously-`_`-arm space (`match`-site count unchanged). `kernel/src/cap/capability.rs` + `kernel/src/cap/space.rs` — `TableId::SharedFrame` + `SHARED_FRAME_FAMILY` (`R|W|G|V`) mask + `shared_frames` registry table + `SharedFrameObject`/`SharedInstall` records + the three door bodies + `free_sharedframe` reclaim arm + IPC deposit rule lift to the Frame-family cross-root rule (kernel-internal, unwatched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — cap-type row 12 re-classified + the Deferred ledger re-scoped. `docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md` + the §2/§7/§10 doc-hash row re-aims for this amendment | **§8 amendment** — three additive served rows in previously-`_`-arm `u64::MAX` space activating the frozen-reserved `CapType::SharedFrame = 12` discriminant (D-1, the deferred 1.x item): `DERIVE` mints a GPA-scoped window cap as a CDT child of a GRANT-held GuestMemory cap (window bounded to the gmem's committed guest-RAM coverage, no HPA pinned at mint); `MAP` installs one page — gmem-interval-resolved HPA must be a live 4 KiB `FrameObject` — committing the PTE plus the paired `FrameMapping`/`SharedInstall` records inside the `CAP_SPACE` hold; `UNMAP` batch-sweeps installs under the frame-teardown consult (owner+WRITE sweeps all; non-owner+REVOKE sweeps its own installs). ADR-0002 honored verbatim: IPC moves the capability only — no mapping is created on `SYS_SEND` — and capability revocation blocks future ops while the recorded sweep, not revocation itself, removes installed mappings |
| cnode-gates-d1 (d-CG-1 corrective — cap-gated policy doors) | corr/cnode-gates-d1 | `kernel/src/syscall/mod.rs` — two dispatch arm bodies (dispatch `body` sha256 drift only): `SYS_POLICY_INJECT` reads `frame.rdx` as a `Tcb`+WRITE cptr and `SYS_TCB_MIGRATE` reads `frame.r10` as a `Tcb`+WRITE cptr — both resolve the target `(idx, generation)` through `bound_tcb_thread_idx` and gate on `ensure_tcb_target_isolation` like every sibling TCB door; the raw `thread_idx_by_tid` lookup is gone — the wire tid fields (`rsi` / `rules.target_tid`) survive only as fail-closed consistency checks that must equal the cap's bound tid. `docs/ring0/ABI-FREEZE-1.0.md` §3.1 row 35 + row 37 text re-aimed (plus `shared/src/syscall_abi.rs` `//!` register-map and `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` contract rows — doc-hygiene, no manifest rows for those) and the doc-hash row for this amendment | **§8 amendment** — both doors gain a `tcb_cptr` argument in a previously spare register word (RDX arg-3 for 35, R10 arg-4 for 37 — both proven unread pre-amendment: neither arm touched the register): the capability, not a bare TID, is now the authority for target selection; same-root or REVOKE-right isolation applies; every other row's wire shape is unchanged |
| a-30-1 (A-30-1 `SYS_VCPU_SREGS` consumed at the first K-capable phase) | feat/w2-vcpu-sregs-72 | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_VCPU_SREGS` `72` adjoined beside the kept `SYS_DEVICE_RESERVED_72` alias; `VCPU_SREGS_OP_READ` `0`/`VCPU_SREGS_OP_WRITE` `1`; the `VCPU_SREG_*` sreg-id space adjoined `19`–`58` (VCPU_SREG_ES_SEL, VCPU_SREG_CS_SEL, VCPU_SREG_SS_SEL, VCPU_SREG_DS_SEL, VCPU_SREG_FS_SEL, VCPU_SREG_GS_SEL, VCPU_SREG_LDTR_SEL, VCPU_SREG_TR_SEL, VCPU_SREG_ES_BASE, VCPU_SREG_CS_BASE, VCPU_SREG_SS_BASE, VCPU_SREG_DS_BASE, VCPU_SREG_FS_BASE, VCPU_SREG_GS_BASE, VCPU_SREG_LDTR_BASE, VCPU_SREG_TR_BASE, VCPU_SREG_ES_LIMIT, VCPU_SREG_CS_LIMIT, VCPU_SREG_SS_LIMIT, VCPU_SREG_DS_LIMIT, VCPU_SREG_FS_LIMIT, VCPU_SREG_GS_LIMIT, VCPU_SREG_LDTR_LIMIT, VCPU_SREG_TR_LIMIT, VCPU_SREG_ES_AR, VCPU_SREG_CS_AR, VCPU_SREG_SS_AR, VCPU_SREG_DS_AR, VCPU_SREG_FS_AR, VCPU_SREG_GS_AR, VCPU_SREG_LDTR_AR, VCPU_SREG_TR_AR, VCPU_SREG_GDTR_BASE, VCPU_SREG_GDTR_LIMIT, VCPU_SREG_IDTR_BASE, VCPU_SREG_IDTR_LIMIT, VCPU_SREG_CR0, VCPU_SREG_CR3, VCPU_SREG_CR4, VCPU_SREG_EFER) at `VCPU_REG_END` with `VCPU_SREG_END` `59`, both twins, plus the `//!` register-map row. `kernel/src/syscall/mod.rs` — the `SYS_VCPU_SREGS` dispatch arm adjoined (RDI=vcpu WRITE, RSI=op, RDX=sreg_id, R10=value; `0` + **RDX=value** on op 0) and the reserved alternation re-aimed `SYS_DEVICE_RESERVED_72/78/79` → `SYS_DEVICE_RESERVED_78/79` (arm+body membership drift; the refusal body is unchanged). `kernel/src/cap/space.rs` — the `vcpu_sregs` door adjoined (non-watched, twin of `vcpu_regs`' cap gate). `kernel/src/vm.rs`, `kernel/src/arch/x86_64/{vmx,vmxrun,svm}.rs`, `libveridian/src/syscalls.rs`, `vmm_smoke/src/main.rs`, `tools/run-w2-sregs-kvm.sh` — implementation/evidence legs (non-watched). `docs/ring0/decisions/A-30-1-VCPU-SREGS.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` — §2 census, §3 row 72, §4 reserved-table line, §12 count + the doc-hash row for this amendment | **§8 amendment** — the A-30-1 named-not-consumed slot consumed: row 72 leaves the typed reserved arm for a served door; wire shape is the row-71 scalar map (same arg/out/error/auth classes — parked non-dying Vcpu+WRITE, scalars only, no user pointer); the sreg-id space is the closed-extensible append DQ-30-1/DQ-31-3 staged at `VCPU_REG_END` — no existing row's wire shape changed |
| w3-sharedframe-2mib (A-D1-2 SharedFrame 2 MiB-backed window installs — second D-1 slice) | feat/w3-sharedframe-2mib | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SHAREDFRAME_MAP_HUGE` `1<<3` const rows adjoined beside `FRAME_MAP_WC` (deliberately outside `FRAME_MAP_KNOWN_BITS` — sibling doors keep refusing bit 3), the `SYS_SHAREDFRAME_MAP` doc rows re-aimed, `//!` A-D1-2 note adjoined. `kernel/src/syscall/mod.rs` — **unchanged** (the row-82 arm shape is stable; reserved row 67 untouched, no `SYS_SHAREDFRAME_MAP2`). `kernel/src/cap/space.rs` — `sharedframe_map`'s huge leg: 2 MiB-aligned window position + 512-page extent inside the window + contiguous non-UC gmem resolution + live `FRAME_OBJECT_SIZE_BITS_2M` backing + one `map_huge_page` PD-PS leaf + the same paired `FrameMapping`/`SharedInstall` records keyed at the leaf base (kernel-internal, unwatched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row re-scoped. `docs/ring0/decisions/A-D1-2-SHAREDFRAME-2MIB-WINDOWS.md` + the doc-hash row for this amendment | **§8 amendment** — a previously-refused `map_flags` bit gains defined semantics on served row 82: set, the map door installs ONE 2 MiB PD-PS leaf (map_huge_page) plus the dual records instead of one 4 KiB PTE, gated on 2 MiB-aligned gpa + vaddr, extent-in-window, contiguous non-UC committed backing, and a live 2 MiB `FrameObject`; flag absent ⇒ 4 KiB semantics byte-identical — dispatch census (`arms = 81`, `members = 84`) and every other row's wire shape unchanged |

| w3-sharedframe-dma-bind (A-D1-3 SharedFrame DMA-domain binding — the A-D1-1 named deferred item) | feat/w3-sharedframe-dma-bind | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_DMA_BIND` `79` adjoined beside the kept `SYS_DEVICE_RESERVED_79` alias (const rows + `//!` register-map row + the A-D1-3 note + the reserved-rows no-args line re-aimed to 67–69 and 78). `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body` row (`SYS_SHAREDFRAME_DMA_BIND` → `space.sharedframe_dma_bind`, RDI=sf cptr, RSI=domain cptr) in previously reserved-arm space; the reserved alternation re-aimed `SYS_DEVICE_RESERVED_78/79` → `SYS_DEVICE_RESERVED_78` alone (arm+body membership drift; the refusal body is unchanged; `match`-site count unchanged). `kernel/src/cap/space.rs` — `SharedDmaInstall` record on `SharedInstall`, `SharedFrameObject.dma_binding` + accessors, the `sharedframe_dma_bind` door body, `sharedframe_map`'s bound consult/commit legs (`DmaMapping{iova=gpa, frame_ref, len=4096, R+W}` + `dma_ref_count`), `drop_shared_dma_record` on the install-sweep path (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `sharedframe_dma_bind` wrapper (implementation leg, non-watched). `docs/ring0/decisions/A-D1-3-SHAREDFRAME-DMA-BIND.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells (implemented-row enumeration, reserved-typed 5→4, `SYS_*` names 89→90 over 83 rows, dispatch member note) + §4 reserved-table row-79 removal + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — one additive served row on previously reserved row 79 (the kept `SYS_DEVICE_RESERVED_79` alias preserves the dual-name convention): a SharedFrame window bound into a DmaDomain makes every `SYS_SHAREDFRAME_MAP` commit also plant a domain-side `DmaMapping` (iova = installed GPA, R+W) plus the paired `dma_ref_count` — installs become DMA-visible under the domain's claim ledger; the window's unmap/destroy cascades release exactly the rows they planted, generation-exact. Door discipline: sf cap WRITE + domain cap WRITE (A16-D-5 — GRANT alone is never sufficient to mutate a domain); binding precedes installation; sticky binding — same-domain idempotent, different-live refuses, dead/recycled re-binds |
| w3-sharedframe-protect (A-D1-4 `SYS_SHAREDFRAME_PROTECT` — the SharedFrame protect door) | feat/w3-sharedframe-protect | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_PROTECT` `78` adjoined beside the kept `SYS_DEVICE_RESERVED_78` alias, plus the `//!` register-map row and the reserved-row note. `kernel/src/syscall/mod.rs` — the `SYS_SHAREDFRAME_PROTECT` dispatch arm adjoined (RDI=SharedFrame+WRITE, RSI=window `gpa_base`, RDX=new `FRAME_MAP_*` rights in / installs re-protected out) and the reserved alternation re-aimed `SYS_DEVICE_RESERVED_78/79` → `SYS_DEVICE_RESERVED_79` (arm+body membership drift; the refusal body is byte-identical). `kernel/src/cap/space.rs` — the `sharedframe_protect` door + `SharedInstall.gpa` + paired-record rewrite helpers (non-watched). `libveridian/src/syscalls.rs` — the `sharedframe_protect` wrapper (non-watched). `docs/ring0/decisions/A-D1-4-SHAREDFRAME-PROTECT.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` — §2 census, §4 reserved-table row-78 line removed, §7 `syscall_abi.rs` verdict cell, §12 count + the doc-hash row for this amendment | **§8 amendment** — the A-D1-1 named out-of-scope item consumed: row 78 leaves the typed reserved arm for a served demote-only door — tighten the rights of one window page's LIVE installs (write→read downgrade; widening refused before any PTE or record is touched); the consult/pending-shootdown legs are the A-D1-1 sweep verbatim; every other row's wire shape unchanged |
| w4-sharedframe-1gib-corr (F-W4SF1G-REV-1..5 corrective — leaf-sized bound-domain claim row, stale derive-bound comment, dispatch-census errata, production-latency disclosure, sidecar verbatim tails) | corr/w4-sharedframe-1gib | `docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md` — dispatch-census cell corrected to the live `arms = 82` figure and the production-**latent** backing gate disclosed (content sha256 drift). `docs/ring0/ABI-FREEZE-1.0.md` — this §13 errata row adjoined. `kernel/src/cap/space.rs` — bound-domain `DmaMapping.len` + overlap probe sized to the leaf extent; stale `≤1024`-page derive-bound comment re-aimed (kernel-internal, unwatched). `docs/tracku/W4_SHAREDFRAME_1GIB.md` + `kernel/logs/solo-integration/w4-sharedframe-1gib.cmd.txt` — lane-doc latency disclosure + corrective re-aims; sidecar census cell + verbatim gate tails. `docs/reviews/REVIEW_W4_SHAREDFRAME_1GIB.md` + `docs/tracku/CORR_W4_SHAREDFRAME_1GIB.md` — corrective addendum + corr lane doc (non-watched) | **§8 record-class errata** — zero wire-surface change. The ledger's first w4 census read now names the live dispatch figures `arms = 82`/`members = 84`: the prior record's 81-arm cell was copied forward from the w3 row (honest at that head) before the integrator's row-79 arm re-aim — this errata is filed ahead of the stale record, which stays verbatim (committed amendment rows are immutable under the gate). The gigantic leg's `size_bits == 30` backing gate is disclosed production-**latent**: no served door commits non-UC coverage from a >4 KiB frame — refusable but not yet installable outside the host model |
| w4-sharedframe-1gib (A-D1-5 SharedFrame 1 GiB-backed window installs — the A-D1-2 named out-of-scope item) | feat/w4-sharedframe-1gib | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SHAREDFRAME_MAP_1G` `1<<4` const rows adjoined beside `SHAREDFRAME_MAP_HUGE` (deliberately outside `FRAME_MAP_KNOWN_BITS` — sibling doors keep refusing bit 4; mutually exclusive with bit 3), `FRAME_1G_SIZE_BITS`/`FRAME_OBJECT_SIZE_BITS_1G` `30` const rows adjoined, the `SYS_SHAREDFRAME_MAP` + `SYS_SHAREDFRAME_DERIVE` doc rows re-aimed (`len_pages` bound `1024`→`524288`), `//!` A-D1-5 note adjoined. `kernel/src/syscall/mod.rs` — **unchanged** (the row-82 arm shape is stable; reserved row 67 untouched, no `SYS_SHAREDFRAME_MAP2`). `kernel/src/cap/space.rs` — `sharedframe_map`'s gigantic leg: 1 GiB-aligned window position + 262144-page extent inside the window + contiguous non-UC gmem resolution + live `FRAME_OBJECT_SIZE_BITS_1G` backing + one `map_gigantic_page` PDPT-PS leaf + the same paired `FrameMapping`/`SharedInstall` records keyed at the leaf base; `SHAREDFRAME_MAX_PAGES` `1024`→`524288`; `validate_retype_request`'s Frame arm admits `size_bits` `30` (kernel-internal, unwatched). `kernel/src/mm/vmm.rs` + `kernel/src/mm/address.rs` — `map_gigantic_page` PDPT-PS install + `GIGANTIC_PAGE_SIZE` + unconditional present-PDPTE refusals in `map_page_no_flush`/`map_huge_page` (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `sharedframe_derive`/`sharedframe_map` doc rows re-aimed (non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row re-scoped + Frame retype alphabet `12`→`12, 21, 30`. `docs/ring0/decisions/A-D1-5-SHAREDFRAME-1GIB-LEAVES.md` + the doc-hash row for this amendment | **§8 amendment** — a previously-refused `map_flags` bit gains defined semantics on served row 82, and the row-81 `len_pages` bound lifts `1024` → `524288`: set alone (mutually exclusive with bit 3), the map door installs ONE 1 GiB PDPT-PS leaf (map_gigantic_page) plus the dual records instead of one 4 KiB PTE, gated on 1 GiB-aligned gpa + vaddr, extent-in-window, contiguous non-UC committed backing, and a live 1 GiB `FrameObject`; flags absent ⇒ 4 KiB semantics byte-identical — dispatch census (`arms = 81`, `members = 84`) and every other row's wire shape unchanged |
| w5-sharedframe-nested-corr (F-W5SN-REV-1..4 corrective — R0_14 cluster-census re-derive, bound-gmem behavioral pin, typed source-miss verdict, PROTECT rights-inheritance correction) | corr/w5-sharedframe-nested | `docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md` — the PROTECT rights-inheritance overclaim corrected (PROTECT demotes installs, never `cap.rights`; a rights-narrowing follow-on is named residual) — content sha256 drift. `docs/ring0/ABI-FREEZE-1.0.md` — this §13 errata row adjoined. `kernel/src/cap/space.rs` — `src_cptr` lookup miss verdict `GmemNotFound` → `CapSpace("shared-frame src cap not found")`; the bound-gmem coverage fetch re-spelled let-else (kernel-internal, unwatched beyond the watched body hash). `docs/ring0/R0_14_TCB_STATEMENT.md` — `cap/` + `syscall/` cluster cells re-derived at live recount. `docs/tracku/W5_SHAREDFRAME_NESTED.md` + `docs/tracku/CORR_W5_SHAREDFRAME_NESTED.md` + `docs/reviews/REVIEW_W5_SHAREDFRAME_NESTED.md` + `kernel/tests/r01a-host/src/r_{w5,rev_w5,corr_w5}_sharedframe_nested.rs` + `kernel/tests/r01a-host/src/lib.rs` + `TRACK-U-NATIVE-USERLAND.md` + `kernel/logs/solo-integration/corr-w5-sharedframe-nested.cmd.txt` — lane-doc correction, corrective addendum, pins, ledger row, sidecar (non-watched) | **§8 record-class errata** — one refusal-class correction on served row 81: `src_cptr` lookup miss now reports the `CapSpace` family (`shared-frame src cap not found`) instead of conflating into `GmemNotFound`, matching the door's cap-resolution alphabet; `GmemNotFound` remains the bound-gmem miss class. No new doors, consts, or wire shapes — dispatch census (`arms = 82`, `members = 84`) unchanged |

| w5-sharedframe-nested (A-D1-6 SharedFrame nested window delegation — the second A-D1-1 named residual) | feat/w5-sharedframe-nested | `kernel/src/cap/space.rs` — `sharedframe_derive`'s source gate admits `CapType::GuestMemory | CapType::SharedFrame` under GRANT: the SharedFrame leg re-binds the parent's bound gmem verbatim (`gmem_handle()` generation-exact), re-checks the bound gmem live via `slot_matches_handle`, confines the child inside the parent's `[gpa_base, gpa_end)`, runs the committed-coverage loop against the re-bound gmem's CURRENT table, and derives the CDT edge off the source cap (revocation cascades gmem → window → nested window); refusal strings re-aimed (kernel-internal, unwatched beyond the watched body hash). `kernel/src/syscall/mod.rs` — arm comment re-aimed only (body byte-identical). `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` — row-81 doc rows re-aimed (`gmem/sf_cptr`), `//!` A-D1-6 note adjoined (doc drift only, const rows unchanged). `libveridian/src/syscalls.rs` — `sharedframe_derive` arg `gmem_cptr` → `src_cptr` + doc re-aim (non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row re-scoped. `docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md` + the doc-hash row for this amendment | **§8 amendment** — a field-value/authority extension on served row 81: RDI's source-cptr type alphabet gains `SharedFrame` (previously a `CapSpace` refusal — every pre-amendment wire shape interprets identically): a GRANT-held window delegates a sub-window confined inside its span, re-binding its bound gmem and hanging its CDT edge off the window cap. True L2 nested gmem (no gmem→gmem interval kind, `hpa_base` is raw phys, no L2-capable VM door) and EPT/NPT-side shadow sharing stay deferred — named honestly in A-D1-6 — dispatch census (`arms = 82`, `members = 84`) and every other row's wire shape unchanged |
| w5-sharedframe-uc-iomem (A-D1-7 SharedFrame UC/IoMem-backed window pages — the A-D1-1 named deferred residual) | feat/w5-sharedframe-uc-iomem | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — **doc rows only**: the `SYS_SHAREDFRAME_DERIVE`/`_MAP` rows' prose names class-blind coverage + the UC leaf attribute, the `//!` amendment note adjoins A-D1-7; every const, arm, and wire-shape cell byte-identical. `kernel/src/cap/space.rs` — `SharedInstall.uc`, the class-blind derive sweep, the `(hpa, uc)` resolver + uniform-type huge conjunct, the UC/WC PTE attribute leg, protect's per-install memory-type re-derivation (non-watched). `kernel/src/mm/vmm.rs` — `PageFlags::PAT_LARGE` `1<<12` (non-watched). `kernel/tests/r01a-host/src/lib.rs` — model: `map_huge_page` records leaf flags into `TRANSLATION_FLAGS`, `reprotect_page_expect` gained the huge-leaf arm matching production's PS-leaf legs (non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — cap-type row 12 + Deferred cell re-scoped. `docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md` adjoined; the doc-hash row for this amendment | **§8 amendment** — semantic widening on served row 82 with zero wire-shape change: a committed UC interval (a claim-minted IoMem leaf, A-32-1) satisfies the window's coverage/resolution consults, and the committed PTE carries the device-memory attribute — PWT|PCD by default, the PAT select under `FRAME_MAP_WC` (bit 7 on a 4 KiB leaf, `PAT_LARGE` bit 12 on a PDE) — the row-30 MMIO precedent verbatim; the frame-registry phys_base+size_bits identity is class-blind so UC coverage without live backing refuses identically; the A-D1-1 'UC/IoMem-backed pages' residual closes while every refusal shape and every other row's wire shape is unchanged |
| w5-sharedframe-uc-iomem-corr (F-W5UC-REV-1..4 corrective — protect leaf-size select keys on backing granularity, UC install refused on DMA-bound windows, UC arm extended to gigantic leaves, nested-layer naming removed) | corr/w5-sharedframe-uc-iomem | `kernel/src/cap/space.rs` — `sharedframe_protect`'s UC/WC leaf-size select keys on the backing object's `size_bits` (`PAT_LARGE` when ≠ `FRAME_OBJECT_SIZE_BITS_4K`) instead of the stored `map_flags` (rewritten through `FRAME_MAP_KNOWN_BITS`, which drops the door-scoped leaf-size flags); `sharedframe_map` refuses a UC install on a DMA-bound window before any record commits and arms `PAT_LARGE` for both PS leaf sizes (huge and gigantic alike) (kernel-internal, unwatched). `docs/ring0/decisions/A-D1-7-SHAREDFRAME-UC-IOMEM.md` — false `SHAREDFRAME_MAP_GIANT` symbol corrected to `SHAREDFRAME_MAP_1G`, the bound-window refusal + gigantic composition + the stored-granularity protect select documented (content sha256 drift). `docs/ring0/ABI-FREEZE-1.0.md` — this §13 errata row adjoined. `docs/tracku/W5_SHAREDFRAME_UC_IOMEM.md` + `kernel/logs/solo-integration/corr-w5-sharedframe-uc-iomem.cmd.txt` + `docs/reviews/REVIEW_W5_SHAREDFRAME_UC_IOMEM.md` + `docs/tracku/CORR_W5_SHAREDFRAME_UC_IOMEM.md` — lane-doc status, sidecar verbatim gate tails, corrective addendum, corr lane doc (non-watched) | **§8 record-class errata** — zero wire-surface change. Every touched cell is kernel-internal or doc text: the corrected leaf-size select and the bound-window refusal land pre-commit inside the same refusal classes (`InvalidMapping`), and the gigantic UC arm makes `PAT_LARGE` consistent with the row-30 MMIO precedent the amendment already names — no row's register map, return contract, error class, or flag alphabet moves |
| w6-sf-dma-program (A-D1-8 `SYS_SHAREDFRAME_DMA_PROGRAM` — the A-D1-3 named out-of-scope item: "a follow-on slice wires the context-table programming door") | feat/w6-sf-dma-program | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_DMA_PROGRAM` `84` adjoined past the SharedFrame const block (const rows + `//!` register-map row + the A-D1-8 note). `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body` row (`SYS_SHAREDFRAME_DMA_PROGRAM` → `space.sharedframe_dma_program`, RDI=sf cptr + WRITE, RSI=VirtioDevice cptr + READ keyed the `SYS_DMA_ATTACH_DEVICE`@64 way, RDX=0 reserved-in / installs-programmed out) in `_`-arm space; `match`-site count unchanged. `kernel/src/cap/space.rs` — `SharedFrameObject.dma_programmed_device` + accessors + rebind-clear, the `sharedframe_dma_program` door's production/parked/test-model arms, `sharedframe_map`'s narrowed stamped-domain consult (stamped AND unprogrammed refuses) + commit-leg SLPT twin plant, `drop_shared_dma_record` and `dma_domain_unmap` twin drains (kernel-internal, unwatched). `kernel/src/iommu/mod.rs` — `authorize_domain_iova_span` adjoined (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `sharedframe_dma_program` wrapper (implementation leg, non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row re-scoped (row 84 named; `84+` → `85+`). `docs/ring0/decisions/A-D1-8-SHAREDFRAME-DMA-PROGRAM.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells (implemented-row enumeration names row 84, six→seven more implemented rows, `SYS_*` names 93→94 over 84→85 rows, the `_`-arm note re-aims `≥84`/`78–83` → `≥85`/`78–84`, dispatch member paragraphs 84→85, the lineage paragraph gains the A-D1-8 boundary), §12 count 84→85 + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — one additive served row at 84 out of the `_` arm's previously undeclared space (no reserved row consumed; 67–69 unchanged): a dma-bound SharedFrame window whose bound domain is DID-stamped and whose named VirtioDevice carries that DID's live assignment wires down onto hardware — the door extends the domain's bound authority by the window's span, plants every live install's `iova = gpa → hpa` second-level row at the install's effective perms, and re-programs the device's context-table slot under the domain (`attach_and_program_device`'s same-domain re-point); the window records the device so later installs plant their SLPT twin at commit and the unmap/destroy cascades drain it — idempotent re-program (`AlreadyMapped` reads as planted), unbound → `SYS_ERR_DMA_DENIED`, unstamped/not(`iommu-program`) → `SYS_ERR_DMA_UNSUPPORTED`; every other row's wire shape unchanged |
| w6-gmem-large-map (A-D1-9 SharedFrame leaf backing through the served door — the A-D1-5 'production-latent' residual) | impl/w6-gmem-large-map | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_GMEM_MAP_RANGE` doc rows re-aimed (the leaf arm + its refusal rows + leaf-aligned gpa wording; doc drift only). `kernel/src/syscall/mod.rs` — comment-only re-aim inside the row-73 arm (`body SYS_GMEM_MAP_RANGE` sha256 stable). `kernel/src/cap/space.rs` — `gmem_map_range`'s leaf arm (head-granule peek, span-bound split, per-slot gate battery verbatim, leaf gates, `map_leaf` dispatch) (kernel-internal, unwatched). `kernel/src/vm.rs` — `GuestMemoryObject::map_leaf` + `unmap_range_reverse`'s leaf-unit sweep (kernel-internal, unwatched). `docs/ring0/decisions/A-D1-9-GMEM-MAP-RANGE-LARGE.md` + the doc-hash row for this amendment | **§8 amendment** — a previously-refused input class gains defined semantics on served row 73: a head window slot holding a 2 MiB / 1 GiB `Frame` cap IS the whole commit — one 512- / 262144-page WB leaf interval (`map_leaf`), `Ok(run_pages)` in RDX; the `page_count` vs window-slots span bound applies to the 4 KiB arm only. Same seven scalars, same RAX/RDX contract, same refusal alphabet (a refused→refused ordering swap inside the refused set disclosed in the amendment); dispatch census (`arms = 82`, `members = 84`) and every other row's wire shape unchanged |
| w7-iommu-multi-device (A-D1-11 `SYS_SHAREDFRAME_DMA_PROGRAM` bound device-set — the §8 deferred-cell "multi-device programming" item, the A-D1-8 named out-of-scope residual) | impl/w7-iommu-multi-device | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — the `SYS_SHAREDFRAME_DMA_PROGRAM` doc rows re-aimed (anchor member + device-set coverage, not-transactional member refusal; doc drift only, every const row byte-identical), the `//!` A-D1-11 note adjoined on the shared twin. `kernel/src/syscall/mod.rs` — the row-84 arm comment re-aimed (`body SYS_SHAREDFRAME_DMA_PROGRAM` sha256 stable; `match`-site count unchanged). `kernel/src/cap/space.rs` — `SharedFrameObject.dma_programmed_device` widened to `dma_programmed_devices` (`[Option<u32>; MAX_DMA_PROGRAMMED_DEVICES]`, bound = the VirtIO handoff table's membership bound) + accessors + rebind-clear, the `sharedframe_dma_program` door's production arm enumerating `iommu::assigned_devices(did)` and running `attach_and_program_device` per member (records-first set-capacity refusal, fail-closed member semantics, whole-set stamp), its `cfg(test)` mirror sweeping stamped handoff entries plus the anchor, `sharedframe_map`'s commit-leg twin plant + claim-fail drain consult, `narrow_shared_dma_claim`'s re-plant leg iterating the recorded set, `pack_dma_device_bdf`/`unpack_dma_device_bdf` (kernel-internal, unwatched). `kernel/src/iommu/mod.rs` — `assigned_devices` adjoined (kernel-internal, unwatched). `kernel/src/virtio/handoff.rs` — `devices_in_iommu_domain` (the `cfg(test)` model enumeration, non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the Deferred cell re-scoped (the multi-device residual consumed). `docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — the §2 lineage paragraph gains the A-D1-11 boundary (census cells verbatim) + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — a defined-coverage widening on served row 84 with zero wire-shape change: RSI names the anchor member (cap/liveness/`assignment_domain` gates verbatim) and the door programs EVERY device carrying the bound DID's live assignment — `attach_and_program_device`'s same-domain re-point per member — stamping the bounded set only after every member succeeded; a member's refusal fails the door typed with the set left un-stamped (not transactional; the idempotent re-run completes the remaining members); the map/narrow twins iterate the recorded set through the first still-assigned member and fail closed when none live. Same registers, same RAX/RDX contract, same refusal alphabet — dispatch census (`arms = 85`, `members = 85`, `SYS_*` names = 94) and every other row's wire shape unchanged |

| w6-dma-bind-perms (A-D1-10 SharedFrame DMA-bind rights word — the A-D1-3 named 'rights-tunable bind arg' residual) | impl/w6-dma-bind-perms | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — the `//!` register-map row-79 RDX cell `—` → `bind_perms`, the `SYS_SHAREDFRAME_DMA_BIND` const-row doc re-aimed, the `//!` A-D1-10 amendment note adjoined (doc-cell drift only — every const, arm, and wire-shape cell byte-identical). `kernel/src/syscall/mod.rs` — the `SYS_SHAREDFRAME_DMA_BIND` dispatch arm passes `frame.rdx` into `space.sharedframe_dma_bind` (the arm body hash drifts; census `arms = 82`, `members = 84` unchanged). `kernel/src/cap/space.rs` — `SharedFrameObject.dma_bind_perms` + `bind_dma_domain(domain, perms)` + `update_install_dma`; `sharedframe_dma_bind`'s out-of-mask refusal + same-domain narrow-only re-bind; `sharedframe_map`'s ceiling-narrowed plant + empty-row pre-commit refusal; `update_shared_install_flags`' protect-lockstep row narrowing (kernel-internal, unwatched beyond the watched body hash). `libveridian/src/syscalls.rs` — `sharedframe_dma_bind` gains the `bind_perms` arg wired into RDX (non-watched). `docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md` adjoined; the doc-hash row for this amendment | **§8 amendment** — a previously-ignored arg cell becomes defined on served row 79 (`bind_perms`: domain-visibility rights word over `DMA_PERM_READ | DMA_PERM_WRITE`; 0 = unrestricted pre-amendment semantics verbatim, nonzero narrows each planted row to `install_perms & bind_perms` — pure narrowing; out-of-mask bits refuse; empty effective row refuses pre-commit; same-domain strict-subset re-bind re-stamps, widening/disjoint refuses; protect demotes narrow the planted row in lockstep) — every other row's wire shape unchanged |
| w7-sf-dma-unbind (A-D1-9 `SYS_SHAREDFRAME_DMA_UNBIND` — the lifecycle counterpart to row 84's `SYS_SHAREDFRAME_DMA_PROGRAM`) | feat/w7-sf-dma-unbind | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_DMA_UNBIND` `85` adjoined past `SYS_SHAREDFRAME_DMA_PROGRAM` (const rows + `//!` register-map row + the A-D1-9 note). `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body` row (`SYS_SHAREDFRAME_DMA_UNBIND` → `space.sharedframe_dma_unbind`, RDI=sf cptr + WRITE, RSI=0 reserved — the window's recorded device is the program provenance, no selector re-resolves at teardown — RDX=0 reserved-in / installs-drained out) in `_`-arm space; `match`-site count unchanged. `kernel/src/cap/space.rs` — `SharedFrameObject::clear_dma_programmed` + the `sharedframe_dma_unbind` door's production/parked/test-model arms (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `sharedframe_dma_unbind` wrapper (implementation leg, non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row re-scoped (row 85 named; `85+` → `86+`). `docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells (implemented-row enumeration names row 85, seven→eight more implemented rows, `SYS_*` names 94→95 over 85→86 rows, the `_`-arm note re-aims `≥85`/`78–84` → `≥86`/`78–85`, dispatch member paragraphs 85→86, the lineage paragraph gains the A-D1-9 boundary), §12 count 85→86 + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — one additive served row at 85 out of the `_` arm's previously undeclared space (no reserved row consumed; 67–69 unchanged): a dma-bound SharedFrame window whose bound domain is live and DID-stamped drains every live install's SLPT twin off the domain (drain-by-record — the claim tuple is the removal key; an absent twin is a no-op) and clears the window's recorded device LAST under the hold — F-IOMMU-1-3's stamped-domain install refusal re-arms verbatim — idempotent (an unprogrammed window returns 0 drained; a re-run after a mid-door refusal completes the drain); the claim-ledger rows, the authorized iova span (append-only, no deauthorize exists), and the device↔domain attachment stay — the binding's, the domain's, and the attach/detach pair's lifecycles, not this door's — unbound → `SYS_ERR_DMA_DENIED`, unstamped/not(`iommu-program`) → `SYS_ERR_DMA_UNSUPPORTED`; every other row's wire shape unchanged |
| corr-w7-sf-dma-unbind (F-W7DU-REV-1/2 corrective — RDX reserved-in validated at the row-85 dispatch arm, cfg(test) drain counts via the live claim ledger) | corr/w7-sf-dma-unbind | `kernel/src/syscall/mod.rs` — the `SYS_SHAREDFRAME_DMA_UNBIND` dispatch arm now passes `frame.rdx` into `space.sharedframe_dma_unbind` (the arm body hash drifts; census `arms = 84`, `members = 86` unchanged). `kernel/src/cap/space.rs` — the `sharedframe_dma_unbind` door's signature gains `reserved_in: u64` validated `!= 0 → InvalidArgument` in every gated arm (production + `cfg(test)` mirror) before any consult; the test arm's drain count consults the bound domain's live `mappings` ledger (kernel-internal, unwatched). `docs/reviews/REVIEW_W7_SF_DMA_UNBIND.md` + `docs/tracku/CORR_W7_SF_DMA_UNBIND.md` + `kernel/logs/solo-integration/corr-w7-sf-dma-unbind.cmd.txt` — corrective addendum + corr lane doc + sidecar verbatim gate tails (non-watched) | **§8 record-class corrective** — the row-85 register map is unchanged and no cell moves: `RDX = 0 reserved-in / installs-drained out` was documented on this row at A-D1-9 and is now enforced where it was previously unvalidated — a nonzero reserved-in word that the wire text already declared reserved refuses `InvalidArgument` (the refusal a nonzero reserved arg takes on every gated row). The drain/out contract, error alphabet, and every other row's wire shape are byte-identical |


| w8-dma-bind-widen (A-D1-12 `SYS_SHAREDFRAME_DMA_WIDEN` — the A-D1-10 named out-of-scope residual: "Widening a bound window's domain visibility on a live binding — refused by design") | impl/w8-dma-bind-widen | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_SHAREDFRAME_DMA_WIDEN` `86` adjoined past `SYS_SHAREDFRAME_DMA_PROGRAM` (const rows + `//!` register-map row + the `//!` A-D1-12 note on the shared twin); row 85 stays undeclared (named for the unbind chain). `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body` row (`SYS_SHAREDFRAME_DMA_WIDEN` → `space.sharedframe_dma_widen`, RDI=sf cptr + WRITE, RSI=`widen_perms`, RDX=0 reserved-in / installs-replanted out) in `_`-arm space; `match`-site count unchanged. `kernel/src/cap/space.rs` — the `sharedframe_dma_widen` door: the cap/binding gate battery, the effective-mask widen-only compare, the records-first ceiling re-stamp, the per-install record + claim-row lockstep rewrite, and the gated SLPT drain+replant through the recorded device-set (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `sharedframe_dma_widen` wrapper (non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the Deferred cell re-scoped ("rights widening" consumed; reserved `85+` → `85, 87+`). `docs/ring0/decisions/A-D1-12-SHAREDFRAME-DMA-WIDEN.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells (implemented-row enumeration names row 86, seven→eight more implemented rows, `SYS_*` names 94→95 over 85→86 rows, the `_`-arm note re-aims `≥85` → `85, ≥87`, dispatch member paragraphs 85→86, the lineage paragraph gains the A-D1-12 boundary), §12 count 85→86 + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — one additive served row at 86 out of the `_` arm's previously undeclared space (no reserved row consumed; 67–69 unchanged): a dma-bound window's domain-visibility ceiling widens on its live binding — widen-only compare over effective masks (`0 ≡ R | W`; identical ⇒ `Ok(0)`, narrowing/disjoint refuses records-first), the ceiling re-stamps before any row moves, every live install's claim row + window record widen in lockstep to `install_perms & widen_perms` (the install's post-demote rights still cap the row), and the SLPT twin drains + replants through the recorded device-set in the same hold — every other row's wire shape unchanged |

| corr-w8-dma-bind-widen (F-W8DBW-REV-1 corrective — the row-86 RDX installs-replanted count gated on `row_found`) | corr/w8-dma-bind-widen | `kernel/src/syscall/mod.rs` — the merged tip's dispatch census re-derived `arms = 84 → 85` / `members = 86 → 87` (the union's `SYS_SHAREDFRAME_DMA_UNBIND` + `SYS_SHAREDFRAME_DMA_WIDEN` arms both live — dense 0…86 — no arm/body row moves; the w8 + unbind chains' own amendments already name their adjoins). `kernel/src/cap/space.rs` — `sharedframe_dma_widen`'s `replanted += 1` gated on `row_found`: the RDX installs-replanted out-count now claims only claim rows actually moved (the `row_found == false` path — ledger tuple absent or domain object missing — answers `0`; kernel-internal, unwatched). the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells + the §12 member count re-derived at the merged dense-0…86 tip (96 `SYS_*` names over 87 rows; `86` → `87` dispatch arm-pattern members; §2/§12 doc-hash drift). `docs/reviews/REVIEW_W8_DMA_BIND_WIDEN.md` + `docs/tracku/CORR_W8_DMA_BIND_WIDEN.md` + `kernel/logs/solo-integration/corr-w8-dma-bind-widen.cmd.txt` — corrective addendum + corr lane doc + sidecar verbatim gate tails (non-watched) | **§8 record-class corrective** — the row-86 register map is unchanged and no cell moves: `RDX = installs replanted` was always the recorded contract and now counts only the ledger rows the exact-tuple `find` actually moves; the wire shape, error alphabet, and every other row's cells are byte-identical |
| exp-irq (A-EXP-IRQ-1 `SYS_IRQ_CONTROL` — the capability-governed IrqHandler mint+bind door for IOAPIC lines) | exp/irq-notification | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — `SYS_IRQ_CONTROL` `87` adjoined past `SYS_SHAREDFRAME_DMA_WIDEN` (const rows + `//!` register-map row); `SYS_ERR_IRQ_VECTOR`, `SYS_ERR_IRQ_DENIED`, `SYS_ERR_IRQ_BOUND`, `SYS_ERR_IRQ_BADGE` `MAX-20..23` adjoined past `SYS_ERR_IPC_CANCELLED`; `LAPSE_BAND_FLOOR` re-pointed to `SYS_ERR_IRQ_BADGE` on both twins. `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/`body` row (`SYS_IRQ_CONTROL` → `space.irq_control`, RDI=control cptr, RSI=vector, RDX=notif cptr, R10=badge, R9=out_slot; reap before `CAP_SPACE`) in `_`-arm space; `match`-site count unchanged. `kernel/src/cap/space.rs` — `IrqControlError` + the `irq_control` door (gate battery → dedupe/insert under `BOUND_INTERRUPTS` → gated RTE program → CDT-child mint + authored propagation → claim-leg `bind_cap` → `unwind_irq_control_binding` on post-insert failure) (kernel-internal, unwatched). `kernel/src/arch/x86_64/idt.rs` — 104 `isr_no_error` stubs 48..=151, `irq_stubs` 16→120, dispatch arm `33..=47`→`33..=151` (kernel-internal, unwatched). `libveridian/src/syscalls.rs` — `irq_control` wrapper (non-watched). `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — §2 error rows `MAX-20..23` + free band `MAX-19`→`MAX-24`; §3.6 note 16 + §3.8 row-87 entry; §7 bullet; Deferred-cell reserved `87+`→`88+`/`MAX-19+`→`MAX-24+`; recorded-amendments bullet. `docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md` adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2 census cells (implemented-row enumeration names row 87, nine→ten more implemented rows, `SYS_*` names 96→97 over 87→88 rows, the `_`-arm note re-aims `≥87`→`≥88`/`78–86`→`78–87`, dispatch member paragraphs 87→88, the lineage paragraph gains the A-EXP-IRQ-1 boundary), §12 count 87→88 + this §13 record row and the doc-hash rows for this amendment | **§8 amendment** — one additive served row at 87 out of the `_` arm's previously undeclared space (no reserved row consumed; 67–69 unchanged) + a four-code `SYS_ERR_IRQ_*` band at `MAX-20..23` + the `LAPSE_BAND_FLOOR` re-point (classification bound, not a wire value): the door mints the per-line IrqHandler — the existing `Interrupt` discriminant, no new `CapType` — under Interrupt-cap-with-GRANT authority covering `line = vector − 32`, binds it to a Notification+WRITE with the badge stamped at bind (the ISR ORs only the recorded badge), installs masked, and leaves re-arm to the unchanged `SYS_IRQ_ACK`; servable vectors 33..=151 only — exceptions <32, the LAPIC timer 32, the MSI band 152..=167, unrouted 168..=249, the kernel IPI cluster 250..=254, and spurious 255 all refuse `SYS_ERR_IRQ_VECTOR`; every other row's wire shape unchanged |


*Normative anchors: `kernel/src/syscall/mod.rs` (dispatch),
`kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` (twins),
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (contract),
`docs/ring0/ABI_POLICY.md` (policy), `PLAN-PHASE40.md` (rulings),
`docs/audits/AUDIT-BRIEF-PHASE40-40.1.md` (census).*
