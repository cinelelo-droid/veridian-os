# Target-Repository Simulation (V0.R3)

The selected layout (Candidate B stage-1 first slice) was placed into a
**disposable detached worktree** of the veridian-os target repository at base
commit `84d3340e`, OUTSIDE the real integration worktree. A separate
`CARGO_TARGET_DIR` was used so no build artefact touches the target tree.

## What was placed

- New crate directory `crates/veridian-vfs-core/` with the four first-slice
  byte-exact sources (`error.rs`, `types.rs`, `security.rs`, `ipc.rs`), a
  staged `lib.rs` shell, and the canonical `Cargo.toml` (package name
  `veridian-vfs-proto`).
- Exactly ONE line added to the root `Cargo.toml` `[workspace].members`:
  `"crates/veridian-vfs-core"`.

## Host-build note (pre-existing)

The workspace `.cargo/config.toml` sets `unstable.build-std = ["core","alloc",
"compiler_builtins"]` with **no** `std`. Plain host `cargo check` therefore
fails with E0152 (duplicate lang item) for every member — a **pre-existing**
workspace property, not a regression introduced by this crate. In-workspace
gates consequently target `x86_64-unknown-none`.

## Results (all gate exits recorded in logs/, all 0)

| invariant | result |
|---|---|
| root Cargo.toml delta | +1 member line only |
| Cargo.lock delta | +1 zero-dependency `veridian-vfs-proto` stanza (source-reachable) |
| .cargo/config.toml | unchanged |
| kernel/ | unchanged |
| libveridian/ | unchanged |
| metadata member delta | only `veridian-vfs-proto` added |
| selected pkg check (x86_64-unknown-none) | exit 0 |
| selected pkg clippy -D warnings | exit 0 |
| regression probe (veridian-shared) baseline vs candidate | identical, both exit 0 |

`cargo generate-lockfile` was observed to OVER-resolve (bumping unrelated deps
memchr/log/serde/serde_json/syn); that churn is NOT source-reachable and was
rejected. Restoring the committed baseline `Cargo.lock` and running a plain
`cargo check -p veridian-vfs-proto` produced the minimal, source-reachable delta:
a single zero-dependency stanza for the new crate.

## Conclusion

Adding the selected crate to the target workspace is **additive and
non-regressing**: one member line, one zero-dep lock stanza, zero changes to
kernel/libveridian/.cargo config, zero pre-existing-package regressions. See
TARGET-SIMULATION-PACKAGE-SET.json and TARGET-SIMULATION-MATRIX.json.
