# DMA detach re-point contract (F-16 / G-19-2b) — Phase 19 lane 16

> **Scope:** implement the `dma_detach_repoint_proven` half of `SYS_DMA_DETACH_DEVICE`
> (65) against the real `iommu-program` backends, verify the
> `SYS_VIRTIO_DMA_UNMAP` flush-before-retire ordering against a malicious
> in-flight unmap, and write down the residual contract the verbs
> 68/69 picked up (now implemented — see §5). **No** `iommu-program-confirm`, interrupt-remapping,
> or passthrough enablement is claimed. All runtime claims are host-gated
> (QEMU/TCG only; the `amd-iommu`/`intel-iommu` machine models, no silicon).

## 1. Backend reality — verdict: REAL, not a stub

The `iommu-program` feature carries real DTE/context-table writers and real
IOTLB invalidation for both discovered backend kinds. The detach path was
the missing direction; the attach direction already programs hardware.

| Claim | Evidence |
|---|---|
| Manager + units exist | `kernel/src/iommu/mod.rs:92-162` — `IommuUnit { backend, segment, register_base, translation_enabled, cmd_tail }`, `IommuManager`, `SMOKE_MANAGER` (`:162`) |
| Attach already programs hardware | `mod.rs:867` `attach_and_program_device` → `intel_vtd::program_device_context` (`intel_vtd.rs:411`): real Root/Context writes, SRTP, `context_global_invalidate` (`:251`), `iotlb_global_invalidate` (`:257`), bounded GSTS/CCMD polls |
| AMD-Vi enable is real | `amd_vi.rs:125` `program_blocked_unit`: 256-entry blocked (V=1,TV=0) DTE table (`write_blocked_device_table` `:222`), MMIO `DEV_TABLE_BASE`/`CMD_BUF_BASE`/`EVT_LOG_BASE`/`CONTROL` writes, `CMDBUF_RUN` poll, `translation_enabled = true` (`:204`) |
| AMD-Vi flush is real | `amd_vi.rs:522` `flush_domain`: `INVALIDATE_IOMMU_PAGES` + `COMPLETION_WAIT` written at the unit's `cmd_tail` ring cursor, tail rung via `AMD_MMIO_CMD_TAIL`, completion-store poll bounded by `AMD_POLL_LIMIT` |
| Encoders target QEMU models | `amd_encoding.rs:103-126` blocked/translating DTE forms; `:225` `encode_invalidate_iommu_pages` (DomainID in w0[47:32]); `:233` `encode_completion_wait`; `:192` `encode_invalidate_devtab_entry` (opcode 0x02) |
| Storage profile exercises attach | `kernel/src/virtio/boot_selftest.rs:242` calls `attach_and_program_device` under `iommu-program` (host/QEMU-gated evidence) |

## 2. What the detach re-point now does (implemented)

`cap::space::dma_detach_repoint_proven` (`kernel/src/cap/space.rs`) converts
the `DeviceId` to `pci::device::Bdf` (non-PCI identities refuse
`UnsupportedBackend`) and calls `iommu::detach_repoint_device`
(`kernel/src/iommu/mod.rs`). For **every unit that claims the device's
segment** (`unit.segment == bdf.segment || unit.include_all`):

- **Intel VT-d** — `intel_vtd::deprogram_device_context`: clears the Context
  Table Entry (both qwords → P=0; upper qword first so a walker never sees a
  half-cleared entry), SeqCst fence, then CCMD context-cache global
  invalidate + IOTLB global invalidate with bounded polls when
  `translation_enabled`; skipped exactly when `GSTS.TES=0` (nothing could be
  cached — exact, not a shortcut).
