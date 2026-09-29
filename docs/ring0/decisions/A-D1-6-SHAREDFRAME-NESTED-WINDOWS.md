# A-D1-6: SharedFrame nested window delegation (w5-sharedframe-nested)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment: a
  field-value/authority extension on a served row.
  `SYS_SHAREDFRAME_DERIVE`'s source cptr (RDI) previously admitted a
  GRANT-held `GuestMemory` cap only; it now also admits a GRANT-held
  `SharedFrame` cap — a window delegates a sub-window to its own
  delegatee. No register layout changed: same six args, same RAX =
  0 / MAX contract, a GuestMemory source ⇒ byte-identical A-D1-1
  semantics; every pre-amendment caller is byte-compatible, and every
  pre-amendment wire shape a caller could emit is interpreted
  identically (a SharedFrame source was a typed `CapSpace` refusal
  before — never a defined result).

## Context

A-D1-1 named as its second out-of-scope item *"Nested/host-driven
window over nested guest memory; EPT/NPT-side shadow sharing (the
window delegates the host-side user mapping of guest-RAM contents —
the R0.8 §7.3 backing mechanism)"* — and W2's lane doc glosses the
shape as "a SharedFrame as another window's parent". With A-D1-1..5
merged (4 KiB / 2 MiB / 1 GiB delegated windows + DERIVE/MAP/UNMAP/
PROTECT + DMA-bind), that residual is the last named piece of the
SharedFrame frontier.

The residual splits into two legs:

- **Nested-window delegation** — a GRANT-held window serving as the
  derive source for a further window. Expressible on the existing
  interval model with no new wire shape: the child re-binds the
  parent's bound gmem verbatim, confined inside the parent's span,
  CDT edge off the parent cap. **Landed here.**
- **True nested backing / shadow sharing** — a window over memory
  owned by an L2 guest (a VM whose own address space is itself
  virtualized), or installs into a guest's own second-level
  (EPT/NPT) tables. Not implementable on this head: every `Vm`
  object is L1, `GmemMapping.hpa_base` is a raw physical address —
  there is no gmem→gmem interval kind expressing guest-phys →
  guest-phys translation — and no served door creates an L2 guest
  for such backing to exist; shadow-table installs would need their
  own door and consult discipline. **Stays deferred** (named in
  *Out of scope*).

## Semantics

- `SYS_SHAREDFRAME_DERIVE` RDI admits a GRANT-held `SharedFrame` cap
  beside `GuestMemory` — the source-type alphabet on row 81's RDI
  field is the extension. All other gates are verbatim: GRANT
  required on either leg; `require_valid_cdt` + live-object gate on
  the source cap; `dest` CNode resolution and empty-slot checks
  unchanged.
- **Confinement** — on the SharedFrame leg the child window must lie
  inside the parent's `[gpa_base, gpa_end)`; any escape refuses
  `InvalidMapping` ("nested shared-frame window escapes the parent
  window's span"). Boundary-equal spans admit (delegation narrows,
  never widens).
- **Re-binding** — the child records the parent's bound
  `(gmem_id, gmem_generation)` verbatim via `gmem_handle()`: a window
  cannot delegate across gmem boundaries. The bound gmem is then
  re-checked live through the same generation-exact
  `slot_matches_handle(GuestMemory, …)` consult the map door carries
  — a recycled bound gmem refuses `GmemNotFound` even while the
  parent window cap stays live.
- **Current coverage** — the committed guest-RAM coverage loop is
  unchanged and runs against the re-bound gmem's CURRENT interval
  table: a post-derive hole inside the parent's span refuses
  `InvalidMapping`; UC/IoMem granules refuse like holes on every leg.
- **Cascade** — the child's CDT edge derives from the *source* cap's
  node, so on the nested leg the tree is gmem → window → nested
  window: `SYS_CNODE_REVOKE` on a middle window sweeps every window
  derived under it, and revoking the bound gmem cap sweeps the whole
  chain transitively. Refuse-before-commit ordering is unchanged
  (edge derive precedes the registry stamp).
- **Authority** — child rights are the A-19-4 child mask
  `created_cap_rights(SharedFrame, parent.rights)`: a READ-only
  window cannot delegate (the GRANT gate refuses), and a reduced
  mint yields a commensurately reduced child — no widening. The
  mask reads `cap.rights` only: A-D1-4 `SYS_SHAREDFRAME_PROTECT`
  demotes live installs/PTEs and never writes `cap.rights`, so
  children of a PROTECT'd parent mint at the parent's full cap
  rights — install-level demotion does not propagate to derived
  windows (a rights-narrowing follow-on that would propagate it is
  named residual).
