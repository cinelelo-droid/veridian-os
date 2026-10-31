# IOMMU state

> Scope: current checkout, branch `solo-integration`, base
> `e34950b1f9e46e9cc9881a60f7e3b4d07d63d423`. Updated 2026-10-23 after the
> DMA lifecycle hardening. This is an implementation map, not a hardware
> isolation claim.

## Feature chain

`iommu` → `iommu-smoke` → `iommu-program` → `iommu-program-confirm`
(`kernel/Cargo.toml`). Default builds are discovery/dry-run only. Active
translation is admitted only by the explicit `iommu-program-confirm` profile;
attaching a device can no longer be the operation that enables TE.

## Common domain layer (`kernel/src/iommu/domain.rs`)

- `DmaDomainId` is the 16-bit hardware DID; `DmaDomainHandle` adds a monotonic
  generation. All manager operations take the handle.
- `DomainIdAllocator` reuses a destroyed slot with a fresh generation, so a
  stale handle fails with `StaleDomainHandle`.
- Lifecycle: `Created`, `Configured`, `Active`, `Revoked`,
  `InvalidationPending`, `Quarantined`, `Failed`, `Destroyed`.
  `begin_revoke` is the map/revoke linearization point.
- Authority bind is single-shot; device attach is single-device and requires
  the broker-bound device location to match the BDF.
- Mapping records are bounded, non-overlapping by IOVA and non-aliasing by HPA.
- The manager tracks owned table pages per domain for release.

## Transactional mapping layer (`kernel/src/iommu/table.rs`)

Both backends share one walk, preflight, install, read-back and rollback path.
Checks include alignment, 48-bit IOVA / 52-bit HPA limits, overflow, overlap,
HPA aliasing, permissions, table capacity and a page-count bound. A failure
mid-install clears every leaf written by that attempt; newly allocated
intermediate tables remain zeroed/owned/accounted. A mapping record is
committed only after invalidation confirms.

`unmap` preflights every leaf against the committed HPA/permissions before
clearing. A partial write failure restores the expected leaves; a failed
restore is a typed rollback failure and quarantines the domain.

## Intel VT-d (`kernel/src/iommu/intel_vtd.rs`)

- DMAR/DRHD/RMRR parsing and root/context table preparation are implemented.
- `program_blocked_unit` writes a default-deny root/context table and, only
  under `iommu-program-confirm`, writes RTADDR, enables SRTP/TE, confirms
  RTPS/TES, then invalidates context/IOTLB and clears faults.
- A translating context is programmed on **every** Intel unit whose firmware
  scope covers the BDF. Attach requires the unit to already have translation
  enabled; it does not activate a dry-run unit.
- Flush per unit observes CCMD.ICC clearing and the IOTLB IVT bit clearing.
  A partial multi-unit flush is reported as a typed failure.
- QEMU evidence: one Intel unit, q35, TCG. No physical VT-d validation.

## AMD-Vi (`kernel/src/iommu/amd_vi.rs`)

- IVRS/IVHD/IVMD parsing, device/command/event table preparation, blocked DTE
  table and the confirm-gated enable sequence are implemented.
- Command/event buffers and a **dedicated completion-store page** are prepared
  per unit. The completion store is not aliased with the event log.
- Per-unit flush writes `INVALIDATE_IOMMU_PAGES` + `COMPLETION_WAIT` at a
  command-boundary ring slot and waits for the exact per-unit sequence number.
  A delayed/duplicate/foreign non-zero value is a protocol error; a bounded
  zero wait is a timeout. All AMD units in the inventory are visited; an early
  success cannot terminate the flush (AUD-047).
- **Authorized device attach is not implemented for AMD.** A mapping domain is
  used by the unattached boot self-test only; devices stay behind the blocked
  DTE. `attach_and_program_device` fails closed for an AMD domain rather than
  pretending isolation. Multi-unit AMD flush is host-tested at the dispatch and
  completion boundary, not on AMD hardware.

## Invalidation inventory (`kernel/src/iommu/invalidation.rs`)

The inventory is explicit: all enabled units of the domain's backend, or all
enabled units of both backends for a global flush. Every target is attempted.
`FlushReport` records per-unit `Confirmed`/`Timeout`/`ProtocolError`/
`Unavailable` and refuses to call a partial report complete. The AMD and Intel
protocols are documented and implemented separately.

## Lifecycle / revocation / quarantine

`docs/ring0/DMA_LIFECYCLE_CONTRACT.md` is normative for states, ownership,
ordering, lock discipline and diagnostics. In summary:

1. mark the handoff entry inactive (revocation linearization);
2. reset/quiesce the device via existing MMIO;
3. unmap every leaf;
4. clear the device context;
5. confirm invalidation on every required unit;
6. release IOMMU table pages and the handle; return the device to the blocked
   domain.

A failure at step 2–5 leaves the entry/domain quarantined; no table page or
identifier is released. An explicit `recover_quarantined_domain` is the only
retry, and it still requires a complete flush.

## Gates

| Gate | State | Evidence |
|---|---|---|
| Exclusive ownership | Implemented: device location binding, single attach, blocked-domain takeover only | `platform/broker`, `dma_domain_tests`, `virtio_tests::handoff` |
| Domain lifecycle | Implemented | `DMA_LIFECYCLE_CONTRACT.md`, `dma_domain_tests` |
| Map/unmap | Implemented transactionally | `dma_table_tests`; D1/G3 logs |
| IOTLB invalidation | Implemented per unit with completion evidence | `dma_invalidation_tests`; G3 revocation |
| Fault handling | Partial: registers read/logged; no recovery from fault storm | `fault.rs`, QEMU fault-path marker |
| Interrupt remapping | Missing | — |
| Reset/quarantine | Partial: virtio reset path; quarantine retains resources | handoff tests; G3 log |
| Recovery | Explicit recovery only | `recover_quarantined_domain` |
| Hardware test | QEMU TCG single Intel unit only | `kernel/logs/phase7-dma/*` |

## Limitations

- No physical multi-IOMMU / AMD hardware validation.
- No AMD authorized device context; AMD device DMA remains blocked.
- No interrupt remapping, ATS/PRI, nested translation or passthrough.
- Quarantined user-page retention across process exit depends on the separate
  A1/A3 teardown agent; this change never frees those pages, but does not claim
  the process-exit integration.
- Manager-level revocation requires the caller to quiesce the device; the
  manager can clear/flush its context but cannot reset arbitrary hardware.

> Passthrough and active-IOMMU expansion remain forbidden without the R0.6/R0.7
> gates. This state document does not authorize them.
