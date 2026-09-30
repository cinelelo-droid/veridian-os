# A-D1-12: SharedFrame DMA-bind-perms widening — `SYS_SHAREDFRAME_DMA_WIDEN` on row 86

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. One
  additive served row at **86**, allocated out of the `_` arm's
  previously undeclared space (row 85 is named for the
  `SYS_SHAREDFRAME_DMA_UNBIND` chain; rows 67–69 unchanged — no
  reserved row consumed): `SYS_SHAREDFRAME_DMA_WIDEN` — widen a
  live bound window's domain-visibility ceiling on its live
  binding. Every other row's wire shape is unchanged.

## Context

A-D1-10 landed the `bind_perms` ceiling and named its residual
verbatim in its own Out-of-scope: *"Widening a bound window's
domain visibility on a live binding — refused by design
(re-binding a *different live* domain is still refused; the
ceiling only narrows, mirroring A-D1-4/A-D1-8's demote-only
discipline)."* A-D1-11 (whole bound device-set) then repeated it:
*"rights widening stay deferred."* This amendment consumes the
named item: the demote-only discipline stands (narrowing and
disjoint words still refuse), and the widen direction — the one
shape the existing doors structurally refuse — gets its own row.

## Semantics

- `SYS_SHAREDFRAME_DMA_WIDEN` (86) — RDI = SharedFrame CPtr
  (WRITE — the same gate every window-mutating door carries),
  **RSI = `widen_perms`**, RDX = 0 reserved-in. RAX = 0, **RDX =
  installs replanted**.
- `widen_perms` is a rights word over
  `DMA_PERM_READ | DMA_PERM_WRITE` — the row-79 mask alphabet.
  Bits outside the mask refuse `InvalidArgument` — malformed
  input fails before any binding state is consulted; `0 ≡ R | W`
  (the unrestricted default) exactly as on row 79.
- The cap-side alphabet is the bind door's verbatim: CNode live →
  SharedFrame cap + WRITE → CDT valid → named object live.
- Binding-state gates: the window must be dma-bound (else
  `InvalidMapping`), the bound domain must be live (dead/recycled
  → `InvalidMapping`) and in a `Created | Active` lifecycle.
- **Widen-only compare** — over effective masks (`0 ≡ R | W`):
  an identical word ⇒ `Ok(0)` idempotent; a word that drops a
  currently-held bit — narrowing or disjoint — refuses
  `InvalidMapping` before any record moves (narrowing stays with
  row 79's strict-subset installs-free re-bind discipline);
  otherwise the word strictly widens the recorded ceiling.
- **Records-first ordering.** The ceiling re-stamps FIRST —
  every planted row is ⊆ the ceiling at every commit, so a
  hardware row never out-grants the window's recorded bound —
  then each live install's planted domain row widens in lockstep:
  the window-side `SharedInstall.dma.mapping` record rewrites to
  `install_perms & widen_perms` (the install's own post-demote
  rights still cap the row — widening never resurrects a
  protect-demoted bit, and an install whose row already equals
  its widened word does not move or count), and the domain-side
  claim-ledger row is rewritten in place by its exact claim
  tuple.
- **SLPT-twin replant.** Hardware visibility mirrors the ledger:
  when the claim row is actually found on a DID-stamped domain
  and the window's recorded device-set is non-empty, the twin
  drains (`unmap_domain_iova`) and replants at the widened word
  (`map_domain_iova`) in the same hold — the same two-step
  `narrow_shared_dma_claim` runs on demote — through the first
  still-assigned member of the recorded set (`PermissionDenied`
  falls through to the next member, every other error fails
  closed). An absent claim row (a domain-side `SYS_DMA_UNMAP`
  already released it) or an unstamped/unprogrammed window skips
  the twin legs — the ledger stays the authority record, never
  an untraceable grant.
- Lifecycle unchanged: the unmap/destroy cascades release each
  install's (widened) domain row by exact-match, and a
  `SYS_DMA_UNMAP`-released row's record stays consistent — the
  paired bookkeeping survives as bookkeeping.
- A bound window with zero live installs widens its ceiling alone
  (`Ok(0)`) — the stamped word governs the installs a later
  `SYS_SHAREDFRAME_MAP` plants; the same door widens what row
  79's re-bind discipline refuses on an installed window.

## Surface touched

- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` —
  `SYS_SHAREDFRAME_DMA_WIDEN` `86` adjoined past
  `SYS_SHAREDFRAME_DMA_PROGRAM` (const rows + `//!` register-map
  row + the `//!` A-D1-12 amendment note adjoined on the shared
  twin).
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/
  `body` row (`SYS_SHAREDFRAME_DMA_WIDEN` →
  `space.sharedframe_dma_widen`, RDI=sf cptr + WRITE, RSI=
  `widen_perms`, RDX=0 reserved-in / installs-replanted out) in
  `_`-arm space; `match`-site count unchanged.
