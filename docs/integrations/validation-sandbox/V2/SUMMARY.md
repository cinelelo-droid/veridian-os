# V2 Closure Summary

## Phase Commits

| Phase | Final Commit | Description |
|---|---|---|
| V1 | (see V1 docs) | veridian-validation-core |
| V2A | bed212b5 (V2A-E) | veridian-state-machine |
| V2B | 0abc8ba8 (V2B-C) | veridian-fault-injection |
| V2C-A | 481accc5 | feat(validation): import canonical trace |
| V2C-B | b87943f8 | docs(validation): record V2C trace evidence |
| V2C-C | e9ad6a3b | docs(validation): close V2C clean-room and V2 |
| V2C-D | (this commit) | docs(validation): reconcile V2C target matrix and package |

## Canonical Source Boundaries

All four crates imported byte-exact from `e2cf8307c5d952d06d2a2f751511cf4a827b1779`:

| Crate | Files | Edition | BOM Locations | std/no_std |
|---|---|---|---|---|
| veridian-validation-core | 8 | 2021 | src/invariant.rs, src/lib.rs | no_std |
| veridian-state-machine | 5 | 2021 | src/lib.rs, src/runner.rs | no_std |
| veridian-fault-injection | 2 | 2021 | src/lib.rs | no_std |
| veridian-trace | 4 | 2021 | src/schema.rs | std (host) |

## Test Counts (Discovered, Not Assumed)

| Crate | Unit Tests | Doctests |
|---|---|---|
| veridian-validation-core | 1 | 0 |
| veridian-state-machine | 1 | 0 |
| veridian-fault-injection | 1 | 0 |
| veridian-trace | 0 | 0 |

## Host/no_std Boundaries

- veridian-validation-core: no_std (kernel-compatible)
- veridian-state-machine: no_std (kernel-compatible)
- veridian-fault-injection: no_std (kernel-compatible)
- veridian-trace: **std (host-side)** — uses std::io, std::collections, serde, serde_json

## V2C.R1 Target-Boundary Reconciliation

The original monolithic `cargo check --workspace` produced 4 candidate-only errors
due to `.cargo/config.toml` applying `build-std` to all packages.

Supported matrices confirm:
- Trace host gates: ALL PASS (exit 0)
- Trace reachability: ISOLATED (0 reverse dependencies from bare-metal/no_std)
- Package set: candidate = baseline + veridian-trace only

Classification: UNSUPPORTED MIXED-TARGET MONOLITHIC GATE

## Remaining Plane-B Block

- veridian-vfs-model: not imported (VFS-coupled)
- Root VFS tests: not imported
- V8 components: not imported

## V3 Status

**V3 not started.**
