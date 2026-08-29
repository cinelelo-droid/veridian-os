# C-6: Cargo.lock Unchanged Proof — Phase 5 Guest-Control

**Date:** 2026-08-29
**Commit:** _this commit_

## C-6 Gate

**Rule C-6 / R11:** Cargo.lock must remain UNCHANGED (no new dependencies).
Any required new dependency => stop and request architect decision.

## Evidence

### Baseline (captured S1)

```
e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af  Cargo.lock
```

File: `kernel/logs/phase5/guest-control/cargo-lock-baseline-sha256.txt`

### Final (captured S11)

```
e7d0116162460d97e0943e3f30e567c2053d4685a8d3dbac61ec80349b99a5af  Cargo.lock
```

File: `kernel/logs/phase5/guest-control/cargo-lock-final-sha256.txt`

### Comparison

```
diff cargo-lock-baseline-sha256.txt cargo-lock-final-sha256.txt
# (no output — identical)
```

### git diff

```
git diff --exit-code Cargo.lock
# rc=0 (no diff)
```

## Conclusion

**C-6 SATISFIED:** Cargo.lock is byte-identical from before Step 1 to after Step 10.
No new dependencies were introduced. The in-tree port (wire.rs + state.rs) uses
only `core` (available in `no_std`). The fuzz harness uses an inline splitmix64
PRNG (no `rand` dependency). The `guest-control = []` feature in `kernel/Cargo.toml`
declares no additional dependencies.

## Per-step verification

`git diff --exit-code Cargo.lock` was run at every step (S1–S10) and returned
rc=0 each time. This is the final formal proof.
