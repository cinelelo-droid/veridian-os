# CORR_W25_SYSCALL_BOUNDARY — corrective lane for F-SB2-1 / F-SB2-3 / F-SB2-4

Corrective leg at `wave1/integration` tip
`4128429c815de1c340fc09ccda81e1f3d194062c` (branch
`devin/1791665375-w25-corr-syscall-boundary`), healing three of the four
OPEN findings minted by the records-only audit
`w25-audit-syscall-boundary2` (PR #841 — **must land first**: the
F-SB2-* ledger rows, the defect pins, and the expected-red classes all
arrive with #841; this lane carries only the production heal + its own
records). F-SB2-2 (SYS_IRQ_ACK consult→act TOCTOU) stays `OPEN` for its
own phase — its heal touches lock-order (`BOUND_INTERRUPTS` hold fused
with the act) and is deliberately out of scope here.

Production surface: `kernel/src/syscall/abi.rs` only.

## F-SB2-1 (M) — reap evict predicate carries route + handler incarnation

`reap_dead_bound_interrupts` ran a snapshot→consult→evict sequence where
the evict sweep's `same_entry` matched only `(irq, notification.cdt_node,
notification.cdt_gen)`. A claim teardown + rebind inside the window
re-mints a binding on the same pair; the sweep would then evict the LIVE
re-minted binding (and post-F-IO-2 `release_msi_route` verdicts false on
the stale route while the old code freed the vector unconditionally —
compounding with F-SB2-4).

Heal (`abi.rs`, inside the evict closure): `same_entry` now additionally
requires

- `entry.msi == bound.msi` — the class2-r3 comparator the sibling drain
  sweep already carries (`MsiRoute` derives `PartialEq`);
- `entry.handler.as_ref().map(|h| (h.cdt_node, h.cdt_gen))
  == bound.handler.as_ref().map(|h| (h.cdt_node, h.cdt_gen))` — the
  generational INTx leg. `Capability` implements `Clone` only (no
  `PartialEq`), so the comparison is over the `Option`-mapped
  `(cdt_node, cdt_gen)` tuple; a re-minted handler lands on a fresh CDT
  node. `None` vs `Some(_)` stays distinguished, and the mint-window
  `None` only ever matches another `None` (the in-flight unwind-or-
  complete window — never a zombie by F-EXPIRQ-REV-2's own contract).

`irq` + notification node/gen legs are unchanged; INTx behaviour
(`msi == None` both sides) is decided by the handler edge tuple, which
is the only generational identity an INTx binding has.

## F-SB2-4 (n) — vector frees honour the release verdict at BOTH sites

Post-F-IO-2, `crate::iommu::release_msi_route` returns `false` not only
on owner-mismatch but also when the IRTE unprogram reports failure
(IEC-failure — the authored entry is potentially still cached). Both
`unbind_irq_lines_for_claim` (release after its hold, ~:1466) and
`reap_dead_bound_interrupts` (release inside the registry hold, ~:1574)
discarded that verdict (`let _released`) and freed `route.vector`
unconditionally — freeing a live or un-reverted vector for the next
allocation. Only `drain_orphaned_msi_routes` gated its free on the
verdict.

Scope note (F-SB2-5 pending, verified at `4128429c8`): this heal covers
the two `abi.rs` callers only. The cap/space.rs MSI-bind unwind arms
carry the same residue+unconditional-free shape —
`if !release_msi_route(&route) { serial residue }` followed by
unconditional `msi_vector_free(vector)` at `cap/space.rs:5554/5559`
(msi_insert Err), `:5580/5585` (`insert_derived_cap` Err), `:5599/5604`
(`bind_cap` Err) — and are deferred to a separate phase pending
reachable-Err-gate confirmation. Per-arm honesty: `SYS_INTERRUPT_BIND`
(:5040) holds `CAP_SPACE` through registry publish/program, so the
`msi_insert` late-Err arm may be unreachable under the global space
serialization (theoretical / injected-only); `insert_derived_cap` Err,
ownership-bind `CapacityFull`, and an IEC-failure verdict inside
`release_msi_route` are the real candidates to confirm. This lane makes
no "all callers safe" claim, and F-SB2-4 stays `OPEN` in the global
ledger until that review lands.

Cross-seam follow-up (also deferred, verified at `4128429c8`, dedupe
vs F-IO-*/F-IOMMU-* pending): `cap/space.rs:5491` frees the vector on
`msi_bind_route` Err, but `iommu/mod.rs:1289..1296` answers a
`program_msi_irte` failure with `irte_band.free(index)` only — and
`intel_vtd.rs:1542..1546` writes the authored IRTE (hi + lo +
SeqCst fence) **before** `iec_invalidate_irte` can return `?`, so an
IEC-failure leaves a Present authored IRTE with no route returned,
while the caller still frees the vector. Guard-fail pre-write and
IEC-fail post-write are different cases; no root claim is made here.

Heal: both sites now capture `let released = …release_msi_route(&route)`
under `#[cfg(any(feature = "iommu-program", test))]` (with
`let released = true` under the negated cfg — routes can never be
minted without a program surface) and run
`MSI_VECTORS.lock().free(route.vector)` only `if released`. Lock order
is unchanged: the frees sit at exactly the same points as before (claim
sweep: post-hold loop; reap: inside the `BOUND_INTERRUPTS` hold where
the `BOUND_INTERRUPTS → MSI_VECTORS` edge already exists).

