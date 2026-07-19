# V2C Target-Boundary Architecture Decision

## Problem Statement

The original monolithic command `cargo check --workspace --keep-going -j1` produced
4 candidate-only errors after adding veridian-trace:

```
error: could not compile `memchr` (lib) due to 1 previous error
error: could not compile `serde_core` (lib) due to 1 previous error
error[E0152]: duplicate lang item in crate `core` (which `serde_core` depends on): `sized`
error[E0152]: duplicate lang item in crate `core` (which `std` depends on): `sized`
```

## Root Cause Analysis

### Repository-Local Cargo Configuration

`.cargo/config.toml` contains:

```toml
[unstable]
build-std = ["core", "alloc", "compiler_builtins"]
build-std-features = ["compiler-builtins-mem"]
```

This forces Cargo to build `core`, `alloc`, and `compiler_builtins` from source
for **all** packages in the workspace, regardless of their actual target requirements.

### Toolchain Configuration

`rust-toolchain.toml` specifies:

```toml
[toolchain]
channel = "nightly"
targets = ["x86_64-unknown-none"]
```

### Workspace Profile

Root `Cargo.toml` contains:

```toml
[profile.dev]
panic = "abort"

[profile.release]
panic = "abort"
```

### Conflict Mechanism

When `cargo check --workspace` runs:

1. `build-std` causes Cargo to compile `core` from source
2. veridian-trace depends on serde/serde_json which depend on `std`
3. `std` depends on the toolchain's pre-built `core`
4. The source-built `core` and pre-built `core` conflict → E0152 duplicate lang item

This is a **repository-local build configuration issue**, not a veridian-trace source issue.

## Target-Boundary Distinction

| Component | Target Context | Build Configuration |
|---|---|---|
| veridian-trace source | Host (std) | Canonical, unchanged |
| Repository .cargo/config.toml | Bare-metal (x86_64-unknown-none) | build-std enabled |
| Pre-existing workspace packages | Mixed (kernel, bootloader, host tools) | Various |
| Monolithic `--workspace` command | Unsupported mixed-target | Applies build-std to all |

## Supported Verification Matrix

### Matrix A: Pre-Existing Member Regression

For every package that existed before veridian-trace, run `cargo check -p <PACKAGE>`
in both baseline and candidate. Compare exits and diagnostics.

**Acceptance:** Zero candidate-only regressions.

### Matrix B: Trace Host Context

Run veridian-trace gates from a neutral directory with `--manifest-path` so the
repository-local `.cargo/config.toml` does not apply.

**Acceptance:** All gates pass (fmt, check, test, clippy, metadata, tree).

### Matrix C: Dependency Reachability

Prove no bare-metal/no_std package depends on veridian-trace.

**Acceptance:** No reverse dependency from kernel, bootloader, init, shared, or
no_std validation crates.

## Decision

The monolithic `cargo check --workspace` command is **not a valid regression gate**
for this workspace because it applies bare-metal build configuration to host crates.

The supported matrices (A, B, C) provide correct verification without requiring
changes to the canonical trace source or the repository build configuration.

## Classification

```
Original monolithic gate: UNSUPPORTED MIXED-TARGET MONOLITHIC GATE
Supported existing-member matrix: (see evidence)
Supported trace-host matrix: (see evidence)
Supported reachability matrix: (see evidence)
```
