# A-D1-8: SharedFrame DMA programming — `SYS_SHAREDFRAME_DMA_PROGRAM` (row 84)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Additive
  only: one new syscall row at **84** — the additive allocation past
  the SharedFrame block (81–83), out of the `_` arm's previously
  undeclared space. No existing row's arg, out, error, or authority
  shape changed; every pre-amendment caller is byte-compatible (row
  84 answered `u64::MAX` from the `_` tail and could not be invoked
  as a program door at all).

## Context

A-D1-3 landed the claim-ledger half of window DMA-visibility —
`SYS_SHAREDFRAME_DMA_BIND` records a `DmaMapping{iova = installed
GPA, frame_ref, len, perms}` per install on the bound domain — and
named its remaining out-of-scope item verbatim: *"a follow-on slice
wires the context-table programming door."* Without it the IOMMU
never learns the window's translations: the claim rows document
intent the hardware does not enforce, so a device DMA-ing to a
window GPA would fault. The hardware legs already exist — the
`iommu` manager carries `map_domain_iova`/`unmap_domain_iova`
second-level consults and `attach_and_program_device` runs the
context-table write `dma_domain_attach_device` uses. What remained
unbuilt: a door that wires a bound window onto those legs and keeps
the two halves — claim ledger and hardware SLPT — in parity.

## Semantics

- `SYS_SHAREDFRAME_DMA_PROGRAM` (84) — RDI = SharedFrame CPtr
  (**WRITE** required — the door mutates the window's hardware
  footprint, the same writable authority `SYS_SHAREDFRAME_MAP`
  carries), RSI = device CPtr keyed the `SYS_DMA_ATTACH_DEVICE`@64
  way (**VirtioDevice cap + READ** → active handoff entry → bdf),
  RDX = 0 reserved-in / installs-programmed out, RAX = 0 on success.
  The sf cap resolves generation-exact (`slot_matches_handle` via
  `cap_names_live_object`) and must be CDT-valid.
- **Gates, in order.** The bound domain handle must resolve to a
  live domain in `Created`/`Active` lifecycle; an unbound window
  refuses `InvalidState` (→ `SYS_ERR_DMA_DENIED`). The bound domain
  must be DID-stamped — `iommu_domain.is_some()` — since
  `SYS_DMA_ATTACH_DEVICE` is the only provenance of a hardware
  domain: an unstamped domain has no second-level page table to
  program and refuses `UnsupportedBackend` (→
  `SYS_ERR_DMA_UNSUPPORTED`, the same verdict a build without the
  `iommu-program`/`virtio`/`r02b-i1-logical-topology` profile
  reports). The named device must already carry that DID's live
  assignment (`assignment_domain(bdf) == did`) — an unattached or
  foreign-assigned device is not this window's context to program.
- **The program.** Under one `CAP_SPACE` hold the door extends the
  domain's bound authority by the window's span (`authorize_domain_
  iova_span` over `[gpa_base, gpa_end)` at device R|W — the ceiling
  every bound install's `perms ⊆ cap rights` claim row already fits
  inside), plants every LIVE install's `iova = gpa → hpa` on the
  domain's second-level table at the install's effective perms
  (`map_domain_iova` — which re-checks the bdf's live assignment
  inside the manager hold, the m-35-2 stale-stamp guard), then
  re-programs the device's context-table slot under the domain
  (`attach_and_program_device`'s same-domain re-point is the legal
  idempotent arm). A live install whose backing frame died is
  skipped — there is no HPA to program.
- **The window records the device** — `SharedFrameObject
  .dma_programmed_device` carries the packed bdf
  (`seg<<16 | bus<<8 | dev<<3 | fn`). From here on, every
  `SYS_SHAREDFRAME_MAP` commit on the window plants the claim row's
  SLPT twin at map time through the recorded device (a detached
  programmed device fails the install closed — the PTE and frame
  record unwind, `map_domain_iova` re-checks the live assignment).
  The claim ledger and the hardware SLPT enter and leave together:
  `drop_shared_dma_record` and `dma_domain_unmap` drain each row's
  twin inside the same hold.
- **F-IOMMU-1-3 lifted by the program.** `SYS_SHAREDFRAME_MAP`'s
  stamped-domain refusal narrows from "domain stamped" to "domain
  stamped AND this window not programmed": a DID-stamped bound
  domain that the door armed accepts installs (claim row + SLPT
  twin); a stamped domain the door never armed still refuses — the
  A-D1-3 discipline verbatim on windows the door has not touched.
  Re-binding a programmed window to a *different* live domain was
  already refused at bind; re-binding after the bound domain died
  clears the program proof with the stale binding.
