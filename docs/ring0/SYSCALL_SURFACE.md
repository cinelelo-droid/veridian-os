# Syscall surface inventory

> Lane-12 audit (syscall-e2e), 2026-10-14. Scope: every syscall number
> defined in `kernel/src/syscall/abi.rs` and its dispatch arm in
> `kernel/src/syscall/mod.rs`. Statuses: **IMPLEMENTED** (real logic),
> **TYPED-STUB** (dispatched, returns a defined typed error — never
> silent success / panic), **RESERVED** (allocated number, no verb),
> **FEATURE-GATED** (handler compiled only with the named feature;
> otherwise falls to the `_` arm → `u64::MAX` + log).

## Dispatch guarantees (post-audit)

- Unknown / unallocated numbers → `u64::MAX` + `[SYSCALL] Unknown syscall` log.
- 68 (`SYS_DMA_DOMAIN_INVALIDATE`) / 69 (`SYS_DMA_DEVICE_QUIESCE`) are
  implemented per `DMA_DETACH_REPOINT_CONTRACT.md` §5 — hardware proof
  first, bookkeeping never mutates ahead of it (fail-closed).
- All CPtr arguments resolve generation-exact under `CAP_SPACE` (REV-01).
- Scalar narrowing args (`u8`/`u16`/`u32`) are `try_from`-checked, never
  `as`-truncated (Lane-12 fix; see §VM family below and the
  `u16`/`u8` virtio operands under `pci-program`).
- Bitmask operands may still mask deliberately where masking *is* the
  type contract — `SYS_CNODE_MINT` rights go through
  `CapRights::from_bits` (∩ `ALL`, `0x1F`); out-of-mask bits are inert
  and can only reduce, never widen, the granted rights.
- Cap-internal `object_ref` range fields (IoPort `start`/`end`,
  Interrupt `irq`) are extracted by mask+cast that is lossless under the
  `Capability::mint` containment invariant (child range ⊆ parent; roots
  are `0..=0xFFFF` IoPort / `0..=0xFF` Interrupt; neither type is
  retypable). These are audited as legitimately-masked, not fail-open.
- Feature-gated arms compile out cleanly to the unknown-number path.
- Feature-gated code must still COMPILE under its feature — it is
  dead to default builds, so drift there is invisible without a check.
  `r01b-runtime-ipc` is pinned: `bash tools/check-r01b-runtime-ipc.sh`
  (= `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features r01b-runtime-ipc`). The r01b3_trace::event signature
  (`&Capability`, post-REV-01) is additionally source-pinned in
  r01a-host::lane12_syscall_dispatch.

## Core families (0–49)