- **AMD-Vi** — `amd_vi::detach_device_dte`: writes the blocked
  (`V=1, TV=0`) DTE at `devtable_index(bus, dev, fn)` (id ≥ 256 →
  `ProgramGuardFailed`), SeqCst fence, then two 32-byte ring submissions —
  `INVALIDATE_DEVTAB_ENTRY(devid)` + `COMPLETION_WAIT`, then
  `INVALIDATE_IOMMU_PAGES(detached_did)` + `COMPLETION_WAIT` — tail rung,
  completion store polled. `detached_did` is the DomainID the device
  translated under, captured from `assignments` BEFORE the re-mark (the
  §6.6 domain-scoped flush); `None` (no `attach_device` record) encodes
  DID=0 — QEMU ignores the field, silicon scopes to domain 0: residual gap.

Fail-closed edges preserved: no covering unit ⇒ `UnsupportedIommu` ⇒
`UnsupportedBackend` at the cap layer; out-of-table id ⇒ `ProgramGuardFailed`;
completion timeout ⇒ `HardwareTimeout`. The bookkeeping mutation in
`dma_domain_detach_device` still sits behind the `?` — a refused re-point
retires nothing (attachment record, broker claim, epoch all survive).

Bookkeeping: `assignments` records for `bdf` are re-marked
`state = Blocked, hardware_programmed = true`, re-bound to the blocked
domain when `blocked_domain` exists (`mod.rs` tail of
`detach_repoint_device`).

## 3. `SYS_VIRTIO_DMA_UNMAP` flush-before-retire — verified + hardened

Arm order in `kernel/src/syscall/mod.rs` (`SYS_VIRTIO_DMA_UNMAP`):

1. `unmap_covers_window(entry.window, iova, len)` (**new G-19-2b gate**):
   while a window record is live, refuse any unmap that does not cover it
   entirely — checked under the `VIRTIO_DEVICES` lock before any PTE is
   touched.
2. `iommu-program` arm: `unmap_domain_iova` (bounds/state/authority checks →
   leaf-PTE clear → backend flush) then `flush_domain_iotlb()` — the global
   invalidate must succeed or the whole verb refuses, leaving the record
   live as evidence of a possibly-stale TLB.
3. `drop(table)` then `retire_window` — intersect-based, but post-gate an
   intersect can only be a full cover.

**Malicious case analysed:** driver unmaps while the device is actively
DMA-ing.

- *Partial unmap hole (now closed):* pre-gate, `retire_window`'s intersect
  semantics retired the WHOLE record on any overlapping unmap while only the
  named subrange's PTEs were cleared — leaving still-translating residue no
  record described (the "in-flight window"). The record and the hardware
  state must now retire together or not at all.
- *TOCTOU:* the gate, the hardware unmap, and the flush run under one
  `VIRTIO_DEVICES` hold; `record_window` refuses while a record is live
  (`OrderingViolation`), and `dma_map_and_record` rolls its hardware mapping
  back on refusal — no new window can interpose between gate and retire.
- *True in-flight posted transactions:* bounded by the IOMMU flush only for
  NEW translations; PCIe posted writes already issued cannot be recalled by
  any IOMMU — quiescing the device first is the driver's contract
  (documented residual; see verb 69 below).
- *Non-`iommu-program` arm:* no PTEs exist; the record IS the authoritative
  translation state, so removal is the invalidation — nothing else can go
  stale.

## 4. Residual gaps (file:line)

