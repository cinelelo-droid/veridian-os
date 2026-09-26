# a-class-rrc-rev-c-corr — corrective closing the rev-class-rrc-rev-c findings

Lane: `corr/class-rrc-rev-c` cut from `rev/class-rrc-rev-c` @ `0b1f15f4`.
Claim source: `docs/rev-class-rrc-rev-c.md` — verdict **ACCEPT —
findings-filed — 0c/0M/2m/3n** on the `a-class-rrc-rev-corr`
corrective. This lane applies the small in-scope corrections the review
prescribed; the design stands (no redesign, no lock-order change).

## Closures

**R-CLASS-RRC-REV-C-1 (minor) FIXED** — same-root `SYS_IOPORT_ENABLE`
validity TOCTOU. The two-arm `if caller_root != target_root` split is
deleted; ONE fused path serves both cases — `CAP_SPACE.lock()` outer,
`with_tcb_mut(target_idx)` inner (the ratified CAP_SPACE → THREADS
order, unchanged) — and inside the single closure the generation, the
root identity, and the target-root coverage are revalidated before
`grant_io_range` writes. A same-root IoPort cap revoked between the
probe (`lookup_typed_cptr`) and the stamp is now refused by coverage
(`range not in target's root grants` → `u64::MAX`) instead of minting a
range no live cap grants. Consequence worth stating: a same-root cap
held *below* the root's top level is refused by coverage — fail-closed
and consistent with the top-level-slot derivation bound
(F-CAP-1-7 / C-3); such a grant would never have survived a sweep.

**R-CLASS-RRC-REV-C-4 (nit) FIXED** — the write-only
`CAP_MUTATION_EPOCH` machinery is removed tree-wide: the static,
`cap_mutation_epoch()`, `bump_cap_mutation_epoch()`, and the three
`bump_cap_mutation_epoch();` call sites in `kernel/src/cap/cnode.rs`
(`free_slots`, `insert`, `remove`) are all gone — 0 occurrences of
`*_mutation_epoch*` in `kernel/src`. The sweep's continuous CAP_SPACE
hold made the epoch dead state; nothing sealed against it.

**R-CLASS-RRC-REV-C-5 (nit) FIXED** — capacity is explicit, truncation
deterministic and documented. `SYS_IOPORT_ENABLE` at a full
`allowed_io_ranges` (4) refuses explicitly: `grant_io_range`'s
`Err("no free allowed_io_ranges slots in TCB")` propagates to the arm's
frozen `u64::MAX` refusal — the door's existing error code, so no
frozen wire shape changed (a distinct `SYS_ERR_*` code would have been
an ABI semantic change beyond body hash — deliberately not taken).
`ioport_ranges_for_root`'s truncation past `MAX_IO_RANGES` top-level
IoPort caps is documented as deterministic: slots scanned in increasing
index order, first four win, excess dropped identically every sweep.

**R-CLASS-RRC-REV-C-2 (minor) documented + coalesced** — the sweep
cost bound is now normative text on `recompute_ioport_ranges`: one
sweep = `MAX_THREADS` × (one `THREADS[idx]` hold + one top-level root
scan) inside a single `CAP_SPACE` hold with interrupts masked —
bounded, non-preemptible per trigger. Coalescing already holds at every
door: the sweep runs only when a door's in-hold verdict reports an
IoPort-affecting mutation (`moved_ioport`, `removed_ioport`, destroy
reports, cspace teardown); generic cap churn never triggers it.
Recorded as the accepted residual per dispatch (no redesign).

**R-CLASS-RRC-REV-C-3 (nit) documentation only** — the nested-cap
invisibility bound is restated at both sites
(`ioport_ranges_for_root` doc, `SYS_IOPORT_ENABLE` fused-path comment);
the enable door additionally refuses nested caps up front via coverage.

## Lock order

Unchanged. No lock added, removed, or reordered: the fused arm uses the
same `CAP_SPACE → THREADS[target]` nesting the cross-root arm already
used; `recompute_ioport_ranges` is untouched in shape. Per the dispatch,
no further review round is required — stated explicitly: **lock order
was not touched**.

## Pins / ABI

- Finding pins in `kernel/tests/r01a-host/src/r_class_rrc_rev_c_rev1.rs`
  flipped to closure pins in place (`fused_enable_single_path`,
  `epoch_machinery_fully_removed`), marked `Re-aim (a-class-rrc-rev-c-corr)`.
- `r_class_rev_corr_rev1.rs`, `r_class_rev1.rs`, `r_class_rrc_rev1.rs`,
  `r_cnode_audit1.rs`, `r_cnode_rev1.rs` re-aimed: epoch-presence
  asserts became absence censuses; `caller_root != target_root` split
  assert became a fused-gate assert; per-file LoC cells re-derived
  (cnode 249, space 10,828).
- kernel/src recount: 246 files / 148,264 LoC / 571 `unsafe` / 135
  `asm!` — re-derived at this HEAD; all recount cells re-aimed.
- ABI §13 record row `a-class-rrc-rev-c-corr` added naming the
  `SYS_IOPORT_ENABLE` dispatch-body sha drift; manifest regenerated via
  `tools/freeze_manifest.py`. Body-hash-only drift; the wire contract
  (args, `0`/`u64::MAX` shapes) is unchanged.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib` — green.
- `bash tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel` — Finished `dev` profile.
- `cargo check -p veridian-kernel --features bringup-self-tests` —
  Finished `dev` profile.

Verbatim tails: `kernel/logs/solo-integration/a-class-rrc-rev-c-corr.cmd.txt`.