- `kernel/src/cap/space.rs` — the `sharedframe_dma_widen` door:
  the cap/binding gate battery, the effective-mask widen-only
  compare, the records-first ceiling re-stamp
  (`bind_dma_domain`'s same-domain stamp — the program proof
  survives), the per-install record + claim-row lockstep rewrite
  (`update_install_dma_perms`), and the gated SLPT drain+replant
  through the recorded device-set (kernel-internal, unwatched
  beyond the watched body hash).
- `libveridian/src/syscalls.rs` — `sharedframe_dma_widen`
  wrapper (implementation leg, non-watched).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the Deferred cell
  re-scoped (the "rights widening" residual consumed; reserved
  numbers `85+` → `85, 87+`).
- `docs/ring0/decisions/A-D1-12-SHAREDFRAME-DMA-WIDEN.md` — this
  file adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2
  census cells (implemented-row enumeration names row 86,
  seven→eight more implemented rows, `SYS_*` names 94→95 over
  85→86 rows, the `_`-arm note re-aims `≥85` → `85, ≥87`,
  dispatch member paragraphs 85→86, the lineage paragraph gains
  the A-D1-12 boundary), §12 count 85→86 + the §13 record row and
  the doc-hash rows for this amendment.

## Referenced rows

| Row | Relationship |
|---|---|
| 86 `SYS_SHAREDFRAME_DMA_WIDEN` | this amendment — new served row |
| 79 `SYS_SHAREDFRAME_DMA_BIND` | mask alphabet + ceiling record shared verbatim |
| 82 `SYS_SHAREDFRAME_MAP` | installs the widened ceiling governs at plant |
| 78 `SYS_SHAREDFRAME_PROTECT` | demote leg stays authoritative — a demoted bit never resurrects |
| 84 `SYS_SHAREDFRAME_DMA_PROGRAM` | recorded device-set + DID stamp consulted for the twin legs |
| 83 `SYS_SHAREDFRAME_UNMAP` / destroy / `SYS_DMA_UNMAP` | release the widened rows verbatim |
| 85 `SYS_SHAREDFRAME_DMA_UNBIND` | named-neighbor — the adjacent reserved number (its own chain) |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- Narrowing a live bound window's ceiling — refused on this row
  by design; row 79's strict-subset re-bind on an installs-free
  window remains the only narrowing door.
- Per-install widening — the ceiling is a window property;
  installs rows narrower than the ceiling (a read-only install
  under a `R | W` ceiling) stay narrow.
- A ceiling inspection door — `dma_bind_perms` stays a
  kernel-side record; no readback arg is allocated.
- Re-programming refusal surface for hardware — the twin replant
  is fail-closed `let _ =` like `narrow_shared_dma_claim`; a
  member that cannot replant leaves the row drained with the
  ledger intact (the detached-member case verbatim).
- Nested-window propagation — a derived child's binding is its
  own (`dma_binding: None` at mint); widening a parent does not
  touch a child's ceiling.
- `reclaim_pins` — installs are still not DMA pins for the
  reclaim thread's purposes (A-D1-1/A-D1-3/A-D1-10 verbatim).

## Disposition

§8 amendment: one additive served row at 86 out of the `_` arm's
previously undeclared space (no reserved row consumed; 67–69
unchanged), closing A-D1-10's verbatim residual — the live-binding
widen direction. RAX = 0 (RDX = installs replanted); the refusal
alphabet is `SYS_ERR_VM_DENIED` (cap/WRITE/CDT/liveness) +
`SYS_ERR_VM_INVALID` (mask/reserved/binding-state) — the
`VmmError` door family verbatim. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
