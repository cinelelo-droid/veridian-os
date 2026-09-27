# WAVE4-R2-CORRECTIVE — `wave4-r2-corr` (corr/wave4-r2)

Closes **W4CR-1** from `docs/reviews/REVIEW-WAVE4-CORR.md`
(wave4-corr-rev-1, REVISE 0c/1M/0m/0n): the U-4 UART-claim invariant's
enforcement was absent at merged head — merge `5034c8e9` resolved
`kernel/src/syscall/mod.rs` wholesale to the class-rrc side (a branch
authored before U-4 landed, carrying zero `uart_claim_poll` sites),
over first parent `e91e73c9` which carried five; merge `69e31910`
carried the loss forward to the base tip, and the merge-time re-aims
in `r_u4::hook_site_census` / `r_wave4_rev::u4_poll_census_and_gate_verified`
ratified it under the false claim that "the invariant is maintained
inside the recompute hold" (no poll exists inside or after that hold —
`uart_claim_poll` takes per-slot `THREADS` locks and can only ever run
post-hold). audit-merge-1 (`ed369bc1`, F-AM1-1) independently confirms
the same 5→0 drop. Effect at the reviewed head: a runtime
COM1-intersecting grant left `UART_CLAIMED` false while the owner
drove the wire (kernel prints interleaved unmarked — the exact U-4
hazard), and a revoke left the claim stuck true (kernel output
silently swallowed to the held ring).

## Fix — post-hold poll at every range-mutation boundary

`uart_claim_poll`'s contract: *callers must hold no `THREADS` slot
lock* — the poll takes each slot's lock in turn and never touches
`CAP_SPACE`. Every poll therefore runs **post-hold**, immediately
after the mutating hold drops:

1. **`SYS_IOPORT_ENABLE` fused arm** — `drop(space)` now precedes the
   `match result`, and the `Some(Ok(()))` leg calls
   `crate::serial::uart_claim_poll()` **before** the
   `enable_io_port` TSS-bitmap loop. The claim is marked before the
   granted ports become drivable — no byte can reach a COM1 wire
   unmarked. The grant write itself is unchanged (`grant_io_range`
   under the fused `CAP_SPACE` → `THREADS[target]` hold, coverage +
   generation + root revalidated in-hold).
2. **`recompute_ioport_ranges`** — one `uart_claim_poll()` at the
   function's single exit, after `drop(space)`. This is the
   **chokepoint**: every door that can strip IoPort reachability
   funnels here — `SYS_PROCESS_EXIT`'s destroy (gated on
   `report.removed_ioport`), `SYS_CNODE_MOVE` (`moved_ioport`),
   `SYS_CNODE_REVOKE` (`removed_ioport`), the two
   `component/consumer.rs` teardown callers, and the T8b test sites —
   and every *future* caller inherits the poll without a new site.
   The class-rrc design's continuous `CAP_SPACE` hold across capture
   → compute → stamp means the tables are settled the instant the
   sweep ends; a mutation that lands after the drop re-polls itself.