| # | Name | Status | Input validation notes |
|---|------|--------|------------------------|
| 0 | SYS_YIELD | IMPLEMENTED | — |
| 1 | SYS_SEND | IMPLEMENTED | typed cptr, R15 µs timeout; R0.1B.3 fault-arm hook (`r01b-runtime-ipc`) narrows the fault point via `narrow_arg::<u8>` — was `rsi as u8` (0x101 armed valid point 1) |
| 2 | SYS_RECV | IMPLEMENTED | R14 out-ptr contract (L12, prev. task) |
| 3 | SYS_RETYPE | IMPLEMENTED | cap type decode rejects >u8 |
| 4 | SYS_PRINT | IMPLEMENTED | test verb |
| 5 | SYS_THREAD_ID | IMPLEMENTED | — |
| 6 | SYS_THREAD_ARG0 | IMPLEMENTED | — |
| 7–23 | CNODE_* / MINT / MOVE / REVOKE | IMPLEMENTED | CDT-validated; REVOKE may return `SYS_ERR_RECLAIM_RETAINED`; MINT rights are a deliberately-masked bitmask (`CapRights::from_bits` ∩ `ALL`, L12) |
| 8–10 | FRAME_MAP / UNMAP / PROTECT | IMPLEMENTED | known-bits mask, W^X, rights amplification blocked |
| 11 | CSPACE_ROOT_RADIX | IMPLEMENTED | — |
| 12–20 | TCB_* | IMPLEMENTED | target-isolation gate (REVOKE for cross-root) |
| 24–25 | SIGNAL / WAIT | IMPLEMENTED | notification cap |
| 26–28 | TCB fault verbs | IMPLEMENTED | patch-bits mask, user RFLAGS mask |
| 29–30 | VSPACE_CREATE / MAP_FRAME | IMPLEMENTED | 47-bit user range, ownership or TCB-WRITE gate |
| 31 | IOPORT_ENABLE | IMPLEMENTED | IoPort cap ranges; `object_ref` start/end extracted by `& 0xFFFF` field casts — lossless, ranges ⊆ root `0..=0xFFFF` by mint containment (legit-masked, L12) |
| 32 | INTERRUPT_BIND | IMPLEMENTED | full-cap binding (REV-01); `irq` = low `object_ref` field, `as u8` lossless under mint-containment invariant (caps ⊆ root `0..=0xFF`, not retypable); `irq_in_range` bounds to I/O APIC |
| 33–34 | CALL / REPLY_RECV | IMPLEMENTED | IPC + timeout |
| 35 | POLICY_INJECT | IMPLEMENTED | Policy cap WRITE + rules-window copyin (canonical/mapped/fixed-size) + caller-root target scope — cross-root needs REVOKE on the Policy token (L14-F1) |
| 36 | IRQ_ACK | IMPLEMENTED | same `object_ref` irq extraction as INTERRUPT_BIND (mint-invariant bounded); `irq_in_range` bound |
| 37–38 | TCB_MIGRATE / SET_AFFINITY | IMPLEMENTED | cpu index bounds + caller-root target scope — MIGRATE gates on the Policy token (REVOKE for cross-root, L14-F2); SET_AFFINITY on a Tcb WRITE cap (REVOKE for cross-root) |
| 39 | VSPACE_MAP_ANON | FEATURE-GATED `vspace-map-anon` (dev concession) | canonical-top bound, atomic rollback; **map_flags masked by `MAP_ANON_KNOWN_BITS` (WRITE|EXEC only — WC is MMIO-only) — unknown bits rejected, not dropped (L12)**; off → `u64::MAX` + log |
| 40–47 | VIRTIO_* | FEATURE-GATED `virtio` (+`pci-program` for MMIO paths) | WRITE/READ cap + active-device gate; **queue idx/size `narrow_arg::<u16>`, status `narrow_arg::<u8>` (were `as` truncations — L12)**; see flag below |
| 48 | VIRTIO_ROUNDTRIP_RESULT | FEATURE-GATED `virtio` + `pci-program` | — |
| 49 | PROCESS_EXIT | IMPLEMENTED | never returns on success |

## R0.5 virtualization family (50–59)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 50 | SYS_VM_CREATE | IMPLEMENTED | authority grant WRITE + CDT valid; hint via `probe_backend` (`InvalidHint`); dest slot `usize::try_from`; full rollback on failure |
| 51 | SYS_VCPU_CREATE | IMPLEMENTED | Vm cap WRITE + CDT; table/registry capacity fail-closed; rights ≤ Vm cap (A-19-4) |
| 52 | SYS_VCPU_RUN | IMPLEMENTED | Vcpu cap WRITE + CDT; runner latch; exit in RDX/R8/R9 |
| 53 | SYS_VCPU_PAUSE | IMPLEMENTED | Vcpu cap WRITE + CDT; dying-latch refusal |
| 54 | SYS_GMEM_MAP | IMPLEMENTED | Gmem+Frame caps WRITE + CDT; 4 KiB frame only; GPA aligned, no dup; perms reserved-bits rejected both in `gmap_perms_from_bits` and `map_4k` |
| 55 | SYS_GMEM_UNMAP | IMPLEMENTED | Gmem cap WRITE; GPA aligned + mapping exists |
| 56 | SYS_VM_INJECT_INTERRUPT | IMPLEMENTED | Vm cap WRITE + CDT; **vector now `narrow_arg::<u8>` — >0xFF → `SYS_ERR_VM_INVALID` (was `as u8` truncation)** |
| 57 | SYS_VM_SET_MSR_INTERCEPT | IMPLEMENTED | Vm cap WRITE + CDT; **msr `narrow_arg::<u32>`, flags `narrow_arg::<u8>` (were `as` truncations)**; flags mask + R/W required; real backends → typed `UnsupportedBackendFeature` |
| 58 | SYS_VM_SET_IO_INTERCEPT | IMPLEMENTED | Vm cap WRITE + CDT; **port `narrow_arg::<u16>`, flags `narrow_arg::<u8>`**; size ∈ {1,2,4}, port+size ≤ 0x10000; real backends → typed unsupported |
| 59 | SYS_VM_DERIVE_GMEM | IMPLEMENTED | Vm cap GRANT + CDT; rights ≤ Vm cap |

