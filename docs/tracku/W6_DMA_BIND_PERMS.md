# W6 lane: rights-tunable bind arg on DMA_BIND (A-D1-10)

Lane `impl/w6-dma-bind-perms`, base `wave1/integration` @ `dd5710e3`
(post A-D1-1..9: delegated windows + DERIVE/MAP/UNMAP/PROTECT/
DMA_BIND + UC/IoMem + nested delegation + parent-scoped rights
narrowing all merged).

## Problem

A-D1-3's out-of-scope names the residual verbatim: the bind door has
no way to bound the *domain visibility* a bound window's installs
claim — every bound install plants the full `R|W`-family row
(`install_perms`) into the domain's claim ledger, unconditionally.
`SYS_SHAREDFRAME_DMA_BIND` (row 79) also ignored its `RDX` argument —
a defined-but-dead register.

This lane makes `RDX` defined: a **domain-visibility rights word**
over `DMA_PERM_READ | DMA_PERM_WRITE`, the `previously-ignored-
becomes-defined` arg class.

## Semantics

- **`bind_perms == 0` is today's semantics exactly** — unrestricted.
  The object's `dma_bind_perms` stays `0`, every bound install plants
  `install_perms` (R; +W for writable installs).
- **A nonzero `bind_perms` narrows**: rows plant
  `install_perms & bind_perms` — pure narrowing (`&`), the ceiling
  can never widen an install's own perms.
- **Empty effective perms refuses** — an install the ceiling empties
  (e.g. a W-only ceiling over a non-writable install) fails
  `InvalidMapping` inside the bound consult, before the PTE commits:
  a bound plant with no domain visibility would leave the window-side
  `SharedDmaInstall` record claiming a row the ledger never planted.
- **Out-of-mask bits refuse** the bind itself — `InvalidArgument`
  ("unknown dma bind perms"), checked on both the unbound and the
  re-bind paths, before any state moves.
- **Same-domain re-bind operates on the effective mask** (`0 ≡ R|W`):
  an identical effective mask is idempotent `Ok`; a strict subset
  narrows the live ceiling (the installs-live and domain-lifecycle
  refusals still gate the re-stamp); widening — including the
  implicit `→0` widening — or disjoint refuses `InvalidMapping`.
  A different LIVE domain still refuses; a dead/recycled domain
  still lets the next bind replace the stale binding.
- **Protect narrows planted rows in lockstep** — `SYS_SHAREDFRAME_
  PROTECT` demoting a writable install to read-only narrows its
  planted row `R|W → R` inside the same commit; under a W-only
  ceiling the row empties and drops (refcount released, the install's
  `dma` record cleared). The ledger never claims visibility the
  install no longer has.
- **`SYS_DMA_UNMAP` / `SYS_DMA_DOMAIN_FREE` release symmetrically** —
  the sweeps key on exact records, not perms, so narrowed rows drop
  unchanged.

## Surface touched

- `kernel/src/syscall/mod.rs` — dispatch arm passes `frame.rdx`.
- `kernel/src/syscall/abi.rs`, `shared/src/syscall_abi.rs` — row-79
  register-map cell (`bind_perms`), const docs, A-D1-10 note.
- `kernel/src/cap/space.rs` — `SharedFrameObject.dma_bind_perms: u8`
  (defaults 0) + accessor + `bind_dma_domain` gains the perms word;
  `sharedframe_map` bound consult empties refuse + plant narrows;
  `sharedframe_dma_bind` mask check + effective-mask re-bind;
  `update_shared_install_flags` narrows the planted row in lockstep
  (`update_install_dma` rewrites the paired record exact-match).
- `libveridian/src/syscalls.rs` — `sharedframe_dma_bind` wrapper
  carries `bind_perms` into `rdx`.

## Amendment + pins

Amendment record at
`docs/ring0/decisions/A-D1-10-SHAREDFRAME-DMA-BIND-PERMS.md`; freeze
doc §13 row + manifest rebake (`freeze_manifest.py --amend`) cover the
drifted members. Pins at
`kernel/tests/r01a-host/src/r_w6_dma_bind_perms.rs` (9 tests): the
RDX=0 back-compat legs, the ceiling-narrowing matrix, the
empty-effective refusal, the out-of-mask refusal, the same-domain
re-bind discipline (idempotent / narrow / refuse-widen-or-disjoint /
different-live-domain), the lifecycle release legs, the protect
lockstep, source-shape pins, and the census/bookkeeping battery.
