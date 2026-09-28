# REV-TCG-CI-1 — hostile review of the merged TCG boot-smoke CI wiring

Date: 2026-09-28. Branch `rev/tcg-ci-1` off `hoplite/parion-f1e092d0`
tip `65d073ec` (the reviewed work is merged: `feat/tcg-ci` commit
`75a7a2cd`, merge `65d073ec`; report of record `docs/tracku/TCG-CI.md`,
workflow `.github/workflows/tcg-smoke.yml`, pins `r_tcg_ci.rs`,
lane sidecars `kernel/logs/solo-integration/tcg-ci*.cmd.txt` +
`tcg-ci.serial.log`). Review lane — read-only on production files:
findings filed, nothing fixed (pin module + this report + ledger row +
sidecar only). Commit style `rev/tcg-ci-1: ×N`; pins module
`r_rev_tcg_ci_1` (`kernel/tests/r01a-host/src/r_rev_tcg_ci_1.rs`).

Under review: the CI wiring for `tools/check-boot-smoke.sh` — a new
dedicated workflow running the TCG boot-smoke gate on `push` to every
branch plus every `pull_request`, with the pinned nightly, the
QEMU/OVMF/binutils install, a `target`-inclusive cargo cache, a 60-min
job bound around a 1200s boot-wait bound, and failure-only artifact
upload. The gate script itself is out of review scope (pinned verbatim
by `r_tcg_gate*`) except where the wiring interacts with its contract.

Verdict: **SOUND — `0c/0M/2m/3n` + one external blocker (not a file
defect).** The wiring is mechanically correct end-to-end: exit codes
propagate, both timeout layers are coherent, the every-push scope is
the right one for the lane-merge model, every silent-skip vector fails
closed through the script's own HARNESS-FAIL preflight, all four
actions are SHA-pinned, permissions are least-privilege, and no
secrets exist to leak. Two minors and three nits follow; none is a
false-pass vector. The blocker: **the job has never executed** — see
"External blocker" below.

## Method

Read `.github/workflows/tcg-smoke.yml` against
`tools/check-boot-smoke.sh` line by line (exit-code contract,
preflight set, probe protocol, run-dir placement), `r_tcg_ci.rs`,
`docs/tracku/TCG-CI.md`, both lane sidecars, and the committed
`tcg-ci.serial.log` (sha256 `e80ce841…` — matches the sidecar's
`log_sha256=` verbatim). Compared posture against `host.yml`
(same four SHA pins, same `contents: read`). Verified the serial
evidence at mechanism level: `vfs:`/`tmpfs:` each land as sole header
lines (serial lines 475/481), `processes (pm door LIST):` answers the
`ps` probe (line 484), `[uart] claimed by 19` at line 469 precedes
`U3WIRE`/`veridian> ` — the claimed-mode evidence set, exactly as the
script's probe protocol requires. Verified merge fidelity of
`65d073ec`: `git diff 65d073ec^1 65d073ec -- tools/check-boot-smoke.sh`
is empty (script byte-untouched) and the `lib.rs` conflict resolution
is a clean union (both decls appended at END). Queried live CI state
via `gh api` on the three tcg-smoke runs and the surrounding
host/abi-freeze runs.

## External blocker (observed live, not a file defect)

**Every GitHub Actions job on this account fails at scheduling.** Run
36385880565 (`feat/tcg-ci` push), 36386080993 and 36386558857
(`hoplite/parion-f1e092d0` pushes) all conclude `failure` in ~3s with
**zero steps executed**; the job annotation is:

> The job was not started because recent account payments have failed
> or your spending limit needs to be increased.

host.yml and abi-freeze.yml fail identically on every push in the same
window (e.g. run 36385702094 — all 15 jobs dead in ~2s each), so this
is account-level, not something the lane's diff introduced. Two honest
consequences the review must record:

1. The lane's claim "CI green is the evidence" has never been
   demonstrated — there is no green run of this workflow anywhere. The
   wiring was verified by shape only; no TCG boot has ever run on CI.
2. Until billing is fixed the gate exists as a permanently-red check —
   fail-closed by death, evidence-free. A corrective lane cannot
   resolve this in-repo; it needs the account's Billing & plans
   settings.

## Verified sound

