# VFS-1D Full Non-Selected Package Regression Matrix

The selected package (`veridian-vfs-proto`) is gated SEPARATELY (logs
`v1d-tg-*`, `v1d-cr-*`, see GATES.md / CLEAN-ROOM.md). The other 15
workspace members were gated in both fresh AUTHENTICATED simulation
worktrees, bound to the exact VFS-1D commits via
`MATRIX-WORKTREE-PROVENANCE.tsv` (logs `v1d-provenance-{baseline,candidate}-*`):

- baseline `/mnt/c/Users/leo1l/veridian-vfs-v1d-matrix-baseline`
  @ `f2c7e7b009d6bb0a9089a386dd197b6aa684cec8` (tree `fb97e8e2…`, crate
  manifest blob `e4f0606b…` = generated stage-1 manifest, lib blob
  `a73792dc…` = VFS-1C shell; status clean, diff-check empty);
- candidate `/mnt/c/Users/leo1l/veridian-vfs-v1d-matrix-candidate`
  @ `a7da5b579e62968cfdafbd7d48bc24e7f9c8a210` = VFS-1D-A (tree
  `a635c645…`, crate manifest blob `e74f0c2f…` = canonical manifest, lib
  blob `c9b06a32…` = canonical full lib.rs; status clean, diff-check empty);
- root Cargo.toml/Cargo.lock blobs equal on both sides
  (`fc625b1d…` / `54dae316…`).

The 15 non-selected packages were run on those exact worktrees
(`v1d-mx-<pkg>-{base,cand}.*`) with fresh initially-empty target
directories (`/home/leo1l/v1d-work/target-v1d-{base,cand}`), using the
command plan emitted by the committed single-source-of-truth planner
`tools/matrix-plan.py` (lanes identical to the normalizer's `lane_for`).

Lanes (identical commands on both trees): bare-metal `x86_64-unknown-none`
(12 packages), boot/UEFI `x86_64-unknown-uefi` (veridian-bootloader),
host-only comparative diagnostic (read_elf, veridian-trace).

## Results

| package | lane | baseline exit | candidate exit | candidate-only errors | diagnostics |
|---|---|---|---|---|---|
| init | bare-metal | 101 | 101 | 0 | identical (pre-existing) |
| libveridian | bare-metal | 0 | 0 | 0 | identical |
| llm_agent | bare-metal | 0 | 0 | 0 | identical |
| microtensor-core | bare-metal | 0 | 0 | 0 | identical |
| microtensor-kv-cache | bare-metal | 0 | 0 | 0 | identical |
| read_elf | host-only | 101 | 101 | 0 | identical (pre-existing) |
| registry | bare-metal | 0 | 0 | 0 | identical |
| veridian-bootloader | boot-uefi | 0 | 0 | 0 | identical |
| veridian-fault-injection | bare-metal | 0 | 0 | 0 | identical |
| veridian-kernel | bare-metal | 101 | 101 | 0 | identical (pre-existing) |
| veridian-shared | bare-metal | 0 | 0 | 0 | identical |
| veridian-state-machine | bare-metal | 0 | 0 | 0 | identical |
| veridian-trace | host-only | 101 | 101 | 0 | identical (pre-existing) |
| veridian-validation-core | bare-metal | 0 | 0 | 0 | identical |
| vision_agent | bare-metal | 0 | 0 | 0 | identical |

**Verdict: PASS** — package_count 15; candidate_only_compile_errors_total 0;
all_exit_classifications_equal true; no_package_worse_on_candidate true;
all_normalized_diagnostics_identical true (every row:
`normalized_diagnostics_identical = true`,
`candidate_only_normalized_records = []`,
`baseline_only_normalized_records = []`; per-row assertions in
`logs/v1d-normalize.raw.log`).

## Normalization contract

Normalization was performed by the committed path-independent tool
`tools/normalize-matrix.py` (derived from the VFS-1C.R1 normalizer; phase
parameterized via `--phase`; commit arguments validated against
`MATRIX-WORKTREE-PROVENANCE.tsv`). Capture `logs/v1d-normalize.*` (exit 0).
Negative control: a wrong baseline commit argument (VFS-1C's 90c3523…) is
REJECTED with exit 1 (`logs/v1d-normalize-negative.*`).

Material rules (unchanged from VFS-1C.R1): progress lines dropped;
transient cargo cache-lock coordination lines matching `^\s*Blocking
waiting for file lock on .+$` dropped (0 occurrences in this run; rule
retained in the contract); sim worktree path → `<TREE>`, per-log
CARGO_TARGET_DIR → `<TARGET>`. Never dropped: `error:`/`warning:` lines,
package compilation failures, rustc/linker diagnostics, missing-file
errors. Diagnostics compared as multisets (parallel error interleaving is
run-order, not diagnostic content).

## Known baseline failures — retained transparently, equal on both trees

1. `init`, `veridian-kernel` (101): untracked `kernel/src/font8x16.raw`
   breaks `include_bytes!` in any fresh checkout (pre-existing base-commit
   property).
2. `read_elf`, `veridian-trace` (101): host E0152 duplicate-lang-item from
   the workspace `build-std = [core,alloc,compiler_builtins]` config
   without `std` (pre-existing workspace property; host lane is
   comparative only).

Evidence: `logs/v1d-mx-<pkg>-{base,cand}.*`; JSON:
`BASELINE-WORKSPACE-MATRIX.json`, `CANDIDATE-WORKSPACE-MATRIX.json`,
`WORKSPACE-MATRIX-COMPARISON.json`.
