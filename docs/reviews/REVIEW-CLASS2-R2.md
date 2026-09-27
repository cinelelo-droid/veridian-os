# REVIEW-CLASS2-R2 — adversarial review of the class2-r2-corr corrective

Date: 2026-09-27. Branch `rev/class-2-r2` off `hoplite/parion-f1e092d0`
tip `11f7f9ac` (the corrective is merged: `4e557065` at merge
`24e1a38b`). Review lane — findings filed, no code fixed (pin module +
this report + ledger row + sidecar only; zero kernel/src bytes moved).
Commit `class2-r2-rev-1: ×1`; pins module `r_class2_r2_rev1`
(`kernel/tests/r01a-host/src/r_class2_r2_rev1.rs`).

Under review: `docs/corr/CLASS2-R2-CORRECTIVE.md` — 4/4 findings of
`docs/reviews/REVIEW-CLASS2-CORR.md` (REVISE 0c/0M/2m/2n) claimed
closed: R-1 the IRTE present-bit `write_volatile` moved inside the
`SMOKE_MANAGER` try-lock closure; R-2 the dead-notification ISR sweep
parks evicted routes on `ORPHANED_MSI_ROUTES` (bounded 16) drained by
both release paths; R-3 the report-header `×7→×1` erratum; R-4
`stamp_seq` refuse-at-`u64::MAX`.

Verdict: **REVISE** — `0c/1M/0m/3n` (0 critical / 1 major / 0 minor /
3 notes). R-1, R-3, R-4 verify at mechanism level and R-2's queue is
sound in its happy path — bounded, leaf, drained by both release paths,
ISR-side work O(1) with no allocation — but the sweep parks
`bound.msi` **whether or not its registry evict matched**: a stale
route (already released by a cross-CPU `unbind`/`reap` in the
clone→evict window, then re-minted) is parked unconditionally, and the
drain's `release_msi_route` frees band slot + IRTE + vector with no
owner check. The R-2 fix introduced a double-release/live-clobber of a
re-minted binding the audit's original code never had (pre-fix the
sweep's only deferred act was the tag-gated quiesce — safe by
construction; the park carries no such gate).

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|----------------------------|------------------|
| R-CLASS2-R2-1-1 | M | `kernel/src/syscall/mod.rs:7593-7602` + `kernel/src/syscall/abi.rs:678-685` + `kernel/src/iommu/mod.rs:992-999` | park is unconditional on eviction success; drain release is owner-unaware — stale-route double-release / re-minted-binding clobber under SMP teardown race | new R-2 machinery |
| R-CLASS2-R2-1-2 | n | `kernel/src/syscall/abi.rs:669` | `let _ = push` swallows a (invariant-unreachable) failed orphan silently — no debug assert or counter keeps the bound honest | cosmetic |
| R-CLASS2-R2-1-3 | n | `kernel/src/syscall/abi.rs:660,680` + `kernel/src/syscall/mod.rs:7602` | `spin::Mutex` taken in both ISR (park) and syscall (drain) context without IRQ masking — same-CPU IRQ-preemption spin deadlock shape; identical pre-existing class as `BOUND_INTERRUPTS` (ISR locks it at 7545/7579) — inherited, not new | systemic note |
| R-CLASS2-R2-1-4 | n | `kernel/tests/r01a-host/src/r_class2_r2_corr.rs:274-285,438-453` | the behavioral pins drive a host *replica* (`sweep_evict_and_park`) and the source pin binds park<quiesce order only — nothing pins park-on-evict, which is exactly where the R-1 finding lives | pin gap |

## R-CLASS2-R2-1-1 — unconditional park + owner-unaware drain (major)

The sweep shape (`kernel/src/syscall/mod.rs:7579-7606`):

```rust
let mut registry = BOUND_INTERRUPTS.lock();
for slot in registry.iter_mut() {
    let same_entry = slot.as_ref().map_or(false, |entry| /* irq+cdt_node+cdt_gen */);
    if same_entry {
        *slot = None;            // evict only when matched
    }
}
drop(registry);
if let Some(route) = bound.msi {
    crate::syscall::orphan_msi_route(route);   // ← unconditional
    crate::iommu::quiesce_msi_route(&route);   // tag-gated inside — safe
}
```

`bound` was cloned at `:7545` under a registry hold, then dropped.
Between the clone and the evict a cross-CPU teardown can already own
the entry:

- CPU B runs `reap_dead_bound_interrupts` or `unbind_irq_lines_for_claim`
  (claim death — the same event that usually kills the notification),
  evicts the entry, and calls `release_msi_route(&route)` +
  `MSI_VECTORS.free(route.vector)` — the band slot is freed and the
  vector returned.
- A fresh `SYS_INTERRUPT_MSI_BIND` re-mints: `alloc_stamped` is
  top-down, so the just-freed highest index is re-issued with a NEW
  owner tag; the freed vector is likewise re-issued.
- CPU A's evict now finds no `same_entry` (slot empty, or a new entry
  on the same irq whose `cdt_node`/`cdt_gen` differ) — **but the park
  runs anyway**: the stale `route` is queued.
- The next `drain_orphaned_msi_routes` calls
  `release_msi_route(&route)` → `unprogram_msi_irte` writes `P=0` +
  `slot+1=0` on `route.irte_index` **unconditionally** and IEC
  invalidates it (`intel_vtd.rs:1437-1440`), `irte_band.free` clears
  the live owner's tag bit, and `MSI_VECTORS.free(route.vector)`
  returns a vector a live binding still owns.