## R0.6 DMA-domain family (60–69)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 60 | SYS_DMA_DOMAIN_CREATE | IMPLEMENTED | VirtioDevice-authority or Vm cap WRITE + CDT; registry capacity; rollback |
| 61 | SYS_DMA_DOMAIN_QUIESCE | IMPLEMENTED | domain cap WRITE; lifecycle gate (attached device → Quarantined, fail-closed) |
| 62 | SYS_DMA_MAP | IMPLEMENTED | domain WRITE + Frame cap; perms `u8::try_from` + known-bits + no amplification; IOVA/len page-aligned, overflow-checked, ≤ frame size, no overlap |
| 63 | SYS_DMA_UNMAP | IMPLEMENTED | domain WRITE; exact (iova,len) mapping required; ref-count decrement |
| 64 | SYS_DMA_ATTACH_DEVICE | TYPED-STUB | cap-gated; **production returns `SYS_ERR_DMA_UNSUPPORTED`** (full model only under test profile — A-17 broker/IR not in this build) |
| 65 | SYS_DMA_DETACH_DEVICE | TYPED-STUB | same — `SYS_ERR_DMA_UNSUPPORTED` |
| 66 | SYS_DMA_DOMAIN_GETFAULT | IMPLEMENTED | domain cap READ; fault fields → RSI/RDX/R10; none → `u64::MAX` |
| 67 | SYS_DMA_DOMAIN_BIND_NOTIFICATION | IMPLEMENTED | domain cap WRITE + Notification cap WRITE (signal-authority right); both cptrs resolve in the caller's CSpace (owner scope); stores the generation-exact `ObjectHandle` of the live instance (R-16-D); re-bind replaces, dead binding released by fault path |
| 68 | SYS_DMA_DOMAIN_INVALIDATE | IMPLEMENTED | domain cap WRITE; generation-exact domain in GuestCandidate with bound authority; IOVA/len nonzero, page-aligned, overflow- and domain-coverage-checked; materialized IOMMU domain required; every fallible check precedes any backend call — no bookkeeping mutation on this verb at all. Intel: domain-selective IOTLB invalidate (IIRG=0b10, DID[47:32], ECAP drain bits) + bounded poll; AMD-Vi: ranged `INVALIDATE_IOMMU_PAGES` (S=0) for short ranges, whole-domain (S=1) otherwise + completion wait. No covering unit / unproven unit state → `SYS_ERR_DMA_UNSUPPORTED`; timeout → `SYS_ERR_DMA_INVALID` |
| 69 | SYS_DMA_DEVICE_QUIESCE | IMPLEMENTED | VirtioDevice cap WRITE + live handoff entry + live domain-scoped attachment record (token+generation exact); ordering pinned: transport/device stop → disarm all armed queues → drain pending IOMMU fault/event records → only then bookkeeping may change. No quiesce primitive / unproven drain → `SYS_ERR_DMA_UNSUPPORTED`; stale device/domain caps → typed stale; missing attachment → `SYS_ERR_DMA_INVALID`; on any refusal, active state, queue records, DMA window, and attachment stay authoritative |

## Flags for other lanes (observed, not fixed — ownership)

- **L08 (virtio):** `SYS_VIRTIO_{SETUP_QUEUE,NOTIFY,READ_ISR,GET_STATUS,SET_STATUS}`
  return `0` when `virtio` is on but `pci-program` is off — silent
  success on a dead path. (The `as u16`/`as u8` operand truncation in
  the `pci-program` paths is now fail-closed `narrow_arg` — Lane-12.)
- **L16 (iommu):** `SYS_VIRTIO_DMA_UNMAP` on the software-only arm
  retires the recorded window — the record IS the authoritative
  translation state there (removal is the invalidation, G-19-2).
  Under `iommu-program` the IOMMU unmap + IOTLB flush must succeed
  BEFORE the record retires; a failed flush returns `MAX` and keeps
  the record live.
- `SYS_VIRTIO_DMA_UNMAP` has a redundant `if !entry.active` check after
  the `Some(e) if e.active` match arm (harmless dead check).

## Return-code reference (abi.rs)

`u64::MAX` generic error · `MAX-1` `SYS_ERR_IPC_TIMEOUT` · `MAX-2`
`SYS_ERR_IPC_COPYOUT` · `MAX-3..5` `SYS_ERR_VM_{UNSUPPORTED,DENIED,INVALID}`
· `MAX-6..8` `SYS_ERR_DMA_{UNSUPPORTED,DENIED,INVALID}` · `MAX-9`
`SYS_ERR_RECLAIM_RETAINED`.
