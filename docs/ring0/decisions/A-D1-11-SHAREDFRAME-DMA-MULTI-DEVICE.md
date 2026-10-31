# A-D1-11: SharedFrame DMA programming — the bound device-set (row 84)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Semantic
  widening on the served row **84** with **zero wire-shape change**:
  same args, same `RAX`/`RDX` contract, same refusal alphabet, no new
  row/flag/const consumed. Every pre-amendment call shape interprets
  identically — the amendment extends what the call *covers*, not what
  it *is*.

## Context

A-D1-8 armed `SYS_SHAREDFRAME_DMA_PROGRAM` (row 84) — a dma-bound
window's SLPT rows plant on the bound domain's second-level table and
the *named* device's context-table slot is (re-)programmed under the
domain. Its named out-of-scope item, verbatim: *"Programming multiple
devices in one call — the door names one device; multi-device windows
are future ABI headroom (a second device requires a second row this
amendment does not allocate)."* The contract's Deferred cell carried
the same item: *"true L2 nested gmem + EPT/NPT-side shadow sharing,
rights widening, and multi-device programming remain deferred."*

The residual is real: a domain the door armed for a window may have
**several** devices attached (`SYS_DMA_ATTACH_DEVICE` admits one cap
per device, the VirtIO table bounds the population at 4). Programming
only the named device leaves every other bound member's context
un-programmed for the window — those devices DMA to the window's
IOVAs through contexts that do not carry the rows. The A-D1-8
"second row" reading is also correct but unnecessary: the assignments
ledger already enumerates exactly the set the window must cover —
every device carrying the bound DID's live assignment — so the door's
existing wire can carry the whole set without a new row.

## Semantics

- Wire shape **byte-identical** to A-D1-8: RDI = SharedFrame CPtr
  (**WRITE**), RSI = VirtioDevice cap CPtr (**READ** — the
  `SYS_DMA_ATTACH_DEVICE`@64 device-selector convention), RDX = 0
  reserved-in / installs-programmed out, RAX = 0 on success.
- **RSI names the anchor member.** Every A-D1-8 gate is verbatim:
  the device cap must be a live `VirtioDevice`+READ, its entry
  active, and — the provenance check that makes the selector an
  authority — `assignment_domain(bdf) == did`, so the anchor must
  already carry the bound DID's live assignment. A caller holding no
  member cap cannot arm a window.
- **The program covers the bound device-set.** The door enumerates
  `iommu::assigned_devices(did)` — the manager's live assignments
  ledger, the same table the anchor check consults — and runs
  `attach_and_program_device(did, member)` for **every** member
  (the same legal same-domain re-point `dma_domain_attach_device`
  runs at attach). A set that exceeds the window's program-record
  bound (`MAX_DMA_PROGRAMMED_DEVICES` = 4 — every member arrives
  through a `VirtioDevice` cap, so the handoff table bounds any
  claim DID's membership) refuses records-first, before any
  context-table slot is touched.
- **Fail-closed on a member refusal.** A member's
  `attach_and_program_device` error propagates the typed
  `SYS_ERR_DMA_*` verdict with the window **un-stamped** — the
  F-IOMMU-1-3 consult stays armed and `SYS_SHAREDFRAME_MAP` keeps
  refusing. Earlier members' context programs persist (the A-D1-8
  not-transactional convention, verbatim); the idempotent re-run
  (`AlreadyMapped` reads as planted, `attach`'s same-domain re-point
  is legal) completes the remaining members, then stamps.
