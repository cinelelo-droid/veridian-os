# VFS-1B Full Pre-Existing Workspace Regression Matrix

The selected package (`veridian-vfs-proto`) is gated SEPARATELY (logs
`v1b-tg-*`, see GATES.md). The other 15 workspace members were gated in BOTH
a fresh detached baseline worktree (`/home/leo1l/v1b-work/sim-baseline`
@ `f560b7a`) and a fresh detached candidate worktree
(`/home/leo1l/v1b-work/sim-candidate` @ `3418406` = VFS-1B-A), with separate
EMPTY target directories (`target-v1b-base`, `target-v1b-cand`).

Lanes (identical commands on both trees, derived from manifests + repo
tooling): bare-metal `x86_64-unknown-none` (12 packages), boot/UEFI
`x86_64-unknown-uefi` (veridian-bootloader), host-only comparative
diagnostic (read_elf, veridian-trace).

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

**Verdict: PASS.** candidate-only compile errors = 0; all exit
classifications equal; no package worse on candidate; normalized diagnostics
identical for all 15 packages.

## Known baseline failures — retained transparently, equal on both trees

1. `init`, `veridian-kernel` (101): untracked `kernel/src/font8x16.raw`
   breaks `include_bytes!` in any fresh checkout of the base (pre-existing
   base-commit property, documented since V0.R4).
2. `read_elf`, `veridian-trace` (101): host E0152 from the workspace
   `build-std = [core,alloc,compiler_builtins]` config without `std`
   (pre-existing workspace property; host lane is a comparative diagnostic
   only).

Evidence: `logs/v1b-mx-<pkg>-{base,cand}.*`; JSON:
`BASELINE-WORKSPACE-MATRIX.json`, `CANDIDATE-WORKSPACE-MATRIX.json`,
`WORKSPACE-MATRIX-COMPARISON.json`.
