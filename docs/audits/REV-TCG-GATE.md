# REV-TCG-GATE — hostile review of feat/tcg-gate

Date: 2026-09-28. Branch `rev/tcg-gate-1` off
`hoplite/parion-f1e092d0` tip `a8693ca7` (the reviewed work is merged:
`feat/tcg-gate` commit `0f183f46`, merge `44d76cdb`; report of record
`docs/tracku/TCG-GATE.md`, gate `tools/check-boot-smoke.sh`, pins
`kernel/tests/r01a-host/src/r_tcg_gate.rs`). Review lane — read-only on
production files: findings filed, no code fixed (pin module + this
report + ledger row + sidecar only). Commit style `rev-tcg-gate-1: ×N`;
pins module `r_rev_tcg_gate`
(`kernel/tests/r01a-host/src/r_rev_tcg_gate.rs`).

Under review: an OPTIONAL standalone TCG runtime gate — boot the real
image headless under QEMU TCG on the default manifest profile, assert
an ordered SYS_PRINT spine + (claimed mode) UART-direct markers +
injected `ls`/`ps` probes or (unclaimed mode) the full SYS_PRINT set,
fail on `FATAL`/`PANIC`/`panic`/`FAIL`/`unhandled`, exit 0/2/3.

Verdict: **REVISE — `0c/1M/3m/7n`**. The gate's load-bearing machinery
verified sound — mode detection is fail-closed (never vacuous), the
`ps` probe marker is ACK-gated, the claim marker rides the ungateable
emergency-write path, the poll loop is deadline-bounded, staging is
manifest-driven, FIFO plumbing is correct, and the gate is genuinely
unwired from `check-abi-freeze`/CI. But one asserted proof leg is
**void**: `PROBE_LS_MARKER="vfs:"` is satisfied by the refusal line
`vfs: not registered` — observed live on this lane's own run — so the
documented "ls proves registry + vfs + tmpfs serving" claim is not
what the wire asserts. Three minor findings (one-shot probe injection,
`rx_silent` misdiagnosis, a fatal-exception vocabulary gap the
forbidden scan cannot express) and seven nits follow.

## Method

Read `tools/check-boot-smoke.sh` in full, `docs/tracku/TCG-GATE.md`,
`kernel/tests/r01a-host/src/r_tcg_gate.rs`, then verified every
asserted marker against the emitting source (`init/src/{main,loader,
pm_delegation}.rs`, `pm/src/{pack,spawn_door,main}.rs`,
`bootcheck/src/{main,choreo,gauntlet}.rs`, `vfs_server/src/main.rs`,
`console/src/main.rs`, `shell/src/main.rs`, `kernel/src/serial.rs`,
`kernel/src/arch/x86_64/interrupts.rs`, `kernel/src/panic.rs`), the
manifest path (`tools/manifest.py members` vs `manifest/userland.toml`),
and the sibling runner convention (`tools/run-userland-tcg.sh`). Then
**ran the gate once on tip** (`a8693ca7`, QEMU 6.2.0, TCG, default
timeout 900s): full release build + ESP/D1 staging + boot — artifacts
under `target/runs/boot-smoke-20260928-005311/`.

## Live-run result (this lane, on tip)

`BOOT-FAIL (mode=claimed)`, `stop_reason=probes-unanswered`,
`rx_silent=1`, exit 2 — the gate failed loudly, as it should, but the
wire tells a different story than the sidecar:

- `[uart] claimed by 13` fired mid-boot; `U3WIRE` + `veridian> ` on
  the wire; mode detection flipped to claimed exactly as designed.
- **The RX path answered** — unlike the lane's first run (`probes`
  genuinely silent then), injected `ls`/`ps` were echoed and executed:
  `ls` → `vfs: not registered` / `tmpfs:` + listing; `ps` → the
  registry-probe fallback table (`blk/vfs/pm/spawn absent`,
  `console/shell/tmpfs registered`). The uart-rx wedge is therefore
  intermittent or already healed by later merges — but `pm` (and
  `vfs`/`blk`) never registered by probe time; whether that is a
  still-booting service under TCG or a wedged domain is unobservable
  from the wire (pm's markers sit in the held ring — the documented
  blind spot).
