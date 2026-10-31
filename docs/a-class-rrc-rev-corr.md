# a-class-rrc-rev-corr — corrective for `docs/class-rrc-rev-1.md`'s filed findings

Lane: `corr/class-rrc-rev` cut from `rev/class-rrc` @ `3d37aa93`. Source
review: `class-rrc-rev-1`, the adversarial verification of
`a-class-rrc-corr` (`8ecd871c`), verdict `findings-filed`
**0c/1M/1m/3n**. ONE commit `corr class-rrc-rev: ×1`. Production edits
in scope for this lane.

## Scope

All five findings R-CLASS-RRC-REV-1-1..5 in
`kernel/src/{syscall/mod,cap/space,cap/cnode}.rs`. The assigned shape is
the preferred one: **remove the retry/exhaustion design entirely** — the
sweep converges by construction under ONE continuous `CAP_SPACE` hold
spanning capture, compute and stamp for every thread — so there is no
epoch race, no exhaustion tail and no mass clear. The
`IOPORT_MUTATION_EPOCH` machinery is deleted outright (the dispatch
permits "not at all, if the epoch is gone"), which resolves 1-1 at its
root: there is nothing left for `free_slots` or any other door to bump,
hence nothing unprivileged churn can starve. The review's residual pins
in `kernel/tests/r01a-host/src/r_class_rrc_rev1.rs` flip to closure pins
in place (`// Re-aim (a-class-rrc-rev-corr)`); prior-lane pins tripped by
the new END row are re-aimed equal-or-greater with the same marker. Two
dispatch bodies drifted (SYS_CNODE_MOVE, SYS_IOPORT_ENABLE) — ABI §13
row added (`a-class-rrc-rev-corr` → `corr/class-rrc-rev`) and the
manifest regenerated; `cap/space.rs` and `cap/cnode.rs` are not in the
frozen watch set for signatures, so only the two `body` rows drift.

## Closures — 5/5

- **R-CLASS-RRC-REV-1-1 (minor) — closed at the root.** The starvable
  mechanism is gone rather than narrowed: `IOPORT_MUTATION_EPOCH`,
  `ioport_mutation_epoch()`, `bump_ioport_mutation_epoch()` and
  `IOPORT_RECOMPUTE_ATTEMPTS` are deleted tree-wide from `kernel/src`
  (zero occurrences). `CNode::insert`/`remove` revert to the single
  `bump_cap_mutation_epoch()` seal and `free_slots` keeps exactly that
  one bump — since the sweep no longer consults any epoch, an
  unconditional bump would be a dead write, not a starvation vector.
  The claimed property now holds *by construction*: no cap mutation of
  any kind can retire an in-flight sweep, because the sweep computes
  and stamps under the same hold that serializes every mutation.