- **(1) A boot-smoke failure fails CI — exit codes propagate.** The
  script runs `set -euo pipefail` (check-boot-smoke.sh:63) and exits
  0/2/3 explicitly (702/721, 124); the workflow invokes it bare
  (`run: tools/check-boot-smoke.sh --timeout 1200`, tcg-smoke.yml:80)
  under the default `bash -eo pipefail` step shell with no
  `continue-on-error`, no `|| true`, no capture-and-swallow. Any
  BOOT-FAIL or HARNESS-FAIL fails the step, then the job, then the
  check. The artifact step (`if: failure()`, :82) cannot mask a
  failure — it runs *because* one happened.
- **(2) The two timeout layers are coherent.** The script's
  `--timeout` bounds only the boot-wait loop (`deadline` computed at
  :540, *after* build+staging) and `timeout-minutes: 60` (:38) bounds
  the whole job — build included. Probe window (300s) sits inside the
  1200s boot bound inside the 60min job bound. Lane-measured boot was
  ~80s, so the bound has order-of-magnitude slack. (The cold-build
  half of the 60-min envelope is unproven — see the external blocker.)
- **(3) The every-push scope is correct for the merge model.** Lanes
  push lane branches and the orchestrator merges; a `hoplite/**`-only
  trigger would first fire on the defect *after* it lands. `branches:
  ['**']` (:26) also covers post-merge pushes to the base — the merged
  tree is re-gated on every land. `pull_request:` (:28) covers the
  review path and tests the merge ref, not just the branch head.
- **(4) No silent-skip vector.** Install order is sound (apt before
  first use, `&&`-chained under `-e`); a missing qemu/ovmf/objcopy or
  the absent `x86_64-unknown-uefi` target dies in the script's
  preflight as `HARNESS-FAIL` exit 3 → red, never skipped. The job
  has no `if:` gate, no path filters, no `paths-ignore`. Runner-image
  drift (ubuntu-latest rolling toward Ubuntu 26) can only produce
  HARNESS-FAIL, not a silent pass.
- **(5) SHA pinning is correct and consistent.** All four `uses:` are
  40-hex pins identical to host.yml's (checkout `11bd7190` = v4.2.2,
  dtolnay/rust-toolchain `02cb101e`, cache `0400d5f6` = v4.2.4,
  upload-artifact `ea165f8d` = v4.6.2). Cache key hashes
  `Cargo.lock` + `rust-toolchain.toml`, so a toolchain bump
  invalidates; the toolchain itself is installed fresh per run (never
  cached). Cargo's content/fingerprint addressing makes the
  prefix-matched `restore-keys` restore correctness-neutral — stale
  `target` objects rebuild, they don't inject.
- **(6) Permissions are minimal and no secrets exist.**
  `permissions: contents: read` is the only grant; upload-artifact
  uses the runtime token, not GITHUB_TOKEN. The workflow references
  zero `secrets.*` — confirmed by inspection and pinned.
- **(7) The "probes-unanswered wedge resolved" claim holds against
  the actual probe protocol.** The protocol injects `ls`/`ps` only
  after the spine + `U3WIRE` + `veridian> ` all land, re-asks
  unanswered probes on a 30s cadence inside a 300s window, and verdict
  `probes-unanswered` exits BOOT-FAIL split on zero-post-injection
  growth (`rx_silent` vs `probe_answers_unmatched`). The lane's live
  run shows `probes_injected=ls,ps` → `stop_reason=markers-complete`
  and the committed wire carries all three answers as sole lines
  (`vfs:`, `tmpfs:`, `processes (pm door LIST):`) — the corr/uart-rx
  RX-drain fix holds under the script's real protocol. Pinned on the
  committed log bytes.
- **(8) Mode contract intact under CI.** `mode=claimed` evidence set
  (ordered pre-claim spine + UART-direct markers + probe answers) is
  what the run produced; the FORBIDDEN_PATTERNS set and the scoped
  `exception_hit` are the r_tcg_gate_r1-pinned shapes, unmodified by
  this lane (merge diff on the script is empty).

## Findings

### m-TC1-1 (minor) — run dirs live inside the cached `target/`; stale boots ride the cache into the evidence glob