3. **`Tcb::set_cspace` callers on live threads** — root swaps clear
   `allowed_io_ranges`; each live-thread call site now polls
   post-hold: `configure_user_thread` (pre-existing,
   scheduler.rs:3676), `delete_thread_impl` (pre-existing,
   scheduler.rs:4193 — the erased slot's ranges die with it), the
   ipc probe's `set_cspace` (sched/mod.rs — **new**: class-rrc added
   this writer without a poll), the CSpace-dispatcher self-test
   install (syscall/mod.rs — **restored**: e91e73c9:7416's site) and
   its restore leg (**new**: class-rrc added the `set_cspace`/clear
   restore without a poll). The two thread constructors
   (`create_user_thread`, `create_managed_user_thread`) are exempt by
   construction — they `set_cspace` a `Tcb::new` not yet installed in
   `THREADS`, an empty→empty write that cannot drop a claim; the
   census pin proves the `Tcb::new` ordering.

**Site census vs the pre-loss first parent `e91e73c9` (5 mod.rs
sites):** ENABLE arm → restored 1:1; the old epoch-retry recompute's
three poll exits (thread_count==0, two settled-epoch exits, and the
exhaustion tail) → subsumed by the single post-hold exit (the
single-hold sweep has one exit by construction); the self-test
install → restored 1:1; **plus** the two writers class-rrc introduced
(apply-side probe swap, restore clear). Head census:
syscall/mod.rs 4 + sched/mod.rs 1 + sched/scheduler.rs 2 = **7**.

## Lock-ordering proof

- **No inversion:** the poll acquires only `THREADS[idx]` slot locks,
   one at a time, never nested, never while holding another lock —
   and never `CAP_SPACE`. At every call site all guards are dropped
   first (`drop(space)` in the fused arm and the sweep; `with_tcb_mut`
   returns having released the slot; `drop(thread)`/`drop(q)` precede
   the delete-side poll). No lock-order edge is added: `THREADS` was
   already leaf-most in the ratified `CAP_SPACE → THREADS` order and
   the poll takes nothing else.
- **No deadlock:** the poll cannot self-deadlock on a held slot
   because it is never invoked inside a `with_tcb_mut` closure (its
   own contract) — every call site is post-hold.
- **No unmarked window:** grant-side, the mark precedes the TSS
   enable; revoke-side, every stripping path ends inside a poll. A
   racing third-party mutation between a write and its poll re-polls
   on its own; the CAS emits exactly one marker per real transition
   (the last poller wins — duplicates are impossible by the
   compare_exchange).
- **No stuck claim:** nothing clears or writes
   `tcb.allowed_io_ranges` outside the enumerated writers, and each
   reaches a poll — so post-revoke the sweep observes no holder and
   releases.

## Pin changes

- `r_u4::hook_site_census` — **rewritten**: the false
  "maintained inside the recompute hold" re-aims are removed; the
  census asserts 4/1/2/7 and adds the *mechanical* invariant — every
  `.set_cspace(`, `allowed_io_ranges = `, `cspace_root = `, and
  `grant_io_range(` site kernel-wide either reaches a poll within a
  bounded window or is a proven-exempt fresh-`Tcb`/in-`set_cspace`
  write. The `SYS_IOPORT_ENABLE` poll is asserted *before*
  `enable_io_port` and after `drop(space)`; the sweep's poll after
  `drop(space)`.
- `r_wave4_rev::u4_poll_census_and_gate_verified` — re-aimed
  (`Re-aim (wave4-r2-corr)`): census 2 → 7.
- `r_wave4_corr_rev1::w4cr1_enforcement_absent_at_head` — converted
  to a closure pin (`Re-aim (wave4-r2-corr)`): the truth-bound
  regressed census flips polarity to assert the restored
  4/1/2 census, the arm's post-hold pre-TSS poll, and the sweep's
  post-hold exit.
- `r_wave4_r2_corr` — new pin module (8 tests): report shape, census
  + chokepoint post-hold placement, revoke-side door gating
  (`removed_ioport`/`moved_ioport` verdicts), poll contract +
  per-site post-hold placement, grant-side mark-before-drivable,
  mechanism unchanged (intersection predicate, real-tid marker,
  CAS), fresh-TCB exemption honesty, own artifacts/sidecar/markers.
- `successor_admits` MODS/ROWS — `"r_wave4_r2_corr"` between
  `r_wave4_corr_rev1`/`r_wave4_rev`; `"| wave4-r2-corr |"` appended
  after `"| wave4-corr-rev-1 |"`.

## Frozen-surface record

`SYS_IOPORT_ENABLE`'s dispatch arm body changes (one added `drop` +
one added poll call on the success leg) → §13 record row added and
the gated manifest regenerated via
`python3 tools/freeze_manifest.py --amend`. The door's wire contract
is unchanged — same args, same success/refusal shape; the hook
publishes the claim edge it documented since `u4`. The sweep's
`pub(crate) fn recompute_ioport_ranges()` signature is unchanged
(body-only edit); `sched/mod.rs` and `tcb`-adjacent edits are
body-only on non-watched surfaces.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib`
  (from /tmp, `RUST_MIN_STACK=16777216`) — verbatim tail in the
  sidecar.
- `bash tools/check-abi-freeze.sh` — PASS after §13 row + regen.
- `cargo check -p veridian-kernel`; `--features virtio`;
  `--features bringup-self-tests`; `-p veridian-shared -p shell
  -p userland_rt -p assistant -p registry` — clean.
