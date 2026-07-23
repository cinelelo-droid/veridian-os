# VFS-1C Full Non-Selected Package Regression Matrix

The selected package (`veridian-vfs-proto`) is gated SEPARATELY (logs
`v1c-tg-*`, see GATES.md). The other 15 workspace members were gated in BOTH
a fresh detached baseline worktree (`/home/leo1l/v1c-work/sim-baseline`
@ `90c3523`) and a fresh detached candidate worktree
(`/home/leo1l/v1c-work/sim-candidate` @ `5077710` = VFS-1C-A), with separate
EMPTY target directories.

Lanes (identical commands on both trees): bare-metal `x86_64-unknown-none`
(12 packages), boot/UEFI `x86_64-unknown-uefi` (veridian-bootloader),
host-only comparative diagnostic (read_elf, veridian-trace).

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

**Verdict: PASS** — package_count 15; candidate_only_compile_errors_total 0;
all_exit_classifications_equal true; no_package_worse_on_candidate true;
all_normalized_diagnostics_identical true (every row:
`normalized_diagnostics_identical = true`,
`candidate_only_normalized_records = []`,
`baseline_only_normalized_records = []`).

## Normalization contract

Normalization (committed script `tools/normalize-matrix.py`, executed and
captured in `logs/v1c-normalize.*`): progress lines dropped; transient cargo
cache-lock coordination lines matching `^\s*Blocking waiting for file lock
on .+$` dropped (0 occurrences in this run; rule retained in the contract);
sim tree → `<TREE>`, target dirs → `<TARGET>`, integration worktree path →
`<WORKTREE>`. Never dropped: `error:`/`warning:` lines, package compilation
failures, rustc/linker diagnostics, missing-file errors. Diagnostics
compared as multisets (parallel error interleaving is run-order, not
diagnostic content).

## Known baseline failures — retained transparently, equal on both trees

1. `init`, `veridian-kernel` (101): untracked `kernel/src/font8x16.raw`
   breaks `include_bytes!` in any fresh checkout (pre-existing base-commit
   property).
2. `read_elf`, `veridian-trace` (101): host E0152 duplicate-lang-item from
   the workspace `build-std = [core,alloc,compiler_builtins]` config without
   `std` (pre-existing workspace property; host lane is comparative only).

Evidence: `logs/v1c-mx-<pkg>-{base,cand}.*`; JSON:
`BASELINE-WORKSPACE-MATRIX.json`, `CANDIDATE-WORKSPACE-MATRIX.json`,
`WORKSPACE-MATRIX-COMPARISON.json`.
