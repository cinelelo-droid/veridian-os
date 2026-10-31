# A-D1-3: SharedFrame DMA-domain binding — `SYS_SHAREDFRAME_DMA_BIND` (row 79)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Additive
  only: one new syscall row on previously reserved row **79** (the
  `SYS_DEVICE_RESERVED_79` alias is kept, dual-name style — the A-30-1
  shape). No existing row's arg, out, error, or authority shape
  changed; every pre-amendment caller is byte-compatible (the row
  answered `SYS_ERR_DMA_UNSUPPORTED` and could not be invoked as a
  bind door at all).

## Context

A-D1-1 landed the delegated-window slice (derive/map/unmap) and named
its next deferred item verbatim: *"DMA-domain binding of installed
pages (installs are not DMA pins; `reclaim_pins` stays untouched)."*
The domain surface A-36/A-36-2 landed since — `DmaDomainObject`
carries an `iommu_domain` slot, a `Created|Active|…` lifecycle, and a
bounded `mappings` ledger (`DmaMapping{iova, frame_ref, len, perms}`)
whose claim discipline is exercised by `SYS_DMA_MAP`/`SYS_DMA_UNMAP`.
What remained unbuilt: a way to give a *delegated window's* installs
DMA-visibility under a domain — the D-1 work-item's last runtime
half. Without it, a device-owning domain cannot reference a window's
pages without re-pinning the underlying frame through a door that
knows nothing of the window's authority.

## Semantics

- `SYS_SHAREDFRAME_DMA_BIND` (79) — RDI = SharedFrame CPtr, RSI =
  DmaDomain CPtr; RAX = 0, RDX = 0. The caller must hold the
  SharedFrame cap with **WRITE** and the domain cap with **WRITE**
  (A16-D-5 verbatim — GRANT alone is never sufficient to mutate a
  domain). Both caps resolve generation-exact (`slot_matches_handle`
  via `cap_names_live_object`) and must be CDT-valid.
- **The binding is sticky on the object** — recorded on the
  `SharedFrameObject` as a generation-exact `ObjectHandle`. Re-binding
  to the *same* live domain is idempotent (`Ok(0)`); binding a window
  already bound to a *different live* domain refuses
  (`SYS_ERR_INVALID`-class); a binding whose domain died/recycled is
  stale and a later bind replaces it.
- **Binding precedes installation** — a window carrying live installs
  refuses (`installed().iter().any(|i| i.is_some())` → refuse). The
  per-page domain-table capacity and iova-overlap checks live at map
  time, not at bind: binds are cheap and refuse early only on the
  authority/liveness leg.
- **Bound install = delegated install + domain row.** On a bound
  window, `SYS_SHAREDFRAME_MAP` additionally consults the bound
  domain: the domain object must be live (same-or-newer generation
  match), its lifecycle must be `Created` or `Active`, and the domain
  must not already carry an IOMMU stamp (F-IOMMU-1-3 — a DID-stamped
  domain's claim ledger diverges from the hardware context it
  programs; the model-side ledger stays the single claim path here).
  The commit then plants `DmaMapping{iova = installed page's GPA,
  frame_ref = backing frame id, len = 4096, perms = R|W}` onto the
  domain ledger and bumps the frame's `dma_ref_count` inside the same
  `CAP_SPACE` hold — recorded on the `SharedInstall` as
  `SharedDmaInstall{domain, mapping}` for the release path. Refusals
  happen **before** the PTE commits (full ledger, overlapping iova,
  dead/recycled/faulted domain, IOMMU-stamped domain); a post-commit
  record failure unwinds the PTE inside the hold — no install without
  its records, no domain row without its install.
