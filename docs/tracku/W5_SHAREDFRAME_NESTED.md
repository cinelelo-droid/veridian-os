# W5 lane: SharedFrame nested window delegation (A-D1-6)

Lane `feat/w5-sharedframe-nested`, base `wave1/integration` @
`d7da8670` (post A-D1-1..5: delegated 4 KiB/2 MiB/1 GiB windows +
DERIVE/MAP/UNMAP/PROTECT + DMA-bind all merged).

## Problem

A-D1-1's second named out-of-scope item reads verbatim: *"Nested/
host-driven window over nested guest memory; EPT/NPT-side shadow
sharing (the window delegates the host-side user mapping of guest-RAM
contents — the R0.8 §7.3 backing mechanism)"* — the last named
residual of the SharedFrame frontier. The honest reading splits it
into two legs:

- **Nested-window delegation** — a SharedFrame serving as the derive
  source for a further window ("a window as another window's
  parent"). This is expressible on the existing interval model with
  no new wire shape: the child re-binds the parent's bound gmem,
  confined inside the parent's span, with the CDT edge off the parent
  cap. This leg **landed**.
- **True nested backing / shadow sharing** — a window over memory
  owned by a VM whose own address space is virtualized (L2 gmem), or
  installs into a guest's second-level (EPT/NPT) tables. The model
  cannot host it: every `Vm` object is L1 (`VmBackend`), `GmemMapping
  .hpa_base` is a raw physical address — there is no gmem→gmem
  interval kind to express guest-phys → guest-phys translation — and
  no served VM door creates an L2 guest for such backing to exist.
  Neither half is implementable without new object kinds and new
  doors. This leg **stays deferred** (named honestly in A-D1-6's out
  of scope and the lane's residual).

## Design choice

Same amendment class as A-D1-2/-5: a **field-value/authority
extension on served row 81** — RDI previously admitted only a
GRANT-held `GuestMemory` cap; it now also admits a GRANT-held
`SharedFrame` cap. Same registers, same `RAX = 0 / MAX`; a
GuestMemory source ⇒ A-D1-1 semantics verbatim. Reserved rows stay
reserved; the dispatch census `arms = 82` / `members = 84` is
unchanged.

The semantics are the honest delegation shape:

- **Confinement** — the child window must lie inside the parent's
  `[gpa_base, gpa_end)`: delegation narrows, never widens.
- **Re-binding** — the child stores the parent's bound gmem verbatim
  (`(gmem_id, gmem_generation)` copied through `gmem_handle()`); a
  window cannot delegate across gmem boundaries, and a recycled bound
  gmem refuses even while the parent window stays live (the same
  generation-exact consult the map door carries).
- **Current coverage** — the child re-runs the derive-time committed
  coverage check against the bound gmem's CURRENT interval table; a
  post-derive hole inside the parent's span refuses.
- **Cascade** — the CDT edge hangs off the parent *window* cap, so
  revocation cascades gmem → window → nested window transitively;
  revoking a middle window sweeps every window derived under it while
  the gmem authority stays live.
- **Authority** — the source must hold GRANT on either leg; a
  READ-only window cannot delegate. Child rights are the A-19-4 mask
  `created_cap_rights(SharedFrame, parent.rights)` — it reads
  `cap.rights` only, so a reduced mint yields a commensurately
  reduced child. A-D1-4 `SYS_SHAREDFRAME_PROTECT` demotes live
  installs/PTEs and never writes `cap.rights`: children of a
  PROTECT'd parent mint at the parent's full cap rights (the
  install-level demotion does not propagate; a rights-narrowing
  follow-on is named residual).

## What landed

- `CapabilitySpace::sharedframe_derive` — the source-cptr gate admits
  `GuestMemory | SharedFrame` under GRANT; on the SharedFrame leg the
  parent's `(gmem_handle, [gpa_base, gpa_end))` is read from the live
  window object, the bound gmem is re-checked live
  (`slot_matches_handle(GuestMemory, …)` — the bound-gmem consult the
  map door already carries), the child span is confined inside the
  parent, and the CDT edge derives from the source cap's node. The
  committed-coverage loop is unchanged and now runs against the
  re-bound gmem. Refusal text re-aimed: "…requires a GuestMemory or
  SharedFrame cap with GRANT" / "shared-frame derive source cap is
  stale" / "nested shared-frame window escapes the parent window's
  span".
- `kernel/src/syscall/mod.rs` — the row-81 dispatch arm's comment
  re-aimed (wire shape byte-identical; no `SYS_SHAREDFRAME_DERIVE2`).
- `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` — row-81
  doc rows re-aimed (`gmem/sf_cptr`), `//!` A-D1-6 note adjoined.
- `libveridian/src/syscalls.rs` — `sharedframe_derive`'s first arg
  renamed `gmem_cptr → src_cptr` with the doc re-aimed.
- `docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md` — the
  §8 amendment record; `docs/ring0/ABI-FREEZE-1.0.md` §13 row
  adjoined; manifest rebaked through the gated `--amend` regen;
  `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` deferred-ledger row
  re-scoped.
- Host pins `kernel/tests/r01a-host/src/r_w5_sharedframe_nested.rs` +
  END `pub mod` + sorted MODS/ROWS admissions + the TRACK-U END row +
  the `w5-sharedframe-nested.cmd.txt` sidecar.

## Before/after pins

| shape | before | after |
|---|---|---|
| RDI names a SharedFrame cap (GRANT) | `CapSpace` refuse | child window minted, span ⊆ parent |
| child span vs parent | n/a | outside ⇒ `InvalidMapping`; equal/interior ⇒ admit |
| bound gmem recycled under live parent | n/a | `GmemNotFound` (generation-exact consult) |
| window source without GRANT | n/a | `CapSpace` refuse (same authority gate as gmem leg) |
| post-derive hole in parent span | n/a | `InvalidMapping` — coverage re-checked vs CURRENT table |
| CDT parentage | child of gmem cap | child of the source cap — gmem→window→nested cascade |
| GuestMemory source | A-D1-1 path | byte-identical |
| census | `arms = 81`→`82` at w4 | `arms = 82` / `members = 84` unchanged |

## Evidence class

**host-model only** — no hardware claim. The pins run the production
`CapabilitySpace::sharedframe_derive` body verbatim and drive the real
CDT/revoke/sweep paths: nested + grandchild derive mints re-bound
sub-windows; confinement refusals both directions plus the
boundary-equal and interior admissions; the non-GRANT and stale-window
source refusals; the current-coverage re-check over a post-derive
hole; the W1→W2→W3 revoke cascade (window revoke sweeps descendants,
gmem stays live; bound-gmem revoke sweeps the whole chain); and the
nested window's ordinary `sharedframe_map`/`_unmap` install path
through the re-bound gmem. On metal the same door body runs.

## Out of scope (named in A-D1-6)

- **True nested (L2) gmem backing** — a window whose bound object is
  memory owned by a nested VM. Needs a gmem→gmem interval kind and
  L2-capable VM doors; no served door creates one.
- **EPT/NPT-side shadow sharing** — installs into a guest's own
  second-level tables (the R0.8 §7.3 backing mechanism). The current
  install target is the caller's host-side user vspace; shadow-table
  targets need their own door and consult discipline.
- **UC/IoMem delegation through nested windows** — UC intervals stay
  refused on every leg, same as A-D1-1.
- **Rights widening** — unchanged from A-D1-4's deferral; a parent
  may only mint what it holds.