`check-boot-smoke.sh:85` defaults `RUN_ROOT` to
`$project_root/target/runs`; the workflow caches `target`
(tcg-smoke.yml:68) and uploads `target/runs/boot-smoke-*/` on failure
(:88). Two mechanisms follow:

- **Pollution:** a cache restore (restore-keys prefix match) lands
  *previous* runs' `boot-smoke-*` dirs in the workspace; the failure
  glob then bundles them, so a failed run's artifact can carry an old
  PASS `serial.log` next to the current run's — misleading at exactly
  the diagnostic moment. If a run dies before `mkdir` (it can't — the
  script creates the dir at :121, before preflight — but a scheduled
  cancellation could), restored stale dirs even satisfy the glob where
  the current run left nothing.
- **Bloat:** every successful run leaves esp/ + `d1.img` + serial.log
  + build.log under `target/runs/` (only `initramfs_dir` is removed on
  pass, :701); on each cache-key rotation that residue is persisted
  into the cache and accretes across runs.

Fix direction (either): pass `RUN_ROOT` outside `target` in the smoke
step (e.g. `RUN_ROOT: ${{ runner.temp }}/runs`) **and** repoint the
upload path to match, or add a `!target/runs` exclusion line to the
cache `path:` block. Fail direction today is still closed — wrong
evidence is shipped, never a wrong verdict — hence minor. *Defect pin:
`defect_run_root_not_relocated` fails on this tree.*

### m-TC1-2 (minor) — `if: failure()` skips the evidence upload on job cancellation

tcg-smoke.yml:82. GitHub's `failure()` is false when the job
conclusion is `cancelled` — and `timeout-minutes: 60` (:38) produces
exactly that conclusion: on timeout GitHub cancels the job, `failure()`
does not match, the upload is skipped. The evidence leg is therefore
unreachable on the one path it exists for — a hang that escapes the
script's own bound (e.g. a build-system wedge; the script bounds only
the boot wait). Manual cancellation loses evidence the same way.

Fix direction: `if: failure() || cancelled()` — uploads on both
conclusions while still shipping nothing on success. Minor because the
designed wedge path (script's own `--timeout`/probe deadline →
BOOT-FAIL) still uploads correctly. *Defect pin:
`defect_upload_skipped_on_cancel` fails on this tree.*

### n-TC1-1 (nit) — double-fire and no concurrency bound

`push` + `pull_request:` both fire on a push to a branch with an open
same-repo PR — two TCG jobs per push (the PR leg usefully tests the
merge ref, so this is arguably intended — but it is undocumented and
unbounded). No `concurrency` group either, so rapid successive pushes
queue full TCG jobs serially. Cost/noise only; fix direction is a
`concurrency:` group with `cancel-in-progress: true`.

### n-TC1-2 (nit) — no `workflow_dispatch`

The gate cannot be re-run on demand (e.g. to prove it after a
runner-image or OVMF drift, or once billing is restored) without
pushing an empty commit. One trigger line fixes it.

### n-TC1-3 (nit) — toolchain comment overclaims

tcg-smoke.yml:48-49 repeats host.yml's "the action's `toolchain` input
is required — it does not read rust-toolchain.toml". dtolnay's action
does read `rust-toolchain.toml` when `toolchain` is omitted; the input
is genuinely needed here anyway for the extra `x86_64-unknown-uefi`
target the manifest doesn't declare. Harmless comment inaccuracy, same
in both files.

### Observation (not a finding) — the gate is advisory in-repo

Nothing in the repository makes `tcg-boot-smoke` a *required* check —
enforcement lives in branch protection, outside the tree, and under
the orchestrator-merge model a red check informs rather than blocks.
Combined with the external blocker, today's effective behavior is a
permanently-red check on every push. Deliberate-vs-oversight is the
orchestrator's call; recorded.

## Disposition

The wiring is sound and every claim that is checkable in-repo or on
the committed wire evidence verifies at mechanism level. The two
minors are evidence-hygiene gaps on failure paths, not false-pass
vectors; corrective lane can close both in the workflow alone (the
script needs no edit — `RUN_ROOT` is already an env override). The
external blocker is out of repo scope but must be cleared before this
gate can ever produce its first green — recommend surfacing it to the
orchestrator immediately since it also silently deadens host.yml and
abi-freeze.yml.
