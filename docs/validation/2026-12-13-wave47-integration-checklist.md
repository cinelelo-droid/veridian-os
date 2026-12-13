# Wave 47 integration checklist (Lane 9, CI)

Date: 2026-12-13 (updated same day, Lane 9 task 12). Branch:
`orch47/lane9`, HEAD `0682ed9d6`, base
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
| 1 shell | `dd6eff60d` | 6 | cat/ls bounds, space-strip submit, help==dispatch pin, ps/cap honesty |
| 2 VFS | `a8136845d` | 7 | serve-queue test families, test-only (vfs 1430→1437) |
| 3 proc/IPC | `1914e67f6` | 1 | F1 spawn headroom pins + retype watermark rollback on refusal (kernel fix) |
| 4 Linux boot | `23f0c71d8` | 1 | VMX Linux timer-wake parity + blocker inventory; KVM BLOCKED |
| 5 bridge | `c082dafec` | 11 | vb families, tail-fit + composed length validator, §6 ERR mappings (vb 166, shared 222) |
| 6 boot/QEMU | `08bf1ba86` | 2 | TCG fallback in runner, exec bits; boot attempt still pending |
| 7 security | `6d2b17731` | 3 | AI/KB + LLM-worker dedicated roots, grant-rights sweep |
| 8 verify | `5a99b1a3e` | 1 | wave46 F1 claim verification pins (Rust run OOM-blocked) |
| 9 CI | `0682ed9d6` | 11 | accel runner, parity gate, check-all, image pin, anchored-evidence sweep (serial 76, anchored fixtures 49) |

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
  - Lane 4 × Lane 7 × Lane 8: all three touched
    `kernel/tests/r01a-host/src/lib.rs` (module registrations —
    union, keep all).
  - No other file overlaps at this snapshot (verified by
    `git diff --name-only` per lane vs base): Lane 2 is confined to
    `crates/veridian-vfs-core/src/wire_transport.rs`, Lane 5 to
    `shared/src/vb_*.rs` + `vbridge_contract.rs` + its audit doc,
    Lane 3 to `kernel/src/cap/space.rs` + wiring tests, Lane 4 to
    `kernel/src/arch/x86_64/{linux_boot,vmx}.rs` + pins + doc.
    Semantic (non-file) interactions to review: Lane 3 retype
    rollback × Lane 7 new roots (refusal paths now restore
    watermark — Lane 7 fail-closed chains benefit, re-verify pins);
    Lane 7 grant-rights reductions × Lane 1 shell VFS grant
    (badge-0 WRITE/READ unchanged, pinned safe).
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
  4. `fixtures-serial` — expect **76 tests OK** (69 at base; +7
     Lane 9 malformed-log tests, LF-only splitting so exotic line
     separators cannot forge markers). NOTE: Lane 1/7 init
     changes may legitimately move serial literals; any change must
     be explained per-literal, not blanket-flipped.
  5. `abi-freeze` — PASS (53 SYS_* rows, dense 0..50).
  6. `cspace-slots` — PASS. Lane 7 added AI/KB roots at init slots
     87/94 and LLM-worker roots at init slots 3650–3652 (agent-local
     READ copies at 304+worker): confirm the gate covers/pins them
     or record why not.
  7. `inv-sym-parity` — PASS rc=0 (checker 21 passed, blk IDENTICAL
     cases=28). Fresh-host toolchain discovery is fixed (pinned
     channel exported); a failure here is a real regression.
  8. `image-pin` — D1 double-build + `tools/image-sha256.pin` match
     (`e4af856c…`, 8388608 B). No wave47 lane changed D1 inputs, so
     drift = investigate, do not re-pin silently.
- [ ] Anchored-evidence fixtures (not in check-all):
      `bash tools/test-verify-anchored-markers.sh` — expect
      **49/49 ok** (Lane 9: forged single-line `echo` evidence
      refused, anchored/real logs pass, across verify-*, matrix
      and validate_phase* scripts). Any failure = evidence
      integrity regression, blocks boot claims.
