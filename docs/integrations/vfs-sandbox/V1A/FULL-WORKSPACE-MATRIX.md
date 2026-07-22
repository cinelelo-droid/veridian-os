# VFS-1A Full Pre-Existing Workspace Regression Matrix

Every workspace member returned by the authoritative baseline
`cargo metadata --no-deps` (15 packages, `BASELINE-PACKAGES.json`) was gated
in BOTH a fresh detached baseline worktree (`/home/leo1l/v1a-work/sim-baseline`
@ `60e1376`) and a fresh detached candidate worktree
(`/home/leo1l/v1a-work/sim-candidate` @ `9812fd3` = commit VFS-1A-A), with
separate EMPTY target directories (`target-v1a-base`, `target-v1a-cand`).

Toolchain: nightly-x86_64-unknown-linux-gnu (repo `rust-toolchain.toml`).
Lanes derived from manifests + repository tooling:

| lane | target | packages |
|---|---|---|
| bare-metal / no_std | x86_64-unknown-none | veridian-shared, veridian-validation-core, microtensor-core, microtensor-kv-cache, veridian-state-machine, veridian-fault-injection, libveridian, init, registry, llm_agent, vision_agent, veridian-kernel |
| boot / UEFI | x86_64-unknown-uefi | veridian-bootloader (repo tooling: `cargo build -p veridian-bootloader --target x86_64-unknown-uefi`) |
| host-only (std deps) | host (comparative diagnostic) | read_elf (goblin), veridian-trace (serde/serde_json) |

## Results

| package | lane | baseline exit | candidate exit | candidate-only errors | diagnostics |
|---|---|---|---|---|---|
| veridian-shared | bare-metal | 0 | 0 | 0 | identical |
| veridian-validation-core | bare-metal | 0 | 0 | 0 | identical |
| microtensor-core | bare-metal | 0 | 0 | 0 | identical |
| microtensor-kv-cache | bare-metal | 0 | 0 | 0 | identical |
| veridian-state-machine | bare-metal | 0 | 0 | 0 | identical |
| veridian-fault-injection | bare-metal | 0 | 0 | 0 | identical |
| libveridian | bare-metal | 0 | 0 | 0 | identical |
| init | bare-metal | 101 | 101 | 0 | identical (pre-existing) |
| registry | bare-metal | 0 | 0 | 0 | identical |
| llm_agent | bare-metal | 0 | 0 | 0 | identical |
| vision_agent | bare-metal | 0 | 0 | 0 | identical |
| veridian-kernel | bare-metal | 101 | 101 | 0 | identical (pre-existing) |
| veridian-bootloader | boot-uefi | 0 | 0 | 0 | identical |
| read_elf | host-only | 101 | 101 | 0 | identical (pre-existing) |
| veridian-trace | host-only | 101 | 101 | 0 | identical (pre-existing) |

**Verdict: PASS.** Candidate-only compile errors = 0; all exit classifications
equal; no package worse on candidate; normalized diagnostics identical for all
15 packages (`WORKSPACE-MATRIX-COMPARISON.json`).

## Known baseline failures — NOT hidden, equal on both trees

1. `init`, `veridian-kernel` (101, both trees):
   `error: couldn't read kernel/src/font8x16.raw` — the binary font asset is
   NOT tracked at the base commit; `include_bytes!` fails in any fresh
   checkout. Pre-existing base-commit property.
2. `read_elf`, `veridian-trace` (101, both trees):
   `error[E0152]: duplicate lang item in crate core` — the workspace
   `.cargo/config.toml` sets `unstable.build-std = ["core","alloc",
   "compiler_builtins"]` without `std`; plain host checks of std-dependent
   packages fail E0152. Pre-existing workspace property (host lane retained
   as comparative diagnostic only; the bare-metal/UEFI lanes are the
   acceptance gates).

Evidence logs: `logs/v1a-mx-<pkg>-{base,cand}.*`; machine-readable sets in
`BASELINE-WORKSPACE-MATRIX.json`, `CANDIDATE-WORKSPACE-MATRIX.json`,
`WORKSPACE-MATRIX-COMPARISON.json`.