- **Idempotent re-program.** `AlreadyMapped` reads as planted, so a
  re-run after a mid-door refusal re-adds the authority span and
  re-plants the missing rows to completion. SLPT rows planted
  before a mid-door refusal persist — the door is re-runnable, not
  transactional.
- **Reserved-row bookkeeping:** row 84 consumed no reserved row —
  the §4 table is untouched (67–69 remain the typed reserved set);
  the `_` arm's serve-space narrows `≥84` → `≥85`.

## Surface touched

- `shared/src/syscall_abi.rs` — `SYS_SHAREDFRAME_DMA_PROGRAM` `84`
  const adjoined past the SharedFrame const block; `//!`
  register-map row + the A-D1-8 note.
- `kernel/src/syscall/abi.rs` — the twin `pub const
  SYS_SHAREDFRAME_DMA_PROGRAM: u64 = 84` row adjoined (twin parity;
  both const files stay identical).
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm +
  `body` row (`SYS_SHAREDFRAME_DMA_PROGRAM` →
  `space.sharedframe_dma_program(caller_root, frame.rdi,
  frame.rsi, frame.rdx)`, RDX out = installs programmed);
  `match-sites` unchanged.
- `libveridian/src/syscalls.rs` — `sharedframe_dma_program` wrapper
  (inline-asm `syscall`, RDX inout for the out count —
  implementation leg, non-watched).
- the freeze doc `ABI-FREEZE-1.0.md` — §2 census cells (the
  implemented-row enumeration names row 84 A-D1-8, "Six more
  implemented rows" → seven, `SYS_*` names 93 → 94 over 84 → 85
  rows, the `_`-arm note re-aims `≥84`/`78–83` → `≥85`/`78–84`, the
  dispatch-arm paragraphs count 84 → 85 and name this amendment,
  the lineage paragraph gains the A-D1-8 boundary), §12 count
  84 → 85, and this §13 record row.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row
  re-scoped (row 84 named; `84+` -> `85+`).
- `docs/ring0/decisions/A-D1-8-SHAREDFRAME-DMA-PROGRAM.md` — this
  file.
- Kernel-internal (non-watched): `kernel/src/cap/space.rs`
  (`SharedFrameObject.dma_programmed_device` + accessors +
  rebind-clear, the `sharedframe_dma_program` door's production /
  parked / test-model arms, `sharedframe_map`'s narrowed stamp
  consult + commit-leg SLPT twin, `drop_shared_dma_record` and
  `dma_domain_unmap` twin drains), `kernel/src/iommu/mod.rs`
  (`authorize_domain_iova_span` — the bound-authority span
  extension the door's SLPT rows must satisfy).

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 84 `SYS_SHAREDFRAME_DMA_PROGRAM` | every field | **new** — additive allocation out of `_`-arm space |
| `_` arm | served range | narrows: `≥85` (was `≥84`) |
| reserved rows 67–69 | every field | **unchanged** — no reserved row consumed |
| 82 `SYS_SHAREDFRAME_MAP` | cap-authority semantics | stamped-domain consult narrows (stamped AND unprogrammed refuses); wire shape unchanged |
| 79 `SYS_SHAREDFRAME_DMA_BIND` | out-of-scope item | the "context-table programming door" residual **consumed** |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- The parked arm — a build without the
  `iommu-program`/`virtio`/`r02b-i1` profile reports
  `UnsupportedBackend` (`SYS_ERR_DMA_UNSUPPORTED`); the claim-ledger
  discipline of A-D1-3 continues to serve on those builds
  (stamped-domain installs still refuse — `dma_programmed_device`
  can never be armed there).
- A mid-door refusal is not transactional — SLPT rows planted
  before it persist; the door is re-runnable and `AlreadyMapped`
  reads as planted, so a re-run completes the program without
  unwinding what committed.
- IOTLB/iotlb-invalidation traffic discipline around the re-program
  follows `attach_and_program_device`'s own convention — no new
  flush contract is invented here.
- Programming multiple devices in one call — the door names one
  device; multi-device windows are future ABI headroom (a second
  device requires a second row this amendment does not allocate).
- UC/IoMem-backed installs — already refused pre-records on a bound
  window (A-D1-7's bound-window UC refusal); the door consequently
  never programs a UC GPA.

## Disposition

§8 additive amendment: one new served row at 84 — out of the
`_` arm's previously undeclared space — wiring the A-D1-3 named
out-of-scope item ("a follow-on slice wires the context-table
programming door"). Every pre-amendment wire shape is unchanged.
Manifest regenerated via `tools/freeze_manifest.py --amend`.
