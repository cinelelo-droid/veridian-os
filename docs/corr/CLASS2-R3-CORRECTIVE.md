# CLASS2-R3-CORRECTIVE — `corr/class-2-r3`

Closes `docs/reviews/REVIEW-CLASS2-R2.md`'s REVISE set (`rev/class-2-r2`,
verdict REVISE — 0c/1M/0m/3n) on the merged class2-r2 deferred-release
machinery (`4e557065` @ merge `24e1a38b`). Scope: kernel IRQ/IOMMU only
(`kernel/src/syscall/{mod,abi}.rs`, `kernel/src/iommu/mod.rs`, host pins).
No frozen wire bytes moved; `MsiRoute`/`BOUND_INTERRUPTS` shapes are
kernel-internal — see §13 note below.

## R-CLASS2-R2-1-1 (M) — CLOSED

**Finding.** The dead-notification ISR sweep cloned `bound`, dropped the
registry, re-took it, evicted on `same_entry`, then parked `bound.msi`
**unconditionally**. When a cross-CPU `unbind`/`reap` released the route
inside the clone→evict window and a rebind re-minted band slot + vector,
the queued stale route drained through an owner-unaware
`release_msi_route` → live IRTE P-cleared + IEC-invalidated, band slot
freed, vector freed — double-release / use-after-re-mint.

**Fix, two mechanisms (both pinned).**

1. *Evict-gated park* — `kernel/src/syscall/mod.rs`: the sweep records
   `let mut evicted = false` / `evicted = true` under the
   `BOUND_INTERRUPTS` hold and runs park + quiesce + mask + reclaim
   print only inside `if evicted`. A stale clone whose entry is already
   gone parks nothing. (Also eliminates the latent double-park of a
   re-delivered dead notification.)
2. *Owner-verdict drain release* — `IommuManager::release_msi_route`
   (`kernel/src/iommu/mod.rs`) now returns `bool`: under the
   SMOKE_MANAGER hold (the lock serializing `alloc_stamped`/`free`) it
   refuses — `contains(index) && owner(index) != Some(tag)` → `false` —
   before touching anything. `drain_orphaned_msi_routes` frees
   `route.vector` only on `true`, so a stale parked route frees neither
   the re-minted band slot nor the re-minted vector. Verdict table:
   - `is_allocated && owner == tag` → release, `true` (happy path);
   - in-band, `owner` is `None`/different tag → `false`, touch nothing
     (a freed slot already had its vector freed by its own release);
   - out-of-band or detached unit → proceed + `true` (the vector is
     still the route's to free; the band bookkeeping is self-skipping).
   Live-path callers (`unbind`, `reap`, the four `cap/space.rs` mint
   unwinds) always see `true` — the route they hold is still owned.

## R-CLASS2-R2-1-2 (n) — CLOSED

`orphan_msi_route`'s `let _ = push` is gone. The bound is now
**structural**: `BOUND_INTERRUPTS_MAX` names the registry's 16, and
`ORPHANED_MSI_ROUTES_MAX = BOUND_INTERRUPTS_MAX` derives the queue's
capacity from it, with `const _: () = assert!(ORPHANED_MSI_ROUTES_MAX >=
BOUND_INTERRUPTS_MAX)`. On the unreachable push-fail arm the leak is
**counted** (`ORPHANED_MSI_ROUTES_DROPPED: AtomicU64`, readable via
`orphaned_msi_routes_dropped()` under `cfg(test)`) and reported via
`serial_println!` under `target_os = "none"` — never silently dropped.

## R-CLASS2-R2-1-3 (n) — CLOSED

The ISR↔syscall edge is documented on the `ORPHANED_MSI_ROUTES` static
and the cheap fix is taken: `spin::Mutex` does not mask interrupts, so
the drain's syscall-side guard take now runs inside
`arch::x86_64::interrupts::without_interrupts` (the `IOAPIC_LOCK`
precedent — lock for cross-CPU exclusion, IRQ-off for the same-CPU-ISR
guarantee). The brief swap can never be preempted by the ISR that wants
the queue, so the same-CPU spin-deadlock edge is gone; only bounded
cross-CPU spins remain. The host-harness leg keeps the plain swap under
`cfg(not(target_os = "none"))` (`crate::arch` is not mounted there —
same gate shape as `ioapic::mask`).

## R-CLASS2-R2-1-4 (n) — CLOSED

Park-on-evict is pinned to the production text — `r1_production_park_
gated_on_evict` binds `let mut evicted = false` before the registry
loop, `evicted = true` inside `same_entry`, and `orphan_msi_route` /
`quiesce_msi_route` / `ioapic::mask` / the reclaim print all inside
`if evicted` — plus the race-model host test
`r1_stale_park_discarded_live_untouched` (unbind+rebind inside the
window → stale sweep parks nothing; a force-parked stale route is
discarded by the owner-verdict drain: live vector stays allocated and
the next bind mints the *next* band slot — a freed live slot would
re-mint the same index). `r1_real_evict_still_parks_and_drains` keeps
the happy path green.

Non-vacuity proof (scratch mutation, throwaway worktree): deleting the
`if evicted` gate fails `r1_production_park_gated_on_evict`;
reverting `release_msi_route` to an owner-unaware release fails both
`r1_release_owner_check_and_verdict` and the race test
(`third.irte_index` re-mints the clobbered slot).

## Re-aims

`Re-aim (class2-r3-corr)` marks flipped pins: `r_class2_r2_rev1`'s three
finding-shape pins (r1 park-gate / r2 push / r3 ISR edge) now bind the
fixed shapes; `r_class2_r2_corr::r2_sweep_parks_before_quiesce` and
`r_class2_corr_rev1`'s queue/registry literal asserts now bind the const
names; `r24_8b`'s registry literal likewise. `successor_admits`
MODS/ROWS sorted inserts admit `r_class2_r3_corr` / `| class2-r3-corr |`.

## §13 note

`BOUND_INTERRUPTS`/`ORPHANED_MSI_ROUTES`/`MsiRoute`/`release_msi_route`
are kernel-internal (MsiRoute carries no `repr(C)`, never crosses the
wire); the dispatch arm bodies at `trigger_hardware_interrupt` are the
frozen-surface class covered by the §13 amendment mechanism — manifest
regen only if the frozen doc bodies drifted (`check-abi-freeze.sh` is
the authority; run in gates below).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p veridian-kernel` + `--features virtio` /
  `bringup-self-tests` / `iommu-program`
- `cargo check -p veridian-kernel -p veridian-shared -p shell -p
  userland_rt -p assistant` + `init` check + `registry` check

Verbatim tails: `kernel/logs/solo-integration/class2-r3-corr.cmd.txt`.
TCG-only evidence; no hardware claims.
