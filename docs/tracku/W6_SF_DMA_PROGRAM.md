# W6 lane: SharedFrame DMA programming (A-D1-8)

Lane `feat/w6-sf-dma-program`, base `wave1/integration` @ `9f4d61ee`.

## What landed

The A-D1-3 amendment's verbatim out-of-scope item — *"a follow-on
slice wires the context-table programming door"* — is now a real
door. `SYS_SHAREDFRAME_DMA_BIND` (A-D1-3) plants claim-ledger
`DmaMapping` rows the IOMMU never learns; this lane wires the bound
window down onto hardware. `SYS_SHAREDFRAME_DMA_PROGRAM` on ABI row
**84** (the additive allocation past the SharedFrame block — out of
the `_` arm's previously undeclared space, no reserved row consumed):

- `SYS_SHAREDFRAME_DMA_PROGRAM = 84` — RDI = SharedFrame CPtr
  (**WRITE**), RSI = device CPtr keyed the `SYS_DMA_ATTACH_DEVICE`@64
  way (**VirtioDevice cap + READ** → active handoff entry → bdf),
  RDX = 0 reserved-in / installs-programmed out, RAX = 0.
- **Gates in order** — the caller root must be live; the window must
  be dma-bound (`InvalidState` → `SYS_ERR_DMA_DENIED`); the bound
  domain must resolve live in `Created`/`Active` lifecycle and be
  DID-stamped — attach is the only provenance of a hardware domain,
  so an unstamped domain refuses `UnsupportedBackend`
  (`SYS_ERR_DMA_UNSUPPORTED`, the same verdict a kernel without the
  `iommu-program`/`virtio`/`r02b-i1-logical-topology` profile
  reports); the named device must carry that DID's live assignment.
- **The program** — under one `CAP_SPACE` hold the door extends the
  domain's bound authority by the window's span
  (`authorize_domain_iova_span` over `[gpa_base, gpa_end)` at device
  R|W — the ceiling every bound install's `perms ⊆ cap rights` row
  already fits inside), plants every LIVE install's
  `iova = gpa -> hpa` on the domain's second-level page table at the
  install's effective perms (`map_domain_iova` — which re-checks the
  bdf's live assignment inside the manager hold, the m-35-2
  stale-stamp guard), then re-programs the device's context-table
  slot under the domain (`attach_and_program_device`'s same-domain
  re-point is the legal idempotent arm). A live install whose backing
  frame died is skipped — no HPA to program.
- **The window records the device** —
  `SharedFrameObject.dma_programmed_device` (packed
  `seg<<16 | bus<<8 | dev<<3 | fn`). `SYS_SHAREDFRAME_MAP`'s
  stamped-domain refusal narrows to *stamped AND unprogrammed*
  (F-IOMMU-1-3 lifts only for windows the door armed), and every
  later install plants its claim row's SLPT twin at commit — a
  refused twin unwinds the PTE + frame record inside the hold.
  `drop_shared_dma_record` and `dma_domain_unmap` drain each claim
  row's twin inside the same hold — claim ledger and hardware SLPT
  enter and leave together. Re-binding after the bound domain dies
  clears the program proof with the stale binding.
- **Idempotent re-program** — `AlreadyMapped` reads as planted; SLPT
  rows planted before a mid-door refusal persist, so the door is
  re-runnable to completion (not transactional).

ABI surface: +1 row (84) on both twin ABI files, 1 dispatch arm, the
`_` arm's serve-space narrowed `>=84` -> `>=85`; reserved rows 67–69
untouched. Census cells: `SYS_*` names 93->94 over 84->85 rows, arms
82->83, members 84->85. The §8 amendment
(`docs/ring0/decisions/A-D1-8-SHAREDFRAME-DMA-PROGRAM.md`) records
every drifted surface row; the manifest was rebaked through the
gated `--amend` regen (`tools/check-abi-freeze.sh` PASS).

## Out of scope (named honestly in the amendment)

- The parked arm — builds without the program profile report
  `SYS_ERR_DMA_UNSUPPORTED`; the A-D1-3 claim-ledger discipline
  continues to serve there (stamped-domain installs still refuse —
  `dma_programmed_device` can never arm).
- Mid-door transactional rollback — planted SLPT rows persist;
  `AlreadyMapped` reads as planted on re-run.
- IOTLB-invalidation traffic discipline — follows
  `attach_and_program_device`'s own convention; none invented.
- Multi-device programming in one call — future ABI headroom.
- UC/IoMem installs — already refused pre-records on a bound window
  (A-D1-7's bound-window UC refusal); the door never programs a UC
  GPA.
- Hardware legs under `cfg(test)` — the test arm runs the cap-side
  gates verbatim and stamps the window (attach's test-arm
  philosophy; the singleton manager's assignment/SLPT legs have no
  host fixture).

## Pins

`kernel/tests/r01a-host/src/r_w6_sf_dma_program.rs` — TRACK-U census
(493 `| ` rows), door refusal shapes (reserved arg, missing/wrong-type/
READ-only sf cap, unbound window, unstamped domain, device selector's
missing-cptr/wrong-type/no-READ/dead-handle refusals, quiescing
domain), program count + packed-device stamp + idempotent re-program
(incl. zero-install first program), F-IOMMU-1-3 narrowing
(stamped-unprogrammed still refuses, stamped-programmed commits the
claim row), unmap claim-row drain on a programmed window, re-bind
clears the program proof, source shapes, census cells + bookkeeping;
8 tests.