- The verdict was correct; the recorded cause (`rx_silent=1`) was
  wrong — RX demonstrably answered. See m-TG-2.
- `vfs: not registered` satisfied `PROBE_LS_MARKER` — the M-TG-1
  defect firing live.
- Serial line 33: `[EXCEPTION] #BP Breakpoint` — the unconditional
  `int3` self-test (`kernel/src/main.rs:1561`) — printed on the wire,
  unflagged. See m-TG-3.
- A print splice was observed mid-wire: `[loader] Spawning driver
  domain '` followed by `[CONSOLE] CONSOLE_RDI_MATCH ...` — a racing
  domain's output interleaved inside a spawn marker's line. See n-TG-7.

## Verified sound

- **Mode detection cannot vacuously pass.** `claim_mode="pending"`
  falls through to evaluation against the *full* unclaimed set
  (extended spine + pm trio + presence + choreo + `veridian> `), so a
  claim marker that never fires cannot shrink the evidence set. Once
  `[uart] claimed by` lands, the claimed set still requires the
  ordered spine + `U3WIRE` + prompt + both probe answers — no marker
  is dropped silently. `[uart] claimed by` itself rides
  `emergency_write_str` (serial.rs:316), the ungated path, so the
  detector cannot be self-masked by the diversion it detects.
- **`ps` marker is ACK-gated.** `pm_ps` prints `processes (pm door
  LIST):` only after `class == SPAWN_OP_ACK` (shell/src/main.rs:795+);
  an absent/dead pm takes the `domains by registry probe` fallback and
  never emits the marker — confirmed live.
- **Spine ordering is genuinely enforced.** `scan_log ordered` runs on
  the final log regardless of mode; the spine's last marker
  (`console.elf`) precedes the earliest possible claim bind (the claim
  requires the console provider's live COM1 range).
- **Forbidden scan is bidirectionally checked** (in-loop fast-fail +
  post-run re-scan) and its uppercase-only `FAIL` shape correctly
  dodges OVMF's lowercase `failed` probe noise (observed harmless in
  the log).
- **QEMU lifecycle** covers early exit (`kill -0` poll → `qemu-exited`
  BOOT-FAIL), timeout (deadline-bounded loop), INT/TERM/EXIT trap
  cleanup, `exec 8<>` held-fd FIFO semantics (QEMU .in never blocks),
  background `cat` drain on `.out`.
- **Staging is manifest-driven**: `manifest.py members` skips
  `kind=init` from the tar (ESP-staged), skips `optional=yes` without
  `--with-assistant`, builds each member's declared features — and
  `tar --format=ustar` matches init's initramfs reader.
- **OPTIONAL status held**: `check-abi-freeze.sh` contains no
  reference to `check-boot-smoke` (re-verified).
- **Sidecar is append-only evidence**: TIMESTAMP/BRANCH/BASE/COMMAND/
  TIMEOUT/FEATURES/QEMU_PID/mode/probes/marker findings/log sha256.

## Findings

### M-TG-1 (major) — the `vfs:` probe marker is satisfied by the refusal path

`PROBE_LS_MARKER="vfs:"` is a bare substring grep. `cmd_ls` writes the
namespace tag **before** the `fs_open` outcome is known:

```text
shell/src/main.rs:1400  for (svc, tag) in [("vfs","vfs"), ("tmpfs","tmpfs")]
  success: con_write(tag) + ":\r\n" + listing
  refusal: con_write(tag) + con_line(": not registered")   →  "vfs: not registered"
```

`"vfs: not registered"` contains `"vfs:"` — observed live this run
(serial line 425). So the claimed-mode `ls` leg proves only that `ls`
*executed*; vfs/tmpfs can be entirely unregistered and the marker still
fires (it did — `vfs` was `absent` in the registry probe). Had `pm`
registered, this boot would have **PASSED with vfs dead**. The doc's
proof table row — "`ls` answers `vfs:` ⇒ registry + vfs + tmpfs
serving" — is not delivered by the marker. The 4-char substring is
also fragile in the other direction: any Debug-formatted struct dump
containing `num_vfs:`/similar (e.g. `InvalidPciSriovVfCount` printed
via `[PCI] probe failed: {:?}`) would satisfy it without any `ls`.

