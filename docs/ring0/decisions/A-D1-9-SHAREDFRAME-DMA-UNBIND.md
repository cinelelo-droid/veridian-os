# A-D1-9: SharedFrame DMA unbind — `SYS_SHAREDFRAME_DMA_UNBIND` (row 85)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Additive
  only: one new syscall row at **85** — the additive allocation past
  `SYS_SHAREDFRAME_DMA_PROGRAM`@84, out of the `_` arm's previously
  undeclared space. No existing row's arg, out, error, or authority
  shape changed; every pre-amendment caller is byte-compatible (row
  85 answered `u64::MAX` from the `_` tail and could not be invoked
  as an unbind door at all).

## Context

A-D1-8 armed the program leg: `SYS_SHAREDFRAME_DMA_PROGRAM` plants a
dma-bound window's installs onto the bound domain's second-level page
tables, re-points the named device's context-table slot under the
domain's DID, and stamps the window's `dma_programmed_device` proof so
`SYS_SHAREDFRAME_MAP` commits plant the claim row's SLPT twin and the
unmap/destroy cascades drain it. What had no door: retracting that
hardware footprint without tearing down the window or its claim-ledger
binding. A bound+programmed window's pages stay DMA-visible under the
device's context until the *domain* lifecycle closes — far coarser
than the window's own lifecycle — so there was no way to lift a
window's translation off hardware while keeping the binding (the
claim ledger the domain's other bookkeeping hangs off) intact. The
drain leg already exists — `unmap_domain_iova`'s drain-by-record is
what `drop_shared_dma_record` and `dma_domain_unmap` run per row. What
remained unbuilt: a door that runs that drain across every live
install and releases the window's recorded program proof, re-arming
the stamped-domain install refusal the program door lifted.

## Semantics

- `SYS_SHAREDFRAME_DMA_UNBIND` (85) — RDI = SharedFrame CPtr
  (**WRITE** required — the door mutates the window's hardware
  footprint, the same writable authority `SYS_SHAREDFRAME_MAP` and
  the program door carry), RSI = 0 reserved — the window's recorded
  device is the program provenance; no device selector re-resolves
  at teardown, so a since-detached device cannot wedge the drain —
  RDX = 0 reserved-in / installs-drained out, RAX = 0 on success.
  The sf cap resolves generation-exact (`slot_matches_handle` via
  `cap_names_live_object`) and must be CDT-valid.
- **Gates, in order.** The window must be dma-bound — an unbound
  window refuses `InvalidState` (→ `SYS_ERR_DMA_DENIED`). The bound
  domain handle must resolve to a live domain in `Created`/`Active`
  lifecycle (`InvalidState`). The bound domain must be DID-stamped —
  `iommu_domain.is_some()` — a never-attached domain has no
  second-level page table to drain and refuses `UnsupportedBackend`
  (→ `SYS_ERR_DMA_UNSUPPORTED`, the same verdict a build without the
  `iommu-program`/`virtio`/`r02b-i1-logical-topology` profile
  reports).
