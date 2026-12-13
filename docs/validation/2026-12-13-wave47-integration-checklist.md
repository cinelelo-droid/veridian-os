# Wave 47 integration checklist (Lane 9, CI)

Date: 2026-12-13. Branch: `orch47/lane9`, HEAD `3485b6e35`, base
`solo-integration` `b7e0cbf0c` (wave46 tip: F1 landed, r01a 2342,
vfs-core 1430, shared vb_decide 155; TESTED only, nothing BOOTED).
This is a checklist for the integrator, not a gate result: **no gate
below has been run on an integrated wave47 tip yet** — every item is
unchecked until executed there. Lane deliveries cited are lane-branch
evidence only.

Snapshot of lane tips when this was written (lanes still working —
re-check every tip before merging; do not merge from this table):

| Lane | Tip | Commits over base | State |
|---|---|---|---|
| 1 shell | `c05fc4c0c` | 3 | cat/ls bounds, leading-space strip |
| 2 VFS | `2d51e1d96` | 4 | serve-queue test families, test-only |
| 3 proc/IPC | `b7e0cbf0c` | 0 | no commit yet — NOT VERIFIED |
| 4 Linux boot | `b7e0cbf0c` | 0 | no commit yet — NOT VERIFIED |
| 5 bridge | `1054f1333` | 7 | vb families + tail-fit validator + docs |
| 6 boot/QEMU | `08bf1ba86` | 2 | TCG fallback in runner, exec bits |
| 7 security | `5041e0574` | 1 | AI daemon + KB driver dedicated cspace roots |
| 8 verify | `5a99b1a3e` | 1 | wave46 F1 claim verification pins |
| 9 CI | `3485b6e35` | 5 | accel runner, parity gate, check-all, image pin |

## 0. Merge order and conflict watch