Fix direction: require a success-only artifact — e.g. assert a known
listing entry under the `vfs:` header, or have `cmd_ls` print a
distinct success shape on the console path (`[SHELL] ls ns=` is
SYS_PRINT — diverted under claim — so it cannot serve); equivalently,
`grep -F "vfs: not registered"` absence could be added as a negative
marker.

### m-TG-1 (minor) — probes are one-shot; a slow-but-live service reads as wedged

Probes fire exactly once, the instant the claimed-mode marker set first
completes (`probes_sent` 0→1 behind the `-eq 0` guard), and never
re-inject. On TCG, prompt-vs-service-readiness skew is minutes-scale:
`pm`/`vfs`/`blk` can legitimately still be coming up when `ps`/`ls`
run once — the fallback answer is permanent evidence on the wire even
after the service registers, and no second `ps` ever re-asks. The
window (`TCG_SMOKE_PROBE_TIMEOUT`, 300s) bounds the wait for *answers*
but the questions were spent at t≈0. This run may be exactly that
shape: `pm absent` at probe time, indistinguishable from a wedge.

Fix direction: re-inject `ls`/`ps` on a cadence inside the probe
window until both markers land (idempotent, shell-safe), or gate
injection on a later landmark.

### m-TG-2 (minor) — `probes-unanswered` conflates silent RX with marker-absent answers

`verdict=probes-unanswered` fires whenever `probe_deadline` lapses with
either probe marker missing — then the sidecar records `rx_silent=1`
and the console message names the IRQ4→rx-drain path. Observed live:
RX answered (echo + `ls`/`ps` output) yet `rx_silent=1` was written —
the flag actually means "expected marker absent", which includes
service-absent, fallback-path, and marker-rename shapes. The mislabel
steers the next reader to the UART driver when the truth was up-stack
(registry/pm). Fix direction: record `rx_silent` only when the log
grew by zero bytes post-injection; otherwise a distinct
`probe_answers_unmatched` class.

### m-TG-3 (minor) — the forbidden scan cannot express the kernel-exception fatal class

`FORBIDDEN_PATTERNS` = `FATAL`/`PANIC`/`panic`/`FAIL`/`unhandled`. The
kernel's halting exception handlers emit `[EXCEPTION] #XX ...` (14
sites in interrupts.rs, 14 `halt_loop` call sites) and only #DE adds
`This is fatal — halting.` — lowercase `fatal`, deliberately excluded
by the uppercase-only design. Two constraints collide:

- `[EXCEPTION]` **cannot** be added to the set: the unconditional
  `int3` self-test (`kernel/src/main.rs:1561`, `[KERN] Testing
  breakpoint exception`) emits `[EXCEPTION] #BP` on every healthy boot
  — observed at serial line 33 of this run — and would false-positive
  every pass.
- `This is fatal — halting.` escapes the set as written (lowercase).

So a halting kernel exception is never a *forbidden line* — it is
caught only transitively (wedged markers → timeout/BOOT-FAIL), and the
doc's "fails even if markers completed" clause does not hold for this
class (a post-marker kernel fault passes invisibly). Fix direction:
the fatal paths need a scan-able discriminator (e.g. uppercase
`[FATAL]` on halting exception paths, matching the existing FATAL
convention) rather than broadening the pattern list over the ambiguous
`[EXCEPTION]` token.

### n-TG-1 (nit) — `kill_qemu` has no SIGKILL escalation

`kill "$qpid"` (SIGTERM) then `wait "$qpid"` — a QEMU that ignores
SIGTERM wedges the wait forever; `--timeout` bounds only the poll loop,
not teardown. In practice QEMU-6.2 honors TERM; the bound gap is real
but low-risk.