- **The drain.** Under one `CAP_SPACE` hold the door unmaps every
  live install's SLPT twin off the bound domain:
  `unmap_domain_iova(DmaDomainId(did), Iova(dma.mapping.iova),
  dma.mapping.len)` per install carrying a recorded claim — the
  tuple the commit leg wrote IS the removal key (drain-by-record,
  F-IOMMU-1-3's pairing). An absent twin — a domain-side
  `SYS_DMA_UNMAP` that already released the row — is a no-op and is
  not counted; each drained record counts one.
- **The program proof clears LAST.** `dma_programmed_device` is
  dropped only after the drain leg completes under the same hold:
  a mid-door refusal (a manager-side typed error) leaves the proof
  armed — already-drained twins stay drained — and a re-run
  completes the drain against the same claim rows. On success the
  stamped-domain consult in `SYS_SHAREDFRAME_MAP` re-arms verbatim
  (`domain.iommu_domain.is_some() && dma_programmed_device.is_none()`
  → `InvalidMapping`): a stamped, unprogrammed window refuses new
  installs exactly as before the program door ran.
- **What stays.** The claim-ledger rows (`DmaDomainObject.mappings`,
  `install.dma`, `frame.dma_ref_count`) stay — the window remains
  dma-bound (`SYS_SHAREDFRAME_DMA_BIND`'s binding record is sticky
  for the object's life) and a re-program re-plants the twins from
  the same claims. The authorized iova span stays — authority ranges
  are append-only (`authorize` + `add_range`; no deauthorize exists
  — the ceiling closes with the domain's own lifecycle). The
  device↔domain attachment and context-table slot stay — that pair
  is `SYS_DMA_ATTACH_DEVICE`/`SYS_DMA_DETACH_DEVICE`'s lifecycle,
  not this window-scoped door's.
- **Idempotent.** An unprogrammed window drains nothing and returns
  0 — the mirror of `SYS_SHAREDFRAME_UNMAP`'s and the program door's
  idempotent shapes. A re-run after a mid-door refusal completes the
  drain (absent twins no-op).
- **Reserved-row bookkeeping:** row 85 consumed no reserved row —
  the §4 table is untouched (67–69 remain the typed reserved set);
  the `_` arm's serve-space narrows `≥85` → `≥86`.

## Surface touched

- `shared/src/syscall_abi.rs` — `SYS_SHAREDFRAME_DMA_UNBIND` `85`
  const adjoined past `SYS_SHAREDFRAME_DMA_PROGRAM`; `//!`
  register-map row + the A-D1-9 note.
- `kernel/src/syscall/abi.rs` — the twin `pub const
  SYS_SHAREDFRAME_DMA_UNBIND: u64 = 85` row adjoined (twin parity;
  both const files stay identical).
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm +
  `body` row (`SYS_SHAREDFRAME_DMA_UNBIND` →
  `space.sharedframe_dma_unbind(caller_root, frame.rdi, frame.rsi)`,
  RDX out = installs drained); `match`-site count unchanged.
- `libveridian/src/syscalls.rs` — `sharedframe_dma_unbind` wrapper
  (inline-asm `syscall`, RDX inout for the out count —
  implementation leg, non-watched).
- the freeze doc `ABI-FREEZE-1.0.md` — §2 census cells (the
  implemented-row enumeration names row 85 A-D1-9, "Seven more
  implemented rows" → eight, `SYS_*` names 94 → 95 over 85 → 86
  rows, the `_`-arm note re-aims `≥85`/`78–84` → `≥86`/`78–85`, the
  dispatch-arm paragraphs count 85 → 86 and name this amendment,
  the lineage paragraph gains the A-D1-9 boundary), §12 count
  85 → 86, and this §13 record row.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row
  re-scoped (row 85 named; `85+` -> `86+`).
- `docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md` — this
  file.
- Kernel-internal (non-watched): `kernel/src/cap/space.rs`
  (`SharedFrameObject::clear_dma_programmed` — the sibling of
  `mark_dma_programmed`/`bind_dma_domain`'s rebind-clear — and the
  `sharedframe_dma_unbind` door's production / parked / test-model
  arms).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 85 `SYS_SHAREDFRAME_DMA_UNBIND` | every field | **new** — additive allocation out of `_`-arm space |
| `_` arm | served range | narrows: `≥86` (was `≥85`) |
| reserved rows 67–69 | every field | **unchanged** — no reserved row consumed |
| 84 `SYS_SHAREDFRAME_DMA_PROGRAM` | lifecycle counterpart | the program proof it stamps is now releasable — wire shape unchanged |
| 82 `SYS_SHAREDFRAME_MAP` | cap-authority semantics | the stamped-domain consult re-arms on the cleared proof — wire shape unchanged |
| 79 `SYS_SHAREDFRAME_DMA_BIND` | binding record | untouched — the claim ledger survives unbind |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- The parked arm — a build without the
  `iommu-program`/`virtio`/`r02b-i1` profile reports
  `UnsupportedBackend` (`SYS_ERR_DMA_UNSUPPORTED`); on those builds
  `dma_programmed_device` can never arm, so there is nothing to
  drain.
- A mid-door refusal is not transactional — SLPT records drained
  before it stay drained; the proof stays armed, the door is
  re-runnable, and a re-run completes the drain without replaying
  what already unmapped.
- Authority-span retraction — the window's `[gpa_base, gpa_end)`
  authorized range the program door added is append-only; the
  hardware cannot fault on the span once the rows are drained, and
  the record closes with the domain's lifecycle. Named, not built.
- The device↔domain assignment/context-slot release — `SYS_DMA_
  DETACH_DEVICE`@65's pairing; detaching is a domain-scoped act this
  window door deliberately does not run.
- Claim-ledger release — `install.dma` /
  `DmaDomainObject.mappings` / `frame.dma_ref_count` are the
  binding's records; freeing them is `drop_shared_dma_record`'s
  unmap/destroy cascade, not unbind.
- The `cfg(test)` arm models the cap-side gates verbatim and counts
  the claim rows whose twin stand-ins the production drain would
  consult — the singleton manager's SLPT legs cannot be planted
  under `cfg(test)` (the same fixture boundary A-D1-8's test arm
  carries).

## Disposition

§8 additive amendment: one new served row at 85 — out of the
`_` arm's previously undeclared space — the lifecycle counterpart
to row 84's program door: drain the installs' SLPT twins, release
the window's recorded device, re-arm the stamped-domain install
refusal; the claim-ledger binding, the authorized span, and the
device attachment survive. Every pre-amendment wire shape is
unchanged. Manifest regenerated via `tools/freeze_manifest.py
--amend`.