- [ ] `tools/check-all.sh --with-self-test` — expect aggregate
      **rc=2 INCOMPLETE**, not PASS and not FAIL: see known red §4.
      Any other result (rc=0 or a discrimination-leg FAIL) is news.

## 2. Cargo host suites and bare-metal builds (heavy, in order)

Run host suites from outside the repo CWD (`.cargo/config.toml`
build-std trap → E0152); the r01a wrapper already does this.
`CARGO_BUILD_JOBS` small on this host (4 CPU, lanes contending).

- [ ] r01a full: `tools/run-r01a-host.sh` — baseline 2342 passed /
      0 failed / 19 ignored + 19 doctests. Expected growth, to be
      derived from the run, not assumed: +22 Lane 5 (vb_decide +11,
      vb_frame_bounds +11, both included into r01a via `#[path]`),
      Lane 1 lineedit/help/ps-cap pins, Lane 7 sec pins (1 per
      task ×3), Lane 8 verify pins (4), Lane 3 spawn/retype pins
      (3), Lane 4 Linux pins (4), Lane 1 cat/ls bound tests if
      r01a-included. One pre-known failure
      until flipped: cat-arm break census 4→5 (§3). Any other
      failure blocks integration.
- [ ] vfs-proto: `cargo test -p veridian-vfs-proto --lib` (scratch/
      neutral CWD method) — expect **1437 passed** (1430 + 7 Lane 2
      serve-queue tests), 0 failed. If Lane 2 lands more, re-derive.
- [ ] shared: full suite expect **222 passed** (vb_decide 166,
      vb_frame_bounds 17); `vb_decide` filter alone 166.
- [ ] init bare-metal: `cargo build -p init --target
      x86_64-unknown-none` from repo root — OWED: Lane 7 production
      diff (AI/KB roots, LLM-worker roots via loader, grant-rights
      mint reductions) and Lane 1 guest changes (cat bound, ps/cap
      literals) have never had an init target build (host load). Record ELF size + sha256;
      wave46 canonical was 413184 B `228c4b88…` — size/hash WILL
      change, that is expected, unexplained extra growth is not.
- [ ] kernel bare-metal: `cargo build -p veridian-kernel --target
      x86_64-unknown-none` — wave47 kernel production diffs exist:
      Lane 3 `cap/space.rs` retype rollback, Lane 4
      `linux_boot.rs`/`vmx.rs` timer-wake, Lane 7 `syscall/mod.rs`
      VirtioDevice policy rights. ELF size/hash WILL change from
      wave46 12520864 B; record new values, unexplained growth is
      not expected. Also build with
      `--features hypervisor-linux-smoke,linux-guest-embedded-payload`
      (Lane 4 checked this config rc=0 on its branch; re-verify
      integrated).
- [ ] llm_agent + libveridian bare-metal builds — OWED: Lane 7
      LLM-worker roots touched `llm_agent/src/main.rs` and
      `libveridian/src/types.rs`; no target build yet.
- [ ] bootloader (only if boot attempt needs it):
      `cargo build -p veridian-bootloader --target
      x86_64-unknown-uefi`.
- [ ] ESP pin (manual, heavy, path/toolchain-bound — deliberately
      not in check-all): stage payloads, then
      `tools/build-esp.sh --check-pin OUTPUT.tar STAGE_DIR [MEMBER...]`.
      Init + llm_agent payloads changed (Lanes 1+7) so ESP pin
      drift is EXPECTED;
      re-pin only from a canonical staged build and record old/new
      digests in the dashboard. NOT VERIFIED for wave47.
- [ ] D1 pin is covered by check-all `image-pin` (§1.8); standalone:
      `tools/build-image.sh --check-pin`.

## 3. Known census flips (integrator-owned, do not skip)