- **R-CLASS-RRC-REV-1-2 (major) — closed.**
  `recompute_ioport_ranges` is now:

  ```rust
  let space = crate::cap::space::CAP_SPACE.lock();          // held for the WHOLE sweep
  for idx in 0..scheduler::MAX_THREADS {
      let _ = scheduler::with_tcb_mut(idx, |tcb| {          // THREADS[idx] under CAP_SPACE
          tcb.allowed_io_ranges = match tcb.cspace_root.clone() {
              Some(root_cap) if space.cap_usable(&root_cap) =>
                  space.ioport_ranges_for_root(root_cap.object_handle().id),
              _ => [None; crate::sched::tcb::MAX_IO_RANGES],
          };
      });
  }
  ```

  Capture (`cspace_root` read), compute (`cap_usable` +
  `ioport_ranges_for_root`) and stamp (`allowed_io_ranges =`) are one
  indivisible step per thread, nested inside the single space hold —
  the snapshot can never mix pre- and post-mutation state, so no
  restamp is ever owed and no thread's grant is cleared by another
  domain's churn. A thread whose root is absent, dead or recycled is
  cleared by its own `cap_usable` verdict — fail-closed, same as the
  old else-branch, and a revoked range can never stay live because the
  mutation that revoked it is serialized *before* the stamp inside the
  same hold. **Lock order — verified, not assumed:** the ratified
  order is `CAP_SPACE → CORE_QUEUES → THREADS[idx]` (per-slot mutexes);
  `ipc_deposit_and_commit` (`cap/space.rs`) is the existing
  CAP_SPACE → THREADS[peer] precedent, and `sched/scheduler.rs`
  documents both directions ("CAP_SPACE → THREADS is the established
  order", "CAP_SPACE must never be taken under THREADS/CORE_QUEUES").
  The leaf locks nested inside (`CDT` via `cap_usable`, `CNODE_POOL`
  via `ioport_ranges_for_root` → `cnode.get`) take nothing outward, and
  the ISR-visible path (`timer_tick`) acquires `CAP_SPACE`/
  `CORE_QUEUES` only via `try_lock` — non-blocking, so an interrupt
  landing mid-sweep defers itself instead of deadlocking the hold.
  Every caller invokes the sweep post-hold (SYS_PROCESS_EXIT after
  `destroy_cspace` returns, the MOVE/REVOKE arms after their space
  calls, the two self-test fns, both component-manifest teardown
  doors), so no caller holds CAP_SPACE across the call.
- **R-CLASS-RRC-REV-1-3 (nit) — closed.** The MOVE arm's pre-move
  `lookup_cap` probe is deleted: `move_cap_between_slots` (both the
  `CapabilitySpace` method and the free wrapper) now returns
  `Result<bool, &'static str>` where the `bool` is the moved cap's
  IoPort-ness computed inside the same `CAP_SPACE` hold that performs
  the move. The `Ok(moved_ioport) → recompute_ioport_ranges()` arm is
  unchanged in shape; the flag can no longer observe a different cap
  than the one the move actually transported.
- **R-CLASS-RRC-REV-1-4 (nit) — closed.** The cross-root
  `SYS_IOPORT_ENABLE` arm fuses check and write: `CAP_SPACE.lock()`
  outer, `with_tcb_mut(target_idx, …)` inner (the ratified order), with
  the target's generation AND `cspace_root` identity revalidated
  in-hold (`thread cspace root changed since the capability probe`),
  the coverage predicate `ioport_ranges_for_root(target_root.id)`
  evaluated inside the same combined hold, and only then
  `grant_io_range(tcb, start, end)`. No window exists between coverage
  and stamp — a revoke cannot interpose. The same-root branch keeps
  its generation revalidation and gains the shared `grant_io_range`
  helper (first-vacant-slot install; `Ok(())` on an already-present
  duplicate; a typed refusal when `MAX_IO_RANGES` is exhausted).
- **R-CLASS-RRC-REV-1-5 (nit) — closed.** `reclaim_pass`'s
  destroyed-tree slot loop (`for &id in scope.tree.iter()` →
  `cnode.remove(i)`) now sets `report.removed_ioport = true;` when the
  retired cap is `CapType::IoPort`, so the tree's own top-level IoPort
  slots drive the sweep the same as foreign-cspace corpses.
  `report.removed_ioport = true;` census: 2 sites.

## Recount

`kernel/src`: **246 files / 148,266 LoC / 571 unsafe / 135 asm!** —
re-derived at this lane's HEAD (148,366 → 148,266 net −100: the epoch
static, accessor, bumper, attempt bound, retry scaffold and exhaustion
tail removed; the single-hold sweep, `grant_io_range` helper and lane
comments added). `docs/` + ledger + manifest cells follow the usual
lane deltas; pin-module `r_class_rrc_rev1` flips in place (no new
`pub mod`).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — **GREEN** (verbatim tail in the sidecar).
- `bash tools/check-abi-freeze.sh` — **PASS** after the §13 row + manifest regeneration.
- `cargo check -p veridian-kernel` — **clean** (536 warnings, the established baseline).
- `cargo check -p veridian-kernel --features bringup-self-tests` — **clean** (the gated paths were verified untouched by this diff, checked anyway as a guard).
- `cargo check -p veridian-kernel --target x86_64-unknown-none --features component-manifest` — **clean** (the teardown-door callers live behind this feature).
