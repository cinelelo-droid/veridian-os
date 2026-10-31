# REV-TCG-CI-R1 — hostile re-review of merged `corr/tcg-ci-r1`

**Lane:** `rev/tcg-ci-r1` off `hoplite/parion-f1e092d0` (tip `a3311b65` —
the `corr/tcg-ci-r1` merge itself; lane commit `ed88b4de` `tcg-ci-r1: ×1`).
Review-only — zero production bytes moved. Reviewed: the merged diff over
`.github/workflows/tcg-smoke.yml`, the corrective pin file
`r_tcg_ci_r1.rs`, the re-derived defect pins in `r_rev_tcg_ci_1.rs`, the
re-aimed needle in `r_tcg_ci.rs`, the `lib.rs` registration, the lane
sidecar `kernel/logs/solo-integration/tcg-ci-r1.cmd.txt`, and ledger row
`| tcg-ci-r1 |`. Merge fidelity: `git diff c3282cbe a3311b65` is byte-equal
to the lane diff (7 files, 364+/34-) — the merge introduced nothing extra
and the script `tools/check-boot-smoke.sh` is untouched.

**Verdict: SOUND — 0c/0M/0m/3n** (external Actions billing blocker carried,
unchanged, out of repo scope). Every closure verified at mechanism level
against the script's env contract, the Actions expression context, and the
pre-fix blob (`c3282cbe:.github/workflows/tcg-smoke.yml`, blob `b52b5f71`).

## Attack-vector disposition (mechanism level)

### (a) Does `RUN_ROOT` actually reach the script? — yes, single binding, env-defaulted

The smoke step exports `RUN_ROOT: ${{ runner.temp }}/runs` (step `env:`).
`tools/check-boot-smoke.sh:85` is `run_root="${RUN_ROOT:-$project_root/target/runs}"`
— the env override wins when set; `run_root=` binds exactly once in the
script (no later re-default can shadow it). `boot_dir="$run_root/boot-smoke-$stamp"`
(:87) and every evidence path derives from `boot_dir`: `esp_dir`,
`blk_disk`, `log_path`, `cmd_side`, `initramfs_dir`, the OVMF_VARS copy,
`build.log`, `serial.com1.out` — full-write census of the script: all
`>>`/redirect targets land under `$boot_dir` except `cargo_target`
(`:297`, `CARGO_TARGET_DIR` or `target/` — build output, deliberately still
inside the cached tree; that is what the cache is for). `${{ runner.temp }}`
is a valid context in step-level `env:` and resolves to `$RUNNER_TEMP`.
**Sound.**

### (b) Upload glob vs actual artifact dir — prefix-exact, no divergence

`path: ${{ runner.temp }}/runs/boot-smoke-*/` is literally the exported
`RUN_ROOT` value (`${{ runner.temp }}/runs`) + `/boot-smoke-*/`. Same
context, same job → same resolution on both steps. The script `mkdir -p`s
`boot_dir` at :121 before any build/QEMU work, so even a preflight
HARNESS-FAIL leaves `boot-smoke.cmd.txt` for the glob to catch. Absolute
paths outside `GITHUB_WORKSPACE` are supported by
`actions/upload-artifact@v4` (path input accepts absolute patterns;
the artifact tree roots at the glob match). **Sound.**

### (c) `runner.temp` on ubuntu-latest — exists, per-job, correct lifetime

`$RUNNER_TEMP` (`/home/runner/work/_temp`) is created by the runner at job
start and is per-job — exactly the property m-TC1-1 needs: a `target`
cache restore cannot inject stale `boot-smoke-*` dirs into the evidence
glob, and run residue cannot accrete into the cargo cache. The upload
step resolves the same `runner.temp` in the same job. **Sound.**

### (d) `failure() || cancelled()` — no success-path garbage

On a green run both predicates are false → upload skipped (no accidental
evidence uploads). A step skip only follows a prior-step failure (no
other step carries an `if:`), and in that case `failure()` fires while
the glob matches nothing → `if-no-files-found: warn` → no artifact, no
garbage. On `timeout-minutes` expiry or manual cancel the job concludes
`cancelled`, the running step is terminated, and the queued upload step
executes because `cancelled()` is true — the documented post-cancel
cleanup mechanism, shipping whatever partial `boot_dir` exists
(`cmd_side` with `stop_reason`, `serial.log`, `build.log`). The hang path
the upload exists for is now covered. **Sound.**

### (e) Concurrency group — ref-keyed, cannot cross-cancel

`group: tcg-smoke-${{ github.ref }}`: the push leg keys
`refs/heads/<branch>`, the `pull_request` leg keys `refs/pull/N/merge`,
`workflow_dispatch` keys the dispatched ref. A PR push therefore cannot
cancel a `hoplite/parion-f1e092d0` run (different group), and the two
legs of the same commit never cancel each other — the comment's claim
verified at the ref-shape level. `cancel-in-progress: true` supersedes
only same-ref runs. **Sound** — with the starvation nit at n-TC1R1-3.

### (f) Re-derived defect pins — discriminate old from new, verified non-vacuous

Checked against the pre-fix blob (`git show c3282cbe:.../tcg-smoke.yml`):
`RUN_ROOT: ${{ runner.temp }}/runs`, `${{ runner.temp }}/runs/boot-smoke-*/`,
`cancelled()`, `concurrency:`, `workflow_dispatch:` are all **absent** on
the old yaml, while `path: target/runs/boot-smoke-*/` and bare
`if: failure()` were present. So:

- `r_rev_tcg_ci_1::defect_run_root_not_relocated` — fails on old (no
  `RUN_ROOT:` env, no runner.temp glob, `path: target/runs` line present);
  passes on new; still fails on any half-revert (env without glob, or a
  `path:` line back under `target/runs`).