- **Cascade release.** `SYS_SHAREDFRAME_UNMAP` and `free_sharedframe`
  (CDT revoke / destroy path) release each install's domain row via
  `drop_shared_dma_record` — an exact-tuple position match on the
  recorded `(iova, frame_ref, len, perms)` and the recorded domain
  handle, generation-exact. Removing the row decrements
  `dma_ref_count`; a row already pulled domain-side (an independent
  `SYS_DMA_UNMAP`) makes the release a no-op — no double-release, no
  blind decrement of a ledger row the window never planted.
- **Reserved-row bookkeeping:** row 79 leaves the §4 reserved table
  (reserved census becomes `67, 68, 69, 78`); the kept
  `SYS_DEVICE_RESERVED_79` alias preserves the dual-name convention
  and the door's frozen-wire shape.

## Surface touched

- `shared/src/syscall_abi.rs` — `SYS_SHAREDFRAME_DMA_BIND` 79 const
  adjoined past the kept `SYS_DEVICE_RESERVED_79` alias; `//!`
  register-map row + the A-D1-3 note; "Reserved rows take no args"
  line re-aimed to 67–69 and 78.
- `kernel/src/syscall/abi.rs` — the twin `pub const
  SYS_SHAREDFRAME_DMA_BIND: u64 = 79` row adjoined (twin parity; both
  const files stay identical).
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm +
  `body` row (`SYS_SHAREDFRAME_DMA_BIND` →
  `space.sharedframe_dma_bind(caller_root, frame.rdi, frame.rsi)`);
  the reserved arm re-aimed to `SYS_DEVICE_RESERVED_78` alone (79
  joined the armed set); `match-sites` unchanged.
- `libveridian/src/syscalls.rs` — `sharedframe_dma_bind` wrapper
  (syscall7, RDI/RSI).
- the freeze doc `ABI-FREEZE-1.0.md` — §2 census cells (implemented-row
  enumeration now names row 79 A-D1-3, "Five more implemented rows
  exist outside the §3 table space", `SYS_*` names 89 → 90 over 83
  rows, reserved-typed rows 5 → 4 — rows 67–69, 78), §4 reserved
  table's row-79 entry removed, §13 amendment row for this record.
- `docs/ring0/decisions/A-D1-3-SHAREDFRAME-DMA-BIND.md` — this file.
- Kernel-internal (non-watched): `kernel/src/cap/space.rs`
  (`SharedDmaInstall` record on `SharedInstall`, `SharedFrameObject
  .dma_binding` + `bind_dma_domain`/`dma_binding` accessors, the
  `sharedframe_dma_bind` door body, the bound leg of
  `sharedframe_map`'s consult + commit legs, `drop_shared_dma_record`
  on the install-sweep path).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 79 `SYS_SHAREDFRAME_DMA_BIND` | every field | **new** — additive allocation off the reserved row |
| `SYS_DEVICE_RESERVED_79` | name binding | kept alias (dual-name convention; reserved census drops it) |
| reserved arm | served range | narrows: `SYS_DEVICE_RESERVED_78` alone (was: 78\|79) |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- Hardware IOMMU programming of a bound window's pages — the
  `iommu_domain` DID stamp is *consulted* (an IOMMU-stamped domain is
  refused at bind and at map) but this slice plants claim-ledger rows
  only; a follow-on slice wires the context-table programming door.
- `reclaim_pins` — installs are still not DMA pins for the reclaim
  thread's purposes; the domain row is a claim-ledger record, not a
  pin (A-D1-1's verbatim carve-out is honored in the narrower sense).
- Per-install/perms configuration — bound installs always plant R|W
  rows over the 4 KiB page; a rights-tunable bind arg is future ABI
  headroom on a row this amendment does not allocate.
- Binding an already-IOMMU-bound domain or binding during
  Quiescing/Faulted lifecycle — refused, not deferred.

## Disposition

§8 additive amendment: one new served row on a previously reserved
row, activating `SYS_SHAREDFRAME_DMA_BIND` — the D-1 work-item's
DMA-visibility half, landing inside A-D1-1's named out-of-scope item.
Every pre-amendment wire shape is unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
