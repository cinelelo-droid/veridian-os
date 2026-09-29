# W7 lane: SharedFrame DMA unbind (A-D1-9)

Lane `feat/w7-sf-dma-unbind`, base `wave1/integration` @ `46c5319a`.

## What landed

The lifecycle counterpart to A-D1-8's program door:
`SYS_SHAREDFRAME_DMA_PROGRAM` plants a dma-bound window's installs
onto the bound domain's second-level page tables and stamps the
window's `dma_programmed_device` proof, but had no door to retract
that hardware footprint without tearing down the window or its
claim-ledger binding. `SYS_SHAREDFRAME_DMA_UNBIND` on ABI row **85**
(the additive allocation past row 84 — out of the `_` arm's
previously undeclared space, no reserved row consumed):

- `SYS_SHAREDFRAME_DMA_UNBIND = 85` — RDI = SharedFrame CPtr
  (**WRITE**), RSI = 0 reserved — the window's recorded device is the
  program provenance, so no selector re-resolves at teardown and a
  since-detached device cannot wedge the drain — RDX = 0 reserved-in
  / installs-drained out, RAX = 0.
- **Gates in order** — the caller root must be live; the sf cap must
  resolve WRITE-held, CDT-valid, and naming a live object; the window
  must be dma-bound (`InvalidState` → `SYS_ERR_DMA_DENIED`); the
  bound domain must resolve live in `Created`/`Active` lifecycle and
  be DID-stamped — attach is the only provenance of a hardware
  domain, so an unstamped domain refuses `UnsupportedBackend`
  (`SYS_ERR_DMA_UNSUPPORTED`, the same verdict a kernel without the
  `iommu-program`/`virtio`/`r02b-i1-logical-topology` profile
  reports).
- **The drain** — under one `CAP_SPACE` hold the door unmaps every
  live install's SLPT twin off the bound domain:
  `unmap_domain_iova(DmaDomainId(did), Iova(dma.mapping.iova),
  dma.mapping.len)` per install carrying a recorded claim. The claim
  tuple the commit leg wrote IS the removal key (drain-by-record,
  the F-IOMMU-1-13 no-assignment-gate convention — drains can't
  wedge). An absent twin — a domain-side `SYS_DMA_UNMAP` that already
  released the row — is a no-op and is not counted; each drained
  record counts one.
- **The program proof clears LAST** — `dma_programmed_device` drops
  only after the drain completes under the same hold: a mid-door
  refusal leaves the proof armed (already-drained twins stay
  drained) and a re-run completes the drain. On success
  `SYS_SHAREDFRAME_MAP`'s stamped-domain consult re-arms verbatim —
  `domain.iommu_domain.is_some() && dma_programmed_device.is_none()`
  → `InvalidMapping` — so a stamped, unprogrammed window refuses new
  installs exactly as before the program door ran.
- **What stays** — the claim-ledger rows
  (`DmaDomainObject.mappings`, `install.dma`, `frame.dma_ref_count`):
  the window remains dma-bound (`SYS_SHAREDFRAME_DMA_BIND`'s binding
  is sticky for the object's life) and a re-program re-plants the
  twins from the same claims. The authorized iova span stays — the
  authority range is append-only (`authorize` + `add_range`; no
  deauthorize exists — the ceiling closes with the domain's own
  lifecycle). The device↔domain attachment and context-table slot
  stay — that pair is `SYS_DMA_ATTACH_DEVICE`/`SYS_DMA_DETACH_DEVICE`'s
  lifecycle, not this window-scoped door's.
- **Idempotent** — the proof check gates the drain: an unprogrammed
  window returns 0, and a re-run after a mid-door refusal completes
  the drain (absent twins no-op).

ABI surface: +1 row (85) on both twin ABI files, 1 dispatch arm, the
`_` arm's serve-space narrowed `>=85` -> `>=86`; reserved rows 67–69
untouched. Census cells: `SYS_*` names 94->95 over 85->86 rows, arms
83->84, members 85->86. The §8 amendment
(`docs/ring0/decisions/A-D1-9-SHAREDFRAME-DMA-UNBIND.md`) records
every drifted surface row; the manifest was rebaked through the
gated `--amend` regen (`tools/check-abi-freeze.sh` PASS).

## Out of scope (named honestly in the amendment)

- The parked arm — builds without the program profile report
  `SYS_ERR_DMA_UNSUPPORTED`; `dma_programmed_device` can never arm
  there, so there is nothing to drain.
- Mid-door transactional rollback — drained records stay drained;
  the proof stays armed until the drain completes.
- Authority-span retraction — the window's `[gpa_base, gpa_end)`
  authorized range is append-only; named, not built.
- The device↔domain assignment/context-slot release —
  `SYS_DMA_DETACH_DEVICE`@65's pairing; detaching is a domain-scoped
  act this window door deliberately does not run.
- Claim-ledger release — `install.dma` / `DmaDomainObject.mappings` /
  `frame.dma_ref_count` are the binding's records; freeing them is
  `drop_shared_dma_record`'s unmap/destroy cascade, not unbind.
- Hardware legs under `cfg(test)` — the test arm runs the cap-side
  gates verbatim, models the proof check, and counts the claim
  rows whose twin stand-ins the production drain would consult
  (the singleton manager's SLPT legs have no host fixture — the
  same boundary A-D1-8's test arm carries).

## Pins

`kernel/tests/r01a-host/src/r_w7_sf_dma_unbind.rs` — TRACK-U census
(502 `| ` rows), door refusal shapes (reserved arg, missing/
wrong-type/READ-only sf cap, unbound window, dead bound domain,
unstamped domain, quiescing domain), drain + proof clear with the
claim ledger/binding/ref-count surviving and idempotent re-unbind,
F-IOMMU-1-3 re-arm + re-program re-arm cycle, unprogrammed-window
returns 0, source shapes, census cells + bookkeeping; 7 tests.