- `r_rev_tcg_ci_1::defect_upload_skipped_on_cancel` — its
  `head.rfind("if:")` anchors on the last `if:` before
  `actions/upload-artifact@`; verified no other `if:` substring can sit
  between the upload's own `if:` and its `uses:` (intervening text is
  comments with no `if:` literal). Fails on old `if: failure()` (missing
  `cancelled()`); passes on new.
- `r_tcg_ci_r1::{fix_run_root_relocated, fix_upload_covers_cancel,
  nits_concurrency_and_dispatch, nit_toolchain_comment_accurate}` — each
  asserts a repaired needle absent on the old blob.
- `r_tcg_ci.rs::workflow_wires_the_gate` re-aim — see n-TC1R1-1.

`step_block`'s end-boundary (`\n      - name:` at the step indent) holds:
the upload step is last, so its slice is bounded by EOF; the smoke slice
stops at the upload's `- name:` line and cannot leak the upload's own
`path:` into the smoke block. **Sound.**

## Findings

### n-TC1R1-1 (nit) — the re-aimed `r_tcg_ci.rs` upload needle is a substring of the pre-fix path

The needle `runs/boot-smoke-*/` is contained in the old defective
`path: target/runs/boot-smoke-*/`, so `workflow_wires_the_gate` passes on
both the old and new yaml — it no longer discriminates the relocation.
Not a coverage hole: m-TC1-1's location assertion is carried by
`r_tcg_ci_r1::fix_run_root_relocated` (full glob + no `path: target/runs`
line) and the re-derived `defect_run_root_not_relocated`; the wiring pin
only asserts "an evidence glob exists," which holds in both shapes.
Recorded because a re-aim ideally keeps the needle discriminating (e.g.
keeping the `path: ` prefix or the `runner.temp` literal); pinned at
mechanism level in `r_rev_tcg_ci_r1::rederived_pins_carry_discrimination`.

### n-TC1R1-2 (nit) — supersede-cancelled runs upload truncated evidence

`cancelled()` fires on *any* cancellation, including `cancel-in-progress`
supersede on the same ref — so every superseded push ships a partial
`tcg-boot-smoke-evidence` artifact indistinguishable by name from genuine
hang/timeout evidence. No status-check function can discriminate
supersede-cancel from timeout/manual-cancel, so the shape is inherent to
`failure() || cancelled()`; cost is artifact noise only, and retention
bounds it. Alternative (`cancelled() && …`) does not exist in the
expression language. Accepted as documented noise.

### n-TC1R1-3 (nit) — per-ref `cancel-in-progress` can starve the trunk gate under merge bursts

On `hoplite/parion-f1e092d0` the orchestrator merges continuously; each
merge push cancels the previous merge's in-flight TCG run (up to 60 min).
Under a merge burst, no post-merge trunk run completes until the cadence
pauses — intermediate commits never get runtime evidence, and the trunk
gate's completed-run signal goes silent for the burst duration. The
*newest* tip always wins the gate, so the tree's latest state is still
covered and the trade-off is standard CI-supersede practice; if trunk
completion evidence is ever required, the fix is a `github.ref`-gated
`cancel-in-progress` (cancel on lane refs, queue on trunk). Recorded;
no change requested.

### Carried external blocker (not a file defect, unchanged)

REV-TCG-CI-1's account-billing blocker still stands: every Actions job on
the account dies at scheduling, so the *corrected* workflow has also never
executed — the fix is verified by shape and pin non-vacuity only. Also
carried: pre-fix caches can still restore stale `target/runs/boot-smoke-*`
dirs into `target/` — now inert (the glob no longer reaches `target`,
the script no longer writes there) and evicted on cache-key rotation.

## What verified clean (no findings)

- Merge fidelity: `c3282cbe..a3311b65` ≡ lane diff exactly; script
  byte-untouched; `lib.rs` union is clean sorted inserts + END decl.
- `yaml.safe_load` parses the new workflow; `permissions: contents: read`
  suffices for `upload-artifact` (runtime token, not `GITHUB_TOKEN`).
- All four `uses:` SHA pins unchanged; no `secrets.*` added.
- Zero `||`-disjunct assert bodies added (disjunct census stays at 17);
  zero new central-table keys (no LoC/size assertions needed — yaml
  review only).
- Sorted registration: `r_rev_tcg_ci_r1` MODS entry after
  `r_rev_tcg_ci_1` (`'1' < 'r'`), `| rev-tcg-ci-r1 |` ROWS entry after
  `| rev-tcg-ci-1 |`, `pub mod r_rev_tcg_ci_r1;` at lib.rs END.

## Pins

`kernel/tests/r01a-host/src/r_rev_tcg_ci_r1.rs` — 6 tests: the
RUN_ROOT→`boot_dir` env chain with single-binding proof; upload-glob
prefix-exactness vs the env value + `if-no-files-found` skip semantics;
`failure() || cancelled()` gate on the upload step only; ref-keyed
concurrency group + `cancel-in-progress` + `workflow_dispatch`; the
re-derived-pin discrimination check (corrective + review pins carry the
full runner.temp needles, so n-TC1R1-1's weak needle is backed by real
coverage); lane bookkeeping (MODS/ROWS/END, ledger row, audit doc,
sidecar).

## Gates

Host-suite `--lib`, `tools/check-abi-freeze.sh`, kernel `cargo check`
(4 feature profiles) + shared/shell/userland_rt/assistant/init/registry/
bootcheck, crate tests (vfs-core, microtensor-core, microtensor-kv-cache)
— verbatim tails in `kernel/logs/solo-integration/rev-tcg-ci-r1.cmd.txt`.
Branch `rev/tcg-ci-r1` only; no base-branch push, no merge.