- [ ] Re-pin each lane tip; review every diff before merging
      (lanes never merge their own work; nothing to the default
      branch without Leo's explicit authorization).
- [ ] Known overlaps to resolve deliberately, not by blind union:
  - Lane 6 × Lane 9: both touched `tools/run-r02bi3ar2-kvm.sh`,
    `tools/first_boot_harness.sh`, `tools/test_first_boot_harness.sh`
    (Lane 9 also `tools/phase2_boot_run.sh`, `tools/s10_matrix.sh`).
    Two independent TCG-fallback implementations — keep ONE accel
    semantics (`--accel auto|kvm|tcg`, tcg → `-cpu max`, explicit
    kvm fail-closed, truthful sidecar `accel=`/`cpu=`) and make the
    fixtures pin the merged shape.
  - Lane 1 × Lane 7: both touched `init/src/main.rs` (cat bound vs
    AI/KB cspace roots). Preserve census-pinned strings/shapes.
  - Lane 7 × Lane 8: both touched `kernel/tests/r01a-host/src/lib.rs`
    (module registrations — union, keep both).
- [ ] Apply integrator census flips (§3) in the same integration
      commit series, then run gates (§1–§2) on the integrated tip.

## 1. Lightweight gate matrix (fast sweep, no guest)

- [ ] `tools/check-all.sh` — 8 gates in sequence, aggregate exit
      0 PASS / 1 FAIL / 2 INCOMPLETE-or-usage; logs in
      `target/gate-check-all/<gate>.log`:
  1. `fixtures-first-boot` — expect **66 passed** (62 at base; +4
     accel fixtures). Re-derive after Lane 6×9 merge.
  2. `fixtures-s10` — expect 29 passed.
  3. `fixtures-phase4-esp` — expect pass=76 fail=0.
  4. `fixtures-serial` — expect 76 tests OK. NOTE: Lane 1/7 init
     changes may legitimately move serial literals; any change must
     be explained per-literal, not blanket-flipped.
  5. `abi-freeze` — PASS (53 SYS_* rows, dense 0..50).
  6. `cspace-slots` — PASS. Lane 7 added roots at slots 87/94:
     confirm the gate covers/pins them or record why not.
  7. `inv-sym-parity` — PASS rc=0 (checker 21 passed, blk IDENTICAL
     cases=28). Fresh-host toolchain discovery is fixed (pinned
     channel exported); a failure here is a real regression.
  8. `image-pin` — D1 double-build + `tools/image-sha256.pin` match
     (`e4af856c…`, 8388608 B). No wave47 lane changed D1 inputs, so
     drift = investigate, do not re-pin silently.
- [ ] `tools/check-all.sh --with-self-test` — expect aggregate
      **rc=2 INCOMPLETE**, not PASS and not FAIL: see known red §4.
      Any other result (rc=0 or a discrimination-leg FAIL) is news.

## 2. Cargo host suites and bare-metal builds (heavy, in order)

Run host suites from outside the repo CWD (`.cargo/config.toml`
build-std trap → E0152); the r01a wrapper already does this.
`CARGO_BUILD_JOBS` small on this host (4 CPU, lanes contending).

- [ ] r01a full: `tools/run-r01a-host.sh` — baseline 2342 passed /
      0 failed / 19 ignored + 19 doctests. Expected growth, to be
      derived from the run, not assumed: +14 Lane 5 (vb_decide +5,
      vb_frame_bounds +9, both included into r01a), +2 Lane 1
      lineedit, +2 Lane 7 sec pins, Lane 8 verify pins, Lane 1
      cat/ls bound tests if r01a-included. One pre-known failure
      until flipped: cat-arm break census 4→5 (§3). Any other
      failure blocks integration.
- [ ] vfs-proto: `cargo test -p veridian-vfs-proto --lib` (scratch/
      neutral CWD method) — expect **1434 passed** (1430 + 4 Lane 2),
      0 failed. If Lane 2 lands more, re-derive.
- [ ] shared: full suite expect **214 passed** (vb_decide 160,
      vb_frame_bounds 15); `vb_decide` filter alone 160.
- [ ] init bare-metal: `cargo build -p init --target
      x86_64-unknown-none` from repo root — OWED: Lane 7 production
      diff (AI/KB roots) and Lane 1 guest cat bound have never had
      an init target build (host load). Record ELF size + sha256;
      wave46 canonical was 413184 B `228c4b88…` — size/hash WILL
      change, that is expected, unexplained extra growth is not.
- [ ] kernel bare-metal: `cargo build -p veridian-kernel --target
      x86_64-unknown-none` — no wave47 kernel production diff known;
      expect ELF 12520864 B unchanged. Any change = find the lane
      that caused it before proceeding.
- [ ] bootloader (only if boot attempt needs it):
      `cargo build -p veridian-bootloader --target
      x86_64-unknown-uefi`.
- [ ] ESP pin (manual, heavy, path/toolchain-bound — deliberately
      not in check-all): stage payloads, then
      `tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR [MEMBER...]`.
      Init payload changed (Lanes 1+7) so ESP pin drift is EXPECTED;
      re-pin only from a canonical staged build and record old/new
      digests in the dashboard. NOT VERIFIED for wave47.
- [ ] D1 pin is covered by check-all `image-pin` (§1.8); standalone:
      `tools/build-image.sh --check-pin`.

## 3. Known census flips (integrator-owned, do not skip)

- [ ] vb_decide 155→160: `lane8_wave35_pins.rs:704`,
      `lane8_wave38_pins.rs:149`, `lane8_wave39_pins.rs:136`;
      derivations `155 - 31 == 124` → `160 - 36 == 124` at
      `lane8_wave35_pins.rs:712`, `lane8_wave39_pins.rs:137`
      (full audit: `docs/validation/2026-12-13-lane5-wave47-census-audit.md`
      on `orch47/lane5`). vb_frame_bounds 6→15 and shared 214 have
      no census pin — dashboard records them fresh.
- [ ] vfs-core 1430→1434 (Lane 2, +4 serve-queue tests).
- [ ] Cat-arm break census 4→5
      (`lane8_wave44_sec_strand_paths_cat_breaks_pin`) — Lane 1
      bound-exit break. This is the one known r01a red pre-flip.
- [ ] Zero-root census (Lane 7): cspace-zero sites 10→8, both-roots
      -zero 8→6, distinct zero TCBs 7→5. Lane 7 already flipped
      `lane8_wave46_sec_pins.rs` + `spawn_validation_tests.rs` on its
      branch — verify no other pin still states 10/7.
- [ ] first-boot fixtures 62→66 (Lane 9 accel fixtures; re-derive
      after Lane 6×9 runner merge).
- [ ] r01a total: record measured total + per-lane delta accounting
      (§2); do not pin a total nobody measured.
- [ ] Dashboard wave47 entry in `docs/orchestration-2026-12-09.md`
      in wave46 format: per-lane outcomes, integrator flips,
      architect-verified gates with exact counts, ELF sizes/hashes,
      D1/ESP pin state, and status line distinguishing
      IMPLEMENTED / BUILT / TESTED / BOOTED / INTERACTIVELY
      VALIDATED. Historical wave46 numbers stay untouched.

## 4. Known reds and accepted incompleteness

- `inv-sym-parity --self-test` rc=2 `MISSING-NEGATIVE-CONTROL` ×2:
  `conformance/assist/expected/model.txt` and
  `model-mutant-sticky-pull.txt` absent — the whole
  `conformance/assist` crate is not on this lineage, so the tables
  cannot be regenerated here and must not be fabricated. Landing
  order for the assist lane is documented in
  `conformance/parity/pairs-negative.txt`. Discrimination legs
  (divergent → exit 1, different suite → exit 2) PASS. This red is
  pre-existing, labelled, and does not block wave47 integration;
  it must be reported as INCOMPLETE, never folded into PASS.
- Lanes 3 and 4 had no commits at snapshot: F1 runtime legs and
  Linux-boot blockers remain as wave46 left them (code-proven,
  guest-unobserved; Linux to `/init` NOT VERIFIED, KVM absent).
- Init/KB/AI runtime legs (root retype/copy headroom, console-signal
  copy, cat bound in guest) are code-proven only until a boot
  observes them.
- Fixture flakes under extreme parallel load were observed twice
  (first-boot/s10/phase4-esp timeouts, immediate re-runs green).
  A red fixture on a saturated host gets ONE immediate re-run
  before being treated as a regression; record both runs.

## 5. First real boot attempt (TCG; Lane 6 owns execution)

QEMU + OVMF are installed on this host; `/dev/kvm` absent, so TCG
only. Nothing on solo-integration has ever BOOTED — treat any
serial output as first evidence, capture it verbatim.

- [ ] Preconditions: §1–§2 green on integrated tip; init/kernel/
      bootloader built; ESP staged; `which qemu-system-x86_64` and
      `/usr/share/OVMF/OVMF_CODE_4M.fd` present.
- [ ] Dry-run first:
      `tools/first_boot_harness.sh --dry-run --accel tcg`
      — verify backend/accel/command/profile lines say tcg/`-cpu max`,
      never kvm/host.
- [ ] Explicit-kvm negative control (optional, cheap):
      `--accel kvm` must fail closed `HostKvmUnavailable`, rc=1.
- [ ] Real attempt:
      `tools/first_boot_harness.sh --accel tcg --run-id wave47-boot01 --out <DIR>`
      (90s timeout, q35, 256M, smp 1). Preserve `<DIR>` sidecar +
      serial log unedited; record exit code (124 = timeout-idle is
      a result, not a pass).
- [ ] Judge by serial evidence only: bootloader → kernel → init →
      shell markers, in order, quoted from the log. Partial progress
      names the first missing marker as the blocker. Do not claim
      BOOTED without guest serial, nor INTERACTIVELY VALIDATED
      without observed shell input/output.
- [ ] Whatever the outcome, feed the serial log to the serial-marker
      fixtures and record the attempt (command, accel, exit, first
      missing marker or success markers) in the dashboard.

Status at writing: wave47 lane work is TESTED at most on lane
branches; integrated-tip gates, bare-metal builds, ESP re-pin and
the TCG boot are all NOT VERIFIED until the boxes above are run.