| Gap | Anchor | Note |
|---|---|---|
| Caller is `cfg(test)`-gated | `cap/space.rs` `dma_domain_detach_device` (`#[cfg(test)]` arm) | A-18-c: `attached_devices` has no production writer, so the re-point is host-reachable only until a production attach path lands; polarity is already closed |
| Intel context page shared across buses | `intel_vtd.rs` `deprogram_device_context` doc | one context page per unit; clearing (dev,fn) blocks that dev/fn on every bus of the segment (fail-closed over-block); per-bus context tables unimplemented |
| AMD device table is 256 entries | `amd_encoding.rs` `devtable_index` | devid ≥ 256 (bus > 0) → `ProgramGuardFailed`; q35 devices all sit on bus 0 |
| DID=0 fallback | `amd_vi.rs` `detach_device_dte` | no `assignments` record → `INVALIDATE_IOMMU_PAGES(0)`; correct on QEMU, domain-0-scoped on silicon |
| Interrupt remapping absent | `cap/space.rs` attach arm | §5.1 IR precondition still refuses real-device attach; detach never sees a production attachment |
| Posted transactions unbounded | §3 above | flush proves the IOMMU pipeline, not the PCIe fabric; driver must quiesce device first |
| `domain.mappings` granularity | `iommu/mod.rs` `unmap_iova` (record removal) | removes only an exact `(iova,len)` match; a full-cover unmap at different granularity leaves a stale in-memory record |
| `_domain_id` unused | `cap/space.rs` `dma_detach_repoint_proven` | the cap-object id has no mapping to the IOMMU `DmaDomainId`; the DID scope comes from `assignments` |

## 5. Verbs 68/69 — implemented

This section was the §5 amendment contract for the formerly reserved numbers;
both verbs are now **implemented** on `lane/16-sec-dma-iommu` (kernel ABI,
shared ABI, dispatch arms in `syscall/mod.rs`, `cap/space.rs` entry points,
IOMMU + virtio backend work, r19 host coverage). What follows is the contract
as built — the amendment is adopted.

- **68 — `SYS_DMA_DOMAIN_INVALIDATE`** `(domain_cptr, iova, len)`: explicit
  domain-scoped IOTLB invalidation. Requires `WRITE` on the `DmaDomain` cap;
  domain must be `GuestCandidate` with bound authority. AMD-Vi:
  `INVALIDATE_IOMMU_PAGES(did)` with `S=0` address-range form for `len <
  domain span`, `S=1` whole-domain otherwise; Intel: domain-selective
  `IOTLB_IVT` (DID field + drain-read/write per ECAP). Bounded poll,
  `HardwareTimeout` on expiry; refuses fail-closed when no unit covers.
  Fills the gap in item 4's global-flush approximation — before 68 every
  invalidate was global; 68 makes the §6.6 domain-scoped flush a first-class
  verb. Implemented as `dma_domain_invalidate` (`cap/space.rs`) →
  `IommuManager::invalidate_domain_range` (`iommu/mod.rs`) →
  `IntelVtdUnit::invalidate_domain_iotlb` /
  `AmdViUnit::invalidate_domain_pages` (`S=0` ranged /
  `S=1` whole-domain). All fallible checks (cap rights, generation-exact
  domain, `GuestCandidate`, bound authority, alignment/non-zero/overflow,
  domain-range coverage, materialized IOMMU domain, covering unit)
  run before the backend call; the verb mutates no bookkeeping.
- **69 — `SYS_DMA_DEVICE_QUIESCE`** `(device_cptr)`: device-side quiesce
  proof before teardown, closing the posted-transaction residual (§3).
  Contract: requires `WRITE` on the `VirtioDevice` cap + the domain's live
  attachment record; issues the device-model stop (virtio `reset` on the
  transport, queue drain observed via the armed-queue table), drains the
  IOMMU event log for pending faults on the device, THEN returns. Detach
  without a preceding 69 stays lawful but documented weaker (IOMMU-pipeline
  evidence only); a `SYS_CNODE_REVOKE`/exit drain that hits a live device
  should prefer 69 first. `UnsupportedBackend` on device families with no
  quiesce primitive. Implemented as `dma_device_quiesce` (`cap/space.rs`) →
  `virtio::handoff::quiesce_device` — transport/device stop, queue disarm,
  then `IommuManager::drain_device_events` (`IntelVtdUnit::
  drain_device_faults` FRCD/FSTS write-clear / `AmdViUnit::
  drain_device_events` event-log read, both bounded) — bookkeeping clears
  only on the proven path; any refusal leaves the device active and all
  records authoritative.

Neither verb may mutate bookkeeping before its hardware proof completes —
same polarity rule as 65.
