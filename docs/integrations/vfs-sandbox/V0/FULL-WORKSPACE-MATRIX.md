# Full Pre-Existing Workspace Regression Matrix (V0.R4)

Supersedes the R3 veridian-shared-only regression probe. Every workspace member
returned by the authoritative baseline `cargo metadata --no-deps` (15 packages,
see `R4-BASELINE-PACKAGES.json`) was gated in BOTH a fresh detached baseline
worktree and a fresh detached candidate worktree at base
`84d3340e1a4100eba31a16f28410c54aba06bc02`, with separate EMPTY target
directories.

- baseline worktree: `/home/leo1l/v0r4-work/sim-baseline` (detached @ base)
- candidate worktree: `/home/leo1l/v0r4-work/sim-candidate` (detached @ base +
  `crates/veridian-vfs-core` stage-1 crate + ONE member line + ONE
  zero-dependency `veridian-vfs-proto` lock stanza; nothing else)
- target dirs (empty at start): `/home/leo1l/v0r4-work/target-baseline`,
  `/home/leo1l/v0r4-work/target-candidate`
- toolchain: nightly-x86_64-unknown-linux-gnu (repo `rust-toolchain.toml`,
  cargo 1.98.0-nightly / rustc 1.98.0-nightly)

## Lanes (derived from manifests + repo tooling, metadata-authoritative)

| lane | target | packages |
|---|---|---|
| bare-metal / no_std | x86_64-unknown-none | veridian-shared, veridian-validation-core, microtensor-core, microtensor-kv-cache, veridian-state-machine, veridian-fault-injection, libveridian, init, registry, llm_agent, vision_agent, veridian-kernel |
| boot / UEFI | x86_64-unknown-uefi | veridian-bootloader (repo tooling builds it with `--target x86_64-unknown-uefi`) |
| host-only (std deps) | host | read_elf (goblin), veridian-trace (serde/serde_json) |

Command per package (same on both trees): `cargo check -p <pkg> [--target <triple>]`.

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

**Verdict: PASS.** Candidate-only compile errors = 0 for every pre-existing
package; no package has a worse candidate exit classification; normalized
diagnostics (progress lines dropped, tree/target paths normalized) are equal
baseline vs candidate for all 15 packages.

## Pre-existing failures (equal and fully recorded on BOTH trees)

1. `init` and `veridian-kernel` (exit 101, both trees):
   `error: couldn't read kernel/src/font8x16.raw: No such file or directory` —
   the binary font asset `kernel/src/font8x16.raw` is NOT tracked at
   `84d3340e` (`git ls-tree 84d3340e -- kernel/src/font8x16.raw` is empty);
   `include_bytes!` therefore fails in any fresh checkout of the base commit.
   Pre-existing base-commit property, untouched by the candidate.
2. `read_elf` and `veridian-trace` (exit 101, both trees):
   `error[E0152]: duplicate lang item in crate core` — the workspace
   `.cargo/config.toml` sets `unstable.build-std = ["core","alloc",
   "compiler_builtins"]` WITHOUT `std`; plain host checks of std-dependent
   packages fail E0152. Pre-existing workspace property (documented since
   V0.R3), untouched by the candidate.

Evidence logs: `logs/r4-mx-<pkg>-{base,cand}.{raw.log,exit,command.txt,cwd.txt,
environment.txt}`; machine-readable sets in `R4-BASELINE-WORKSPACE-MATRIX.json`,
`R4-CANDIDATE-WORKSPACE-MATRIX.json`, `R4-WORKSPACE-MATRIX-COMPARISON.json`.

## Candidate boundary reconfirmation (log `r4-cand-invariants`)

- root `Cargo.toml` delta: +1 member line (`"crates/veridian-vfs-core"`) only
- `Cargo.lock` delta after ALL candidate runs: +1 zero-dependency
  `veridian-vfs-proto` stanza only (source-reachable; no lock churn)
- `.cargo/config.toml` blob identical to baseline (`cc819711…`)
- `kernel/`, `libveridian/`, `.cargo/` diffs vs HEAD: 0 bytes
- untracked: `crates/veridian-vfs-core/` only