- [ ] vb_decide 155→166: `lane8_wave35_pins.rs:704`,
      `lane8_wave38_pins.rs:149`, `lane8_wave39_pins.rs:136`
      (message wave47 +11); derivations `155 - 31 == 124` →
      `166 - 42 == 124` at `lane8_wave35_pins.rs:712`,
      `lane8_wave39_pins.rs:137` (full audit:
      `docs/validation/2026-12-13-lane5-wave47-census-audit.md`
      on `orch47/lane5`). vb_frame_bounds 6→17 and shared 222 have
      no census pin — dashboard records them fresh.
- [ ] vfs-core 1430→1437 (Lane 2, +7 serve-queue tests).
- [ ] Cat-arm break census 4→5
      (`lane8_wave44_sec_strand_paths_cat_breaks_pin`) — Lane 1
      bound-exit break. This is the one known r01a red pre-flip.
- [ ] Zero-root census (Lane 7 task 1): cspace-zero sites in
      `init/src/main.rs` 10→8, both-roots-zero 8→6, distinct zero
      TCBs 7→5 (all remaining are short-lived validation threads).
      Lane 7 already flipped `lane8_wave46_sec_pins.rs` +
      `spawn_validation_tests.rs` on its branch — verify no other
      pin still states 10/7. Note stale pre-F1 headers in
      `lane8_wave46_sec_pins.rs`/`lib.rs` flagged by Lane 8.
- [ ] LLM-worker roots (Lane 7 task 2): the only long-lived
      zero-cspace configure outside init (3 LLM workers inheriting
      llm_agent root) is gone — dedicated radix-6 roots, init slots
      3650–3652, worker locals 1=start READ / 2=done WRITE, agent
      holds READ copies at 304+worker. No known long-lived
      root-inheriting configures remain; pin is on Lane 7 branch.
- [ ] Grant-rights census (Lane 7 task 3): agent scratch frame
      mint `0xFFFF_FFFF` → `RW|GRANT|REVOKE`; echo registry cap
      `WRITE|GRANT` → WRITE (mints `WRITE|GRANT` in
      `init/src/main.rs` 2→1); VirtioDevice broker policy
      `RW+GRANT+REVOKE` → RW. Load-bearing GRANT kept and pinned:
      echo send-only slot 3, agent self-endpoint `RW|GRANT`
      (registry redistribution; lookup clients inherit — documented
      residual until registry can mint attenuated copies).
- [ ] Serial census 69→76 and anchored-evidence fixtures 49
      (Lane 9): dashboard/checklist values only, no pin files;
      serial grant literals unchanged.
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
- Lane 3 delivered: F1 spawn worst-case untyped delta 4223 B
  (~0.1% of 4 MiB bootstrap untyped); retype-refusal leak fixed.
  F1 runtime legs at the actual boot instant remain
  guest-unobserved until Lane 6 boot.
- Lane 4 delivered: VMX timer-wake parity; Linux to `/init` still
  NOT VERIFIED — KVM BLOCKED (`/dev/kvm` absent, TCG exposes no
  VMX/SVM to guest). Next blockers in
  `docs/linux-boot-blockers-wave47.md` (Lane 4 branch): SVM PIC
  heuristic port, unknown exits/MSRs on first KVM run, 100k exit
  budget, no periodic timer, 1 vCPU/128 MiB/no virtio guest.
- Lane 8 Rust pins never executed (OOM under 9-lane contention);
  wave46 claims confirmed statically, r01a 2342 not re-confirmed
  by execution — integrated r01a run (§2) is the proof.
- Init/KB/AI/LLM-worker runtime legs (root retype/copy headroom
  incl. 3 extra radix-6 cnodes, console-signal copy, worker
  wait/signal via locals, echo registration with WRITE-only
  registry cap, scratch-frame delegation with reduced rights,
  virtio probe with RW device cap, cat bound in guest) are
  code-proven only until a boot observes them.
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
