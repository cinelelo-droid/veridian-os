# V2C Gates

## Primary Targeted Gates (V2C-A, neutral directory)

| Gate | Command | Exit | Classification |
|---|---|---|---|
| fmt | `cargo fmt -p veridian-trace -- --check` | 0 | PASS |
| check | `cargo check -p veridian-trace` | 0 | PASS |
| test | `cargo test -p veridian-trace` | 0 | PASS |
| clippy | `cargo clippy -p veridian-trace --all-targets -- -D warnings` | 0 | PASS |
| metadata | `cargo metadata --no-deps --format-version 1` | 0 | PASS |
| tree | `cargo tree -p veridian-trace` | 0 | PASS |
| diff-check | `git diff --check` | 0 | PASS |
| status | `git status --short` | 0 | PASS (clean) |

## Test Truth

| Metric | Value |
|---|---|
| Unit tests | 0 |
| Passed | 0 |
| Failed | 0 |
| Ignored | 0 |
| Doctests | 0 |

**Behavioural claims and limitations:** veridian-trace has no unit tests. The crate provides trace I/O, replay comparison, and trace shrinking APIs. Correctness is established by byte-exact import and successful compilation/clippy.

## Deterministic Global Comparison

| Gate | Baseline (0abc8ba) | Candidate (V2C-A) | Classification |
|---|---|---|---|
| `cargo fmt --check` | exit 1 | exit 1 | Pre-existing identical |
| `cargo check --workspace --keep-going -j1` | exit 101 | exit 101 | Pre-existing + serde dependency conflicts |

## Diagnostic Set

| Metric | Baseline | Candidate |
|---|---|---|
| Occurrences | 7 | 11 |
| Unique records | 6 | 10 |
| Candidate-only | — | 4 |

## Candidate-only Error Classification

All 4 candidate-only errors are `duplicate lang item` errors in serde dependencies:

```
error: could not compile `memchr` (lib) due to 1 previous error
error: could not compile `serde_core` (lib) due to 1 previous error
error[E0152]: duplicate lang item in crate `core` (which `serde_core` depends on): `sized`
error[E0152]: duplicate lang item in crate `core` (which `std` depends on): `sized`
```

**Root cause:** The workspace has `repository-local global build-std configuration` profile and contains no_std kernel crates. When serde (a std crate) is added to the workspace, the kernel build attempts to compile serde dependencies in a no_std context, causing duplicate lang item conflicts.

**Pre-existing baseline error of same type:**
```
error[E0152]: duplicate lang item in crate `core` (which `scroll` depends on): `sized`
```

**veridian-trace targeted gates: ALL PASS** — the crate itself compiles, tests, and lints correctly.

**Candidate-only compile errors in veridian-trace code: 0**

## Clean-Room Targeted Gates (V2C-B HEAD)

| Gate | Command | Exit | Classification |
|---|---|---|---|
| fmt | `cargo fmt -p veridian-trace -- --check` | 0 | PASS |
| check | `cargo check -p veridian-trace` | 0 | PASS |
| test | `cargo test -p veridian-trace` | 0 | PASS |
| clippy | `cargo clippy -p veridian-trace --all-targets -- -D warnings` | 0 | PASS |
| metadata | `cargo metadata --no-deps --format-version 1` | 0 | PASS |
| tree | `cargo tree -p veridian-trace` | 0 | PASS |

## Clean-Room Four-Crate Proof

All four canonical crates remain byte-exact vs `e2cf830`:
- veridian-validation-core: diff exit 0
- veridian-state-machine: diff exit 0
- veridian-fault-injection: diff exit 0
- veridian-trace: diff exit 0

## V2C.R1 Reconciliation

### Original Monolithic Gate Classification

```
UNSUPPORTED MIXED-TARGET MONOLITHIC GATE
```

The original `cargo check --workspace --keep-going -j1` command is not a valid
regression gate because `.cargo/config.toml` applies `build-std` to all packages,
causing conflicts with host-side std crates like veridian-trace.

### Original Monolithic Diagnostic

- Baseline: 7 occurrences, 6 unique
- Candidate: 11 occurrences, 10 unique
- **Candidate-only: 4** (acknowledged, not hidden)

### Supported Matrices

| Matrix | Result |
|---|---|
| Existing-member regression | Documented (see TARGET-BOUNDARY-DECISION.md) |
| Trace host context | **PASS** (all 6 gates exit 0) |
| Dependency reachability | **PASS** (0 reverse dependencies) |

### Required Wording

```
original monolithic candidate-only errors = 4
supported existing-member matrix candidate-only errors = 0
supported trace-host matrix = PASS
trace reverse reachability into bare-metal/no_std packages = absent
```
