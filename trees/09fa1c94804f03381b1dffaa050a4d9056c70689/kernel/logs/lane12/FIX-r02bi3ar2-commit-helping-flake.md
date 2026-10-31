# Lane 12 — root-cause + fix: flaky `threaded_commit_duplicate_effects_advance_once`

## Symptom

`r02bi3ar2_model::threaded_commit_duplicate_effects_advance_once`
(kernel/tests/r01a-host, src/lib.rs:6010) flaked ~2% of runs:
spawned helper panicked at lib.rs:6032 `.expect("commit failed")` with
`WrongState { observed: A1EffectsPublished }` or
`WrongState { observed: OnlineCommitted }`, then `a scoped thread panicked`
at lib.rs:6020. Observed pre-fix: 2 failures / 102 runs
(`--test-threads=1` filtered runs on this Windows host).

## Root cause (genuine model race — not a test artifact)

`ApBootstrapControlR2::help_commit_chain` is documented "bounded, wait-free,
idempotent commit-helping", but its step helper
`cas_or_classify_progress` (kernel/src/arch/x86_64/bootstrap_slot.rs,
pre-fix ~L1079–L1105) reclassified the *freshly loaded* word against the
caller's stale predecessor — both on the pre-CAS load and on the word
returned by a lost CAS. A peer helper's forward CAS
(e.g. `OnlineAuthorized -> A1EffectsPublished`, or the final
`TlbEffectsPublished -> OnlineCommitted`) therefore surfaced to the losing
helper as `Err(AdvanceRejected::WrongState)` and propagated straight out of
`help_commit_chain`. The two kernel callers (smp.rs:1726, 2246) already
tolerate this by spinning until `OnlineCommitted`, but the host test's
contract — every racing helper returns `Committed` — is the documented
wait-free helping semantics, and the model violated it.

## Fix (model only; no test changes, no weakened assertions)

`cas_or_classify_progress` now treats `AdvanceRejected::WrongState` as peer
forward progress: it returns `Ok(observed_word)` so the bounded helping loop
re-matches on the new state and keeps helping. Same-epoch words are
monotonic through the chain, so a `WrongState` classification in this helper
always means the word advanced. `StaleEpoch`, `TerminalState`, and
`InvalidTransition` still propagate as hard rejections, and the outer match
still reports genuinely wrong states via its `_` arm. Each iteration
strictly advances the local word (≤3 chain hops), so the 6-iteration bound
still proves `CommitPoisoned` unreachable. Effect closures still run at most
once per helper per edge (local word never revisits a predecessor), so the
test's `1 <= count <= 2` bounds hold.

## Proof

- Pre-fix: 2/102 filtered runs failed (WrongState{A1EffectsPublished},
  WrongState{OnlineCommitted}).
- Post-fix: 100/100 `--test-threads=1` + 100/100 default-parallelism
  filtered runs green; 30/30 `r02bi3ar2_model` module sweeps under default
  parallelism green.
- Canonical gate: `RUST_MIN_STACK=33554432 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml -- --test-threads=1` → 1478 lib + 19
  doctests, 0 failures.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` clean;
  `r02bi3ar2-fuzz` lib check clean.

## Out of scope (pre-existing, unrelated)

Under *default* (unpinned) parallelism the full suite shows unrelated flakes
in other lanes' modules (`phase3_tests::dmar_ivrs`, `r19_reclaim_*`) that
mutate global statics (`BOOT_INFO`, `CDT`, `PMM`, pending-reclaim queue)
behind per-file `TEST_LOCK` mutexes — a separate cross-module shared-state
hazard, plus a `STATUS_STACK_BUFFER_OVERRUN` harness crash. Canonical gate
is `--test-threads=1`; those modules never touch `bootstrap_slot.rs`.
