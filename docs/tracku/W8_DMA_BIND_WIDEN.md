# W8 lane: bind-perms widening on a live binding (A-D1-12)

Lane `impl/w8-dma-bind-widen`, base `wave1/integration` @ `b77c8ec6`
(post A-D1-1..11: delegated windows + DERIVE/MAP/UNMAP/PROTECT/
DMA_BIND + UC/IoMem + nested delegation + parent-scoped rights
narrowing + rights-tunable bind + bound device-set programming all
merged through the w6/w7 chains).

## Problem

A-D1-10's out-of-scope names the residual verbatim: "Widening a
bound window's domain visibility on a live binding — refused by
design" — the same-domain re-bind door narrows-or-refuses only.
A-D1-11's §8 deferred cell carried the "rights widening" half-row
alongside it. Before this lane, once a window bound a DmaDomain at a
narrow ceiling (say `DMA_PERM_READ`), nothing could grow that
ceiling without tearing the binding down — and the claim ledger's
strict-subset-only re-bind discipline made even a re-stamp-in-place
impossible, so a driver that needed to add write visibility had to
unbind-and-rebind against every installed window, records and all.

This lane arms row 86: `SYS_SHAREDFRAME_DMA_WIDEN` — the widening
half of the rights lifecycle, records-first, on the live binding.

## Semantics

- **`RSI = widen_perms`**, a rights word over the row-79 mask
  alphabet (`DMA_PERM_READ | DMA_PERM_WRITE`); `0 ≡ R|W`
  unrestricted, identical to the bind door's `bind_perms`
  convention. **`RDX = 0`** reserved-in; on success `RDX` carries the
  installs replanted. `RAX = 0` / typed code via `VmmError`'s
  alphabet (`SYS_ERR_VM_DENIED` for the cap/CDT/authority classes,
  `SYS_ERR_VM_INVALID` for the arg/binding classes).
- **The compare is over effective masks** (`0 ≡ R|W` on both sides):
  an identical effective mask is idempotent `Ok(0)` and never
  re-stamps; a word that drops a held bit — narrowing or disjoint —
  refuses `InvalidMapping` ("shared-frame dma widen may only widen
  bound perms") before any record moves. Narrowing stays with row
  79's installs-free strict-subset re-bind — this door is
  widen-only.
- **Gate battery = the bind door's cap alphabet verbatim**, then the
  mask check, then `reserved`, then the binding consults: cap/WRITE/
  CDT/live → out-of-mask `InvalidArgument` → reserved `InvalidArgument`
  → not-bound `InvalidMapping` → dead/recycled domain `InvalidMapping`
  → non-Created/Active lifecycle `InvalidMapping`. The mask refusal
  precedes the binding consult — malformed input fails before state.
- **Records-first ordering**: the ceiling re-stamps
  (`bind_dma_domain(domain, widen_perms)` — same domain, keeps the
  program proof) BEFORE any row moves, so every planted claim row is
  ⊆ the ceiling at every commit; a hardware row never out-grants the
  window's recorded bound.
- **Lockstep widen**: every live install's claim row + window-side
  `SharedDmaInstall` record rewrite in the same hold to
  `install_perms & widen_perms` — the install's own post-demote
  rights still cap the row (a read-only install under a widened
  `R|W` ceiling keeps an `R` row and is not counted; `Ok(n)` counts
  the installs whose row actually grew). Installs whose backing
  frame died are skipped — the unmap/destroy cascade owns their
  drain.
- **Row-found gating for the SLPT twin**: hardware visibility
  mirrors the ledger — the drain + re-plant legs only run when the
  exact claim tuple the record claims is actually found
  (`**row == old_row`), through the domain's stamped `iommu_domain`
  DID and the recorded `dma_programmed_devices` set, first
  still-assigned member (`Ok→break, PermissionDenied→continue,
  Err(_)→break` — the `narrow_shared_dma_claim` re-plant shape).
  Behind `#[cfg(all(feature = "iommu-program", not(test)))]`.
- **Release is symmetric**: the unmap/destroy/domain-free sweeps key
  on exact tuples, so widened rows drop unchanged; protect demotes
  still narrow a widened row in lockstep.

## Surface touched

- `kernel/src/syscall/abi.rs`, `shared/src/syscall_abi.rs` — the
  row-86 const twins (`SYS_SHAREDFRAME_DMA_WIDEN = 86`), the
  register-map row (`sf_cptr | widen_perms | 0 | — | — | — | — | 0
  (RDX=replanted) / MAX`), the `//!` A-D1-12 note, const docs.
- `kernel/src/syscall/mod.rs` — the row-86 dispatch arm (after the
  PROTECT arm), RAX/RDX out-plumbing verbatim.
- `kernel/src/cap/space.rs` — `sharedframe_dma_widen` door (the gate
  battery, effective-mask compare, records-first ceiling re-stamp,
  the per-install record + ledger lockstep rewrite, the row-gated
  drain/replant twin).
- `libveridian/src/syscalls.rs` — `sharedframe_dma_widen` wrapper.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — the deferred cell
  re-scoped (the "rights widening" residual consumed; reserved rows
  now `67–69, 85, 87+`).

## Amendment + pins

Amendment record at
`docs/ring0/decisions/A-D1-12-SHAREDFRAME-DMA-WIDEN.md`; freeze doc
§2 lineage + §13 row + manifest rebake (`freeze_manifest.py
--amend`) cover the drifted members. Pins at
`kernel/tests/r01a-host/src/r_w8_dma_bind_widen.rs` (9 tests): the
cap/arg gate battery with mask-before-binding ordering, the
widen-only effective-mask compare (identical `Ok(0)` incl.
`0 ≡ R|W`, narrowing/disjoint refusals, strict-widen commits on a
zero-install window), the lockstep replant (`Ok(1)` + record/ledger
at `R|W`), the install-caps-the-row leg (R-only install uncounted),
the widen-then-demote lockstep, the symmetric release legs, and the
mechanism + census/bookkeeping battery (TRACK-U 511, arms = 84 /
members = 86 / SYS_* names = 95, kernel/src 155,901, cap/ 16,626,
syscall/ 9,946).