- **The record is the set.** `SharedFrameObject.dma_programmed_device:
  Option<u32>` widens to `dma_programmed_devices:
  [Option<u32>; MAX_DMA_PROGRAMMED_DEVICES]` — every member's packed
  BDF, stamped only after all members programmed. Re-binding to a
  different domain clears the whole set (the proof was made against
  the old domain's DID).
- **Map-time / narrow-time twins iterate the recorded set.** An
  install's SLPT row is domain-shared — planted once, visible to
  every member — so `sharedframe_map`'s commit leg and
  `narrow_shared_dma_claim`'s re-plant run through the **first
  still-assigned recorded member**: `map_domain_iova`'s in-hold
  assignment re-check (the m-35-2 stale-stamp guard) refuses a
  detached member `PermissionDenied` and the next recorded member is
  tried; every recorded member failing means no live member exists
  and the install fails closed (the detached case verbatim). The
  drains (`drop_shared_dma_record`, `dma_domain_unmap`) are
  domain-level unmaps — unchanged.
- **F-IOMMU-1-3 unchanged in shape.** The stamped-domain refusal
  reads the set's emptiness exactly where it read the optional
  record's `is_none()`.
- **The `cfg(test)` model** enumerates the ACTIVE handoff entries
  stamped with the bound DID (`entry.iommu_domain == Some(did)`,
  plantable via `set_iommu_domain`) plus the anchor — the closest
  stand-in for the live-assignment enumeration the host fixture
  cannot plant — and stamps the whole set into the same record.

## Surface touched

- `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` —
  row-84 `SYS_SHAREDFRAME_DMA_PROGRAM` doc rows re-aimed (anchor
  member + device-set coverage, not-transactional member refusal);
  `//!` A-D1-11 note adjoined on the shared twin. Doc drift only —
  every const row byte-identical.
- `kernel/src/syscall/mod.rs` — the row-84 arm comment re-aimed;
  `body SYS_SHAREDFRAME_DMA_PROGRAM` sha256 stable (the call shape
  is unchanged).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the Deferred cell
  re-scoped (the "multi-device programming" residual consumed; the
  nested/shadow + rights-widening residuals stay deferred).
- the freeze doc `ABI-FREEZE-1.0.md` — the §2 lineage paragraph
  gains the A-D1-11 boundary with census cells unchanged (94
  `SYS_*` names / 85 rows / 85 dispatch members), and this §13
  record row.
- `docs/ring0/decisions/A-D1-11-SHAREDFRAME-DMA-MULTI-DEVICE.md` —
  this file.
- Kernel-internal (non-watched): `kernel/src/cap/space.rs`
  (`SharedFrameObject.dma_programmed_devices` set record +
  accessors + rebind-clear, `MAX_DMA_PROGRAMMED_DEVICES`, the
  `sharedframe_dma_program` door's production/test arms sweeping the
  set, `sharedframe_map`'s commit-leg twin plant + the claim-fail
  drain's consult, `narrow_shared_dma_claim`'s re-plant leg,
  `pack_dma_device_bdf`/`unpack_dma_device_bdf`), `kernel/src/iommu/
  mod.rs` (`assigned_devices` — the live-assignment set enumeration,
  adjoined beside `assignment_domain`), `kernel/src/virtio/
  handoff.rs` (`devices_in_iommu_domain` — the `cfg(test)` stamped-
  entry enumeration).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 84 `SYS_SHAREDFRAME_DMA_PROGRAM` | program coverage | **widened** — coverage extends from the named device to the whole bound device-set (live assignments on the bound DID); RSI now denotes the anchor member |
| 84 `SYS_SHAREDFRAME_DMA_PROGRAM` | args/out/errors | **unchanged** — same registers, `RDX`=installs-programmed out, same `SYS_ERR_DMA_*` alphabet |
| 82 `SYS_SHAREDFRAME_MAP` | stamped-domain consult | reads the device-set's emptiness where it read the optional record; the commit-leg twin plants through a still-assigned recorded member; wire shape unchanged |
| `_` arm / reserved rows 67–69 | every field | **unchanged** — no row consumed |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- The parked arm and every non-`iommu-program` build —
  `SYS_ERR_DMA_UNSUPPORTED` verbatim; the claim-ledger discipline
  continues there (stamped-domain installs still refuse — the set
  can never be stamped).
- A member-level mid-door refusal is not transactional — earlier
  members' context programs persist; the door is re-runnable and a
  re-run completes the set without unwinding what committed.
- A device **attached after** the window's program is a new member
  the record does not name — the caller re-runs the door (the
  legal idempotent arm) to cover it; no implicit re-program on
  attach is added here.
- Non-VirtioDevice members — a claim domain's membership only ever
  arrives through `SYS_DMA_ATTACH_DEVICE`'s VirtioDevice cap, so the
  record bound equals the handoff table's bound; a future device
  class would re-open the bound.
- The singular `dma_programmed_device()` accessor is retained as the
  first-member projection for the w6-era consult surface — the set
  accessor is authoritative.
- True L2 nested gmem, EPT/NPT-side shadow sharing, and rights
  widening stay deferred — the contract cell narrows accordingly.

## Disposition

§8 amendment — a defined-coverage widening on served row 84 with
**zero wire-shape change**: the §8 deferred-cell "multi-device
programming" item is consumed; the door programs every device
carrying the bound DID's live assignment through the existing
selector (the anchor member) with records-first set-capacity
refusal and fail-closed member semantics. Dispatch census
(`arms = 85`, `members = 85`, `SYS_*` names = 94) and every other
row's wire shape unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