## F-SB2-3 (n) — orphan-queue docs name the real producer + verdict

`ORPHANED_MSI_ROUTES`' docs described an "ISR producer" that does not
exist — the queue's sole producer is the thread-side evict sweep in
`drain_pending_irq_deliveries` (its `orphan_msi_route` call); post
F-EXPIRQ-REV-3 there is no ISR push. Corrected at every stale site,
without touching runtime:

- the static's own doc block — producer is the thread-side sweep; the
  IRQ-atomic swap hold is retained anyway (cheap, keeps the dequeue
  atomic if a producer ever moves under interrupts);
- the queue's section header doc — same correction;
- `orphan_msi_route`'s doc — "the thread-side evict sweep hands it
  here";
- `drain_orphaned_msi_routes`'s doc — the verdict's `false` case now
  reads owner-mismatch **or** unprogram/IEC-failure (the wording that
  motivated F-SB2-4), replacing "false means STALE";
- two inline comments reworded "ISR-orphaned" → "deferred-orphaned".

No runtime change to the drain; `without_interrupts` retained.

## Verification

- `cargo check -p veridian-kernel` and `--features iommu-program`: both
  PASS (pre-existing warnings only; verbatim tails in
  `kernel/logs/corr-w25-syscall-boundary/`).
- Host gate `r_corr_w25_syscall_boundary`: 4/4 green — the healed
  literal shapes are re-derived comment-stripped (comparator clause +
  handler tuple leg; verdict-gated frees at both sites + the drain's
  gate intact; the doc needles), plus a scope-confinement pin asserting
  the window `4128429c8..HEAD` touches only `abi.rs` + records.
- Adjacent pins (`r_class2*`, `r24_8b`, `r36_8`, `irq` filter): failure
  sets byte-identical to the unmodified tip `4128429c8` (paired
  run-vs-base `comm` zero both directions) — the 11 class2 + 2 r36_8 +
  15 irq-set failures are ambient, not lane-induced.
- `tools/check-abi-freeze.sh` PASS; `rustfmt --edition 2021` on the own
  pin clean.

## Expected-red / dependency note

The audit pin `r_w25_audit_syscall_boundary2` (arriving with PR #841)
keeps `defect_sb2_1` / `defect_sb2_3` / `defect_sb2_4` armed expected-red
on integration until this heal merges; `defect_sb2_2` remains armed for
its own corrective phase. F-SB2-1/3/4 statuses stay `OPEN` in the
ledger — the integrator flips them at merge.
