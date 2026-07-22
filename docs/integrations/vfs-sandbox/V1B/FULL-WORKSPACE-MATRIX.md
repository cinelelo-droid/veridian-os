# VFS-1B Full Pre-Existing Workspace Regression Matrix

## VFS-1B.R1 normalization correction

The VFS-1B comparison was regenerated from the EXISTING committed raw logs
(matrix NOT rerun) with an extended normalization rule that drops transient
Cargo package-cache lock coordination records:

```
^\s*Blocking waiting for file lock on .+$
```

These lines (3 occurrences across `v1b-mx-veridian-bootloader-base` and
`v1b-mx-vision_agent-cand` raw logs) are cargo coordination output, NOT
compiler diagnostics. The VFS-1B normalizer had left them in, which made the
`vision_agent` row's normalized diagnostics differ baseline vs candidate by
exactly one transient line. With the rule added, the regenerated
`WORKSPACE-MATRIX-COMPARISON.json` reports, and this document confirms:

- package_count = 15
- candidate_only_compile_errors_total = 0
- all_exit_classifications_equal = true
- no_package_worse_on_candidate = true
- **all_normalized_diagnostics_identical = true** — every package row:
  `normalized_diagnostics_identical = true`,
  `candidate_only_normalized_records = []`,
  `baseline_only_normalized_records = []`
- verdict = PASS
- transient_filelock_lines_excluded = 3

Never dropped by the rule: `error:`/`warning:` lines, package compilation
failures, rustc/linker diagnostics, missing-file errors. Self-describing
capture: `logs/v1b-r1-normalize.*` (exit 0; normalizer script
`/home/leo1l/v1b-r1-work/normalize-matrix.py`, sha256
`67b67487492ba0210993878b84badb1eca437ecffc0d65a43679ae03dab0803c`).
Exit codes, test counts and package-set results are unchanged by R1.

## VFS-1B record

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
