# CLASS2-R2-CORRECTIVE — corrective for REVIEW-CLASS2-CORR findings

**Verdict: `findings-closed`** — all four findings FIXED.

Lane: `class2-r2-corr` · branch `corr/class-2-r2` · cut from
`rev/class-2-corr` @ `2d3e16da` (the adversarial review of
`a-class2-corr` — `docs/reviews/REVIEW-CLASS2-CORR.md`, verdict
**REVISE 0c/0M/2m/2n**).

Convention: one commit `class2-r2-corr: ×4`; the review lane's
defect-truth pins in `kernel/tests/r01a-host/src/r_class2_corr_rev1.rs`
re-aimed IN PLACE at equal-or-greater strength onto the closed shapes
(each carries a `Re-aim (class2-r2-corr)` marker), plus a new closure +
churn pin module `kernel/tests/r01a-host/src/r_class2_r2_corr.rs`
declared at lib.rs END (`successor_admits` MODS/ROWS extended).
TCG-only evidence; nothing here claims hardware.

## Dispositions

| finding | verdict | what landed |
| --- | --- | --- |
| R-CLASS2-CORR-1-1 (minor) | **FIXED** | `quiesce_msi_route` (kernel/src/iommu/mod.rs): the `is_allocated && owner == irte_owner_tag` verdict AND the present-bit `write_volatile` now run inside the SAME `SMOKE_MANAGER` try-lock `.map` closure — the `MutexGuard` is live at the write, so no `release_msi_route` free + `msi_bind_route` re-mint can land between check and write (the prior `(entries, owned)` tuple escape left a guard-drop→write window). The verdict keeps the table-bound check; `try_lock()` contention → `.unwrap_or(false)` → skip (the R-2 deferred drain still guarantees release). `SMOKE_MANAGER` stays leaf — the closure takes no lock — and the pin `r1_guarded_closure_is_leaf_and_holds_the_write` binds mechanically that the body's single `write_volatile` sits between `.map(|manager|` and `.unwrap_or` (a regression moving it outside flips the pin). |
| R-CLASS2-CORR-1-2 (minor, pre-existing adjacent) | **FIXED** | Bounded deferred release: `ORPHANED_MSI_ROUTES: Mutex<heapless::Vec<MsiRoute, 16>>` (kernel/src/syscall/abi.rs) — capacity mirrors `BOUND_INTERRUPTS`' 16 and a registry entry is orphaned at most once (eviction consumes it), so overflow is unreachable (`push` failure = the sweep double-orphaned, which its evict-then-park order makes impossible). The dead-notification ISR sweep in `trigger_hardware_interrupt` (kernel/src/syscall/mod.rs) parks the evicted route BEFORE the best-effort quiesce — under IRQ it cannot take `SMOKE_MANAGER`, so release is deferred to `drain_orphaned_msi_routes()`: pop-under-guard (the orphan lock stays leaf — no nested edge added; the sole cross-lock edge remains the pre-existing `BOUND_INTERRUPTS → SMOKE_MANAGER` in reap), drop, then `release_msi_route` (IRTE `unprogram_msi_irte` clears P under `SMOKE_MANAGER` — covering a try-lock-failed quiesce: never left present forever) + `MSI_VECTORS.lock().free`. **Both** release paths drain it: `unbind_irq_lines_for_claim` and `reap_dead_bound_interrupts`. Bounded/leak-free proven by the 80-cycle churn pin. |
| R-CLASS2-CORR-1-3 (note) | **FIXED** | `docs/a-class2-corr.md` header erratum line added (no amend): the header's `corr class-2: ×7` misreads the finding count as the commit title — the landed commit is `corr class-2: ×1`. |
| R-CLASS2-CORR-1-4 (note) | **FIXED** | `IrteBand::stamp_seq`/`alloc_stamped` (kernel/src/iommu/intel_ir.rs): the counter saturates, it does not wrap — `alloc_stamped` now refuses (`None`) at `stamp_seq == u64::MAX` BEFORE clearing the free-map bit, so a post-saturation mint can never alias a live slot's tag; the field doc corrected to "SATURATES" wording. (Unreachable by construction — 2^64 mints on one band exceeds the system's lifetime — but now honest and closed.) |

## The R-2 mechanism in one line

ISR sweep: `*slot = None` (under `BOUND_INTERRUPTS`) → `drop(registry)` →
`orphan_msi_route(route)` (leaf push) → `quiesce_msi_route(&route)`
(best-effort P=0 under try-lock). Teardown path:
`unbind`/`reap` → `drain_orphaned_msi_routes()` → pop all →
`release_msi_route` (unprogram + IEC + band free + owner-tag clear) +
`MSI_VECTORS.free`. A route parked by the sweep is released by the
next teardown/reap pass even if its quiesce's try-lock failed —
nothing stays present forever, and nothing leaks.

## Pins

`r_class2_r2_corr` (lib.rs END; `successor_admits` MODS/ROWS extended):

- `r2_orphan_churn_leak_free` — 80 mint→evict→park→drain cycles
  (>16 vector slots / >64 IRTE slots): asserts vector + band pools
  return to full each pass (a leak would exhaust either pool long
  before 80) and each re-mint lands the same top-down indices.
- `r2_unbind_drains_orphans` / `r2_reap_drains_orphans` — both
  release paths consume the queue (per-path drain pins).
- `r1_guarded_closure_is_leaf_and_holds_the_write` — mechanical pin:
  no `.lock(` inside the guarded closure; the `write_volatile` inside.
- `r2_sweep_parks_before_quiesce` — park precedes quiesce; queue
  capacity mirrors the registry's.
- `r4_refuse_at_generation_ceiling` — refuse arm precedes the
  free-map clear.
- `deliverables_pinned` — this report, the ledger row at END, the
  sidecar, `pub mod r_class2_r2_corr;` once at lib.rs END.

`r_class2_corr_rev1`'s four defect-truth pins were flipped in place to
the closed shapes, marked `Re-aim (class2-r2-corr)`.

## Frozen surface

`MsiRoute` is unchanged (no new fields); the dispatch-arm bodies
(`body SYS_*` rows) are untouched — the sweep edit sits in
`trigger_hardware_interrupt`'s non-dispatch body, and
`ORPHANED_MSI_ROUTES`/`orphan_msi_route`/`drain_orphaned_msi_routes`/
`orphaned_msi_route_count` are internal. `tools/check-abi-freeze.sh`
runs as the gate; any drift lands a §13 record + gated regen (recorded
in the sidecar either way).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` ·
`bash tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel`
(default / `--features virtio` / `--features bringup-self-tests` /
`--features iommu-program`) · `cargo check -p veridian-kernel
-p veridian-shared -p shell -p userland_rt -p assistant` · init
check — verbatim tails in
`kernel/logs/solo-integration/class2-r2-corr.cmd.txt`.
