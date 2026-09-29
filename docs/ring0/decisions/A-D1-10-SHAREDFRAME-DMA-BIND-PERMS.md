# A-D1-10: SharedFrame DMA-bind rights word — `bind_perms` on row 79

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Arg
  extension on served row **79**: `SYS_SHAREDFRAME_DMA_BIND`'s RDX
  cell (previously `—`, ignored by the door) becomes the defined
  `bind_perms` word — the *previously-ignored-becomes-defined* arg
  class (RDX was never refused; today's callers all pass 0 or an
  ignored value, and `0` is exactly the pre-amendment semantics).
  No row added, removed, or re-typed; the same-row arg table gains
  one defined cell; every other row's wire shape is unchanged.

## Context

A-D1-3 landed the DMA-domain binding door and named its residual
verbatim in its own Out-of-scope: *"Per-install/perms configuration —
bound installs always plant R|W rows over the 4 KiB page; a
**rights-tunable bind arg** is future ABI headroom on a row this
amendment does not allocate."* A-D1-4 (`SYS_SHAREDFRAME_PROTECT`)
then made the install's effective rights mutable under a demote-only
discipline, and A-D1-8 gave demotion a per-page bound ledger — but
the domain-side row a bound install plants still carried only the
install's `map_flags`, leaving a device-owning domain no way to hold
read-only visibility over a writable window page. This amendment
allocates the named headroom: the RDX arg row 79 already carries in
the register map becomes the domain-visibility ceiling the window is
bound under.

## Semantics

- `SYS_SHAREDFRAME_DMA_BIND` (79) — RDI = SharedFrame CPtr, RSI =
  DmaDomain CPtr, **RDX = `bind_perms`**; RAX = 0, out-shape
  unchanged. The cap/authority/CDT alphabet is A-D1-3's verbatim.
- `bind_perms` is a rights mask over
  `DMA_PERM_READ | DMA_PERM_WRITE` (the `DmaMapping.perms` alphabet).
  Bits outside the mask refuse `InvalidArgument` — malformed input
  fails before any binding state is consulted.
- `bind_perms == 0` is the unrestricted default — pre-amendment
  callers bind exactly the A-D1-3 semantics (`install_perms &
  (R | W)`) with zero behavioral drift.
- A nonzero word is the window's **domain-visibility ceiling**: each
  bound `SYS_SHAREDFRAME_MAP` plant narrows its planted domain row to
  `install_perms & bind_perms` — pure narrowing (`&`), never a
  widening past the install's own effective rights (which already
  reflect cap rights and the A-D1-8 bound ledger).
- **Empty effective perms refuse.** A bound install whose ceiling
  empties the row (`install_perms & bind_perms == 0` — e.g. a
  W-ceiling bind over a read-only install) refuses `InvalidMapping`
  inside the bound consult — strictly before the PTE commits and
  before the frame-side record is ever written, so on this path
  nothing exists to unwind: a bound plant claims a domain row, so a
  row-less plant is refused rather than planting bookkeeping that
  lies. (The `add_install`-failure unwind that does run post-commit
  is a separate clause — a record-capacity refusal, not this
  consult.)
- **Same-domain re-bind discipline.** Re-binding the same live
  domain compares effective masks (`0 ≡ R | W`): an identical word
  stays idempotent `Ok(0)`; a strict subset re-stamps the ceiling
  (narrowing-only update — still gated on the no-live-installs
  refusal, so the stamped word always precedes the installs it
  narrows); a widening or disjoint word refuses `InvalidMapping`
  ("shared-frame dma re-bind may only narrow bound perms"). A
  different *live* domain still refuses; a dead domain's record is
  stale and re-binds with the new word, exactly as before.
- **Protect lockstep.** `SYS_SHAREDFRAME_PROTECT`'s demote leg narrows
  the planted domain row with the install — the row mirrors the
  install's effective rights, so demoting `W → R` narrows the row's
  `perms` in place, and a demotion that empties the row
  (`W`-only plant demoted read-only) drops the row and its
  `dma_ref_count` the way `SYS_SHAREDFRAME_UNMAP` does. The
  `SharedInstall`'s `SharedDmaInstall` record rewrites in the same
  pass (or drops with the row) — no stale wider visibility survives
  a demotion.
- Lifecycle unchanged: the window's unmap/destroy cascades release
  each install's (possibly narrowed) domain row by exact-match, and
  the domain's own free sweeps its side symmetrically.

## Surface touched

- `kernel/src/cap/space.rs` — `SharedFrameObject.dma_bind_perms`
  field + `dma_bind_perms()` accessor + `bind_dma_domain(domain,
  perms)` stamp + `update_install_dma` exact-match record rewrite;
  `sharedframe_dma_bind` gains the `bind_perms` arg, the out-of-mask
  refusal, and the same-domain narrow-only re-bind discipline;
  `sharedframe_map` narrows the planted `DmaMapping.perms` under the
  bound ceiling and refuses an empty effective row pre-commit;
  `update_shared_install_flags` narrows the planted row in lockstep
  on demote (kernel-internal, unwatched beyond the watched body
  hash).
- `kernel/src/syscall/mod.rs` — the row-79 dispatch arm passes
  `frame.rdx` into the door (previously the arm ignored RDX).
- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` — the
  `//!` register-map row's RDX cell `—` → `bind_perms`, the
  const-row doc re-aimed, the A-D1-10 amendment note adjoined.
- `libveridian/src/syscalls.rs` — `sharedframe_dma_bind` gains the
  `bind_perms` arg wired into RDX (non-watched).

## Referenced rows

| Row | Relationship |
|---|---|
| 79 `SYS_SHAREDFRAME_DMA_BIND` | this amendment — RDX defined |
| 82 `SYS_SHAREDFRAME_MAP` | consults the ceiling at plant |
| 78 `SYS_SHAREDFRAME_PROTECT` | narrows planted rows in lockstep |
| 83 `SYS_SHAREDFRAME_UNMAP` / destroy | release narrowed rows verbatim |
| 61 `SYS_DMA_DOMAIN_FREE` | sweeps the domain side symmetrically |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- Widening a bound window's domain visibility on a live binding —
  refused by design (re-binding a *different live* domain is still
  refused; the ceiling only narrows, mirroring A-D1-4/A-D1-8's
  demote-only discipline).
- A bind-perms inspection door or a per-install rights arg on
  `SYS_SHAREDFRAME_MAP` — the ceiling is a bind-time property; rows
  narrower than the ceiling (a read-only install under a `R|W`
  ceiling) need no new arg.
- Hardware IOMMU programming of narrowed rows — the planted row is
  still a claim-ledger record (A-D1-3's carve-out honored): a
  DID-stamped domain refuses at bind and at map as before.
- Nested-window bind inheritance — a derived child is unbound at
  mint (`dma_binding: None`, `dma_bind_perms: 0`) regardless of the
  parent's binding; binding a child window is its own door call.
- `reclaim_pins` — installs are still not DMA pins for the reclaim
  thread's purposes (A-D1-1/A-D1-3 verbatim).

## Disposition

§8 amendment: one previously-ignored arg cell becomes defined on
served row 79 — the `bind_perms` domain-visibility ceiling closing
A-D1-3's verbatim residual. `bind_perms = 0` reproduces the
pre-amendment semantics byte-for-byte, so every existing caller is
wire-compatible. Manifest regenerated via
`tools/freeze_manifest.py --amend`.