Consequences: a live, successfully-bound MSI route has its IRTE
cleared out from under it (silent delivery death while the cap claims
bound), its band slot returns to the free list so a third bind re-mints
the same index (two live routes alias one IRTE slot — later teardown of
either clobbers the other), and its vector returns to the allocator
(vector aliasing across bindings). Same blast radius class as the
audit-filed F-CLASS-2-2 teardown clobber — hence major, and it lives in
machinery R-2 added.

Why the invariant doesn't save it: the report's bound claim —
"an entry is orphaned at most once; `BOUND_INTERRUPTS` ≤ 16 ⇒ queue can
never overflow" — is true of *registered* entries but the park is not
mechanically tied to an actual eviction. The stale-park route is no
longer registered (its slot was already freed), so it is exactly the
case the bound assumes away.

Fix shape (for the next corrective): record `evicted` inside the
registry hold (`*slot = None; evicted = true`) and gate park + quiesce
on it — the sweep only parks what it evicted. Belt+braces (cheap, the
primitive exists): `release_msi_route` in the drain could skip the
unprogram/free unless `unit.irte_band.owner(route.irte_index) ==
Some(route.irte_owner_tag)` — mirrors the quiesce's tag gate at drain
time and fails closed on any stale park that slips through.

## R-CLASS2-R2-1-2 — silent `push` drop (nit)

`orphan_msi_route` does `let _ = ORPHANED_MSI_ROUTES.lock().push(route)`
(abi.rs:669). The 16-slot bound genuinely cannot overflow (registry
capacity 16, orphan-once per registered entry) — but if a future edit
broke the orphan-once invariant the failure mode is a silent
band+vector+IRTE leak, the exact bug R-2 exists to kill. A
`debug_assert!`/counter or `#[allow]`-style honest comment on the
unreachability keeps the claim mechanical.

## R-CLASS2-R2-1-3 — new ISR↔syscall spin-lock edge (nit, systemic)

`ORPHANED_MSI_ROUTES` is `spin::Mutex` — no interrupt masking. The ISR
parks under it; `drain_orphaned_msi_routes` holds it for the
`mem::swap` in syscall context. An IRQ landing on a CPU mid-swap spins
forever. This is the identical hazard class the sweep already runs on
`BOUND_INTERRUPTS` (locked in the ISR at :7545/:7579 and held by
`unbind`/`reap` syscall paths) and `with_notification_mut`/scheduler
takes — the kernel's standing interrupt-locking contract already covers
or lacks this; flagged so the new lock is on the record, not because it
introduces a new class.

## R-CLASS2-R2-1-4 — pin gap on the parking condition (nit)

`r2_orphan_churn_leak_free`/`r2_unbind_drains_orphans`/
`r2_reap_drains_orphans` exercise `sweep_evict_and_park` — a host-side
replica that always parks a *successfully evicted* route — and
`r2_sweep_parks_before_quiesce` asserts only textual ordering. No pin
fails when the park runs without a matching evict (demonstrated: the
buggy shape is what HEAD carries). A `park`-on-`evicted` source pin
(`orphan_msi_route(` inside a `same_entry`-gated scope, or an explicit
`evicted` flag assert) closes it.

## Verified sound (mechanism level)

- **R-1** — verdict AND `write_volatile` inside the
  `try_lock().map(|manager| …)` closure; guard live at the write; no
  lock take inside the closure (leaf preserved). Scratch-mutation
  probe: moving the write after `.unwrap_or` flips both
  `r1_quiesce_write_after_guard_drop` and
  `r1_guarded_closure_is_leaf_and_holds_the_write` — non-vacuous.
- **R-2 happy path** — queue bounded at registry capacity; evict-then-
  park order makes double-orphan impossible for registered entries;
  drain swaps under the guard then releases outside it (leaf); both
  release paths consume it; parked-but-not-freed slots can't re-mint so
  no ABA before drain for genuinely-orphaned routes; every future MSI
  bind runs `reap`→`drain` first, so the deferred release cannot starve
  new binds. Scratch-mutation probe: deleting the drain from
  `reap_dead_bound_interrupts` flips `r2_reap_drains_orphans` —
  non-vacuous.
- **R-3** — `docs/a-class2-corr.md` erratum line present, honest.
- **R-4** — `alloc_stamped` returns `None` at `stamp_seq == u64::MAX`
  before touching `free_map`; fails closed into `CapacityFull`; the
  doc says saturates+refuses, not wraps.
- **§13 record** — the `a-class2-corr` + `class2-r2-corr` amendment
  rows honestly describe the new `MsiRoute` field, the three new
  kernel-internal fns + the `ORPHANED_MSI_ROUTES` static, and the
  quiesce body edit; `check-abi-freeze.sh` passes amendment-backed with
  provenance verified at `14630f958b8c`.
- **Merge preservation** — TRACK-U keeps all 287 tip rows in order
  with the 4 class-2 rows appended (287+4=291); every recount cell in
  the 107 resolved files moved to merged truth `148,993`
  (equal-or-greater, `Re-aim (merge class-2)` marked); U-4's 7
  `uart_claim_poll` sites intact (syscall 4 / sched-mod 1 /
  scheduler 2).

## Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — host
  suite on this lane's tree.
- `bash tools/check-abi-freeze.sh`.
- `cargo check -p veridian-kernel` (default, `--features virtio`,
  `--features bringup-self-tests`, `--features iommu-program`).
- `cargo check -p veridian-kernel -p veridian-shared -p shell
  -p userland_rt -p assistant`; `cd init && cargo check`.