### n-TG-2 (nit) — `dma-translation` not probed on QEMU ≥7.x

`run-userland-tcg.sh` probes `-device intel-iommu,help` for
`dma-translation` and passes `dma-translation=on` on QEMU ≥7; the gate
hardcodes `intel-iommu,intremap=on,caching-mode=on`. On newer QEMU the
gate exercises a different device model than the lane's own evidence
runner (DMA translation silently off while the kernel runs
`iommu-program-confirm`). Moot on this box's QEMU 6.2.

### n-TG-3 (nit) — "manifest-driven" covers member staging, not features

`kernel_features`/`init_features` come from `TCG_SMOKE_*` env defaults
(`blk-conf-profile` etc.), not the manifest's declared `features` —
`manifest/userland.toml` drift in init's feature set won't propagate to
the gate's build. Defaults happen to match today.

### n-TG-4 (nit) — sidecar provenance gap

`BASE: $(git rev-parse HEAD)` records the checked-out commit, not the
tested tree: a dirty worktree or `--skip-build` reusing stale artifacts
produces a sidecar that overclaims what ran. A `git status --porcelain`
line and the effective flags would close it.

### n-TG-5 (nit) — unclaimed mode is unreachable under the current kernel

The claim binds the moment a live thread holds a COM1-intersecting
range — which is precisely what console needs to emit `veridian> `, a
required unclaimed marker. So under this kernel source, unclaimed mode
can only complete on a build where the diversion is absent/broken —
a harmless hedge (it fails closed), but the doc frames it as a live
profile alternative.

### n-TG-6 (nit) — stray `exit 1` paths escape the documented 0/2/3

`set -euo pipefail` exits 1 on unguarded failures (e.g. `mkdir -p`,
`cp`, a non-numeric `--timeout` tripping `$(( ))`) — outside the
documented PASS/BOOT-FAIL/HARNESS-FAIL vocabulary. Rare, cosmetic.

### n-TG-7 (nit) — marker splicing can corrupt a marker line

Observed live: `[loader] Spawning driver domain '` interleaved with
`[CONSOLE] CONSOLE_RDI_MATCH ...` — concurrent prints split a spawn
marker across the wire. `grep -F` line scans cannot see a spliced
marker → a corrupted marker reads as *missing* (fail-closed, so the
risk is flake not false-pass). The ordered-spine claim survives
because each spine marker itself printed intact; nothing in the design
guarantees it.

## Coverage delta (claimed vs unclaimed) — assessed

`veridian> ` + `U3WIRE` + `ps`-ACK genuinely covers: console UART
serving, shell command dispatch, registry lookup (via `pm_open`), pm
door LIST serving — pm-trio transitively (an armed+registered pm door
implies pack mapped → door armed → registered). Not covered in claimed
mode: bootcheck's own verdicts, choreo arm/suppression, and — per
M-TG-1 — vfs/tmpfs serving, all held in the diverted ring. The doc
discloses the bootcheck blind spot; the vfs leg is the undisclosed
one. Post-claim SYS_PRINT `FAIL`/`PANIC` prints (e.g. `[VFS] FAIL`,
`[PM] PANIC`) are likewise invisible under claim — caught only when
the wedge starves a terminal marker, which holds for door-serving
dependencies (pm → `ps`) but not for free-running domains
(bootcheck).

## Pins

`kernel/tests/r01a-host/src/r_rev_tcg_gate.rs` binds both halves:
defect pins assert the *current* broken shapes (refusal-path `vfs:`
emission, one-shot `probes_sent` latch, unconditional `rx_silent=1`,
missing `[EXCEPTION]`/`This is fatal` coverage, no-SIGKILL
`kill_qemu`, unprobed `dma-translation`, provenance-free `BASE:`), so
a corrective must edit them out; sound pins hold the verified
machinery (ACK-gated `ps` marker ordering, emergency-path claim
marker, fail-closed pending→unclaimed evaluation, OPTIONAL unwired
status, exit-code triage). Plus deliverables/bookkeeping.