- RAX = 0 / MAX; the minted cap lands at the caller-named dest slot —
  identical contract.
- Lifecycle unchanged: ADR-0002's rules carry verbatim on either leg —
  IPC moves the capability only (no mapping on `SYS_SEND`), and
  capability revocation blocks future operations while the recorded
  sweep — not revocation itself — removes installed leaves.

## Surface touched

- `kernel/src/cap/space.rs` — `sharedframe_derive` source gate:
  `CapType::GuestMemory | CapType::SharedFrame` under GRANT, parent
  re-bind + confinement consult, uniform bound-gmem liveness
  consult, CDT edge off the source cap, refusal strings re-aimed.
  (Kernel-internal — not a manifest row beyond the watched body
  hash.)
- `kernel/src/syscall/mod.rs` — the row-81 arm comment re-aimed
  (arm body byte-identical — `body SYS_SHAREDFRAME_DERIVE` sha256
  stable under normalized hashing).
- `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` —
  row-81 doc rows re-aimed (`gmem/sf_cptr`), `//!` A-D1-6 note
  adjoined. (Doc drift only — const rows unchanged.)
- `libveridian/src/syscalls.rs` — `sharedframe_derive`'s first arg
  renamed `gmem_cptr → src_cptr`, doc re-aimed (non-watched).
- `docs/ring0/ABI-FREEZE-1.0.md` — §13 amendment row for this record
  (`ABI-FREEZE-1.0.md` §13 drift).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — deferred-ledger row
  re-scoped: nested-window delegation landed; EPT/NPT-side shadow
  sharing and true L2 gmem backing stay deferred.
- `docs/ring0/decisions/A-D1-6-SHAREDFRAME-NESTED-WINDOWS.md` — this
  file.
- Host-model (non-watched): `kernel/tests/r01a-host/src/
  r_w5_sharedframe_nested.rs` pins; lib.rs END decl + sorted
  MODS/ROWS admissions; TRACK-U END row; sidecar.

## Referenced rows

| Row | Field | Change |
|-----|-------|--------|
| 81 `SYS_SHAREDFRAME_DERIVE` | RDI source-cptr type alphabet | **extended** — `SharedFrame` beside `GuestMemory` (GRANT-held on both legs); a SharedFrame source was a `CapSpace` refusal before |
| 81 `SYS_SHAREDFRAME_DERIVE` | registers / returns / error classes | **unchanged** |
| 82 `SYS_SHAREDFRAME_MAP`, 83 `SYS_SHAREDFRAME_UNMAP`, 78 `SYS_SHAREDFRAME_PROTECT`, 79 `SYS_SHAREDFRAME_DMA_BIND` | every field | **unchanged** — the map/unmap/protect/dma doors operate on the re-bound gmem exactly as on a first-level window |
| 67–69, 84+ reserved rows | — | **unchanged** |
| `arms = 82`, `members = 84`, `match-sites = 1` | dispatch census | **unchanged** — a field-value/authority extension, not a new dispatch member |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- **True nested (L2) guest memory** — a window bound to memory owned
  by a nested VM. The object model has no gmem→gmem interval kind
  (`GmemMapping.hpa_base` is raw physical) and no served door mints
  an L2 guest; both are new-door work.
- **EPT/NPT-side shadow sharing** — the second half of A-D1-1's
  residual verbatim: installs into a guest's own second-level tables
  rather than the caller's host-side user vspace. Needs its own door
  and consult discipline.
- **UC/IoMem delegation** — UC intervals stay refused on every leg,
  unchanged from A-D1-1.
- **Rights widening** — unchanged from A-D1-4's deferral.
- **DMA-bind of a nested window** — `SYS_SHAREDFRAME_DMA_BIND` is
  window-agnostic (the bind consults the window's bound gmem, which
  is identical for nested windows); no behavior change is claimed
  beyond that.

## Disposition

§8 field-value/authority amendment: a previously-refused source-cap
type on served row 81's RDI field gains defined semantics — the same
class as A-D1-2/-5's flag-bit admissions on row 82 — with all
pre-amendment wire shapes interpreted identically. Reserved rows
untouched; dispatch census unchanged. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
