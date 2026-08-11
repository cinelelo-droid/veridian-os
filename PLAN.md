# WS4 — INTEGRATION AND BOOT GATE (VeridianOS Phase 1) — PLAN

**STATUS: PLAN ONLY — no implementation in this document.**

- Role: planner step of the mandatory workflow (planner → step-by-step execution, one commit per step → reviewer agent with `ultrathink` → `.claude/APPROVED`).
- Planner: architect agent (ultrathink), 2026-08-11.
- Worktree: `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration` (branch `phase1-integration`).
- Main repo (DO NOT TOUCH its working tree except the single directed quarantine action in Step 1): `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os` (`MASTER_MAIN` below).

---

## 0. Mission and scope

Integrate the WS1 provenance-resolved font asset into the sealed I3B head, then gate
Phase 1 on a 23-run KVM boot matrix (smp=1 ×3 sanity, smp=2 ×10, smp=4 ×10) in the
**modern profile** (`--features r02b-i3ar2-linearizable` = R2 linearizable path, which
carries I.3B's `boot_aps`/`ap_start_64_rust` changes — I.3B is not a separate cargo
feature). If any modern-profile run fails at `PerCpuInitialized`, open the WS5
contingency (fix `P1-DEADLINE-RACE`) without timeout tuning and without environment
shopping. Only after 3/3 + 10/10 + 10/10 clean: seal the integration HEAD, commit raw
logs + SHA-256 manifest + result tables, record the full hash chain, and request the
PHASE 1 CLOSURE REVIEW.

Success criterion per run (directive Step 3.3): **no `PerCpuInitialized` timeout; machine-parseable Online trace.** Exit 124 is the EXPECTED terminal status (90 s idle-boot timeout of a booted monolithic kernel) and is NOT a failure.

---

## 1. Verified preconditions (planner re-verified all of these on 2026-08-11)

| Item | Value | Status |
| --- | --- | --- |
| Sealed I3B_HEAD (`refs/seals/r02b-i3b-head` == branch `r02b-i3b-logical-topology` tip) | `4d69764b517be78eac1305c93c4fa8737abf8f5a` | ✓ verified |
| Sealed R2 evidence ref (`refs/seals/r02b-i3ar2-evidence`) | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` | ✓ verified |
| Merge target (directive names this exact commit, NOT the ws1 branch tip) | `8e96d70965fce7d410e2374197d2fafe3a9fec34` ("build: resolve font8x16.raw provenance (WS1 Option B deterministic generator)") | ✓ exists |
| ws1 branch tip (NOT to be merged; adds only WS1.md + clean-checkout-proof.txt) | `43a52752e6b47f8d7a4a9021904312f9874f2bcc` | ✓ verified |
| WS2 triage commit (branch `r02b-i3ar2-linearizable` tip) | `4012f127f63cf0aad95e8c4c58bcb26426a676de` | ✓ exists |
| Master HEAD (dirty, 22 uncommitted entries — leave untouched) | `c63927e9c89fafd6459b513454129693ce4eff02` | ✓ verified |
| Merge base of 4d69764 and 8e96d70 | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` (both descend; 8e96d70 is NOT an ancestor of 4d69764 → true two-parent merge) | ✓ verified |
| Merge dry run | `git merge-tree --write-tree 4d69764… 8e96d70…` → tree `79cd4e5322cb2a02d1c6cab471027b4c0da91be4`, exit 0, **zero conflicts** | ✓ verified |
| ws1 8e96d70 file scope | `.gitignore`, `kernel/logs/font-asset/MANIFEST.sha256`, `kernel/src/font8x16.PROVENANCE.md`, `kernel/src/font8x16.raw` (1520 B), `tools/gen-font8x16.py` — exactly the 5 conflict-policy file classes | ✓ verified |
| Regenerated font SHA-256 | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` | ✓ verified (`git cat-file -p 8e96d70:kernel/src/font8x16.raw \| sha256sum`) |
| Generator script SHA-256 | `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673` | ✓ verified |
| SeaBIOS revision (cited upstream, `coreboot/seabios vgasrc/vgafonts.c`) | `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` | ✓ verified (PROVENANCE.md §2) |
| Old opaque font SHA-256 (untracked+ignored in MAIN working tree) | `cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50` | ✓ verified present at `MAIN/kernel/src/font8x16.raw` |
| Hard build dependency | `include_bytes!("font8x16.raw")` in `kernel/src/framebuffer.rs` (`FONT_DATA` static) | ✓ verified |
| Runner | `tools/run-r02bi3ar2-kvm.sh` present at 4d69764 (flags: `--features --smp --repeat --timeout --memory --log --esp --run-root --skip-build --release`; with `--run-root` it creates `logs/ esp/ ovmf/ disks/` and sets `CARGO_TARGET_DIR=$run_root/target`; writes `.cmd.txt` sidecar with timestamp/features/smp/timeout_s/repeat/backend/host/cpu_model/load_avg/command + per-iter exit/timeout/log_sha256) | ✓ verified |
| Verifier | `tools/verify-r02bi3ar2-log.sh --log L --mode Success --expect-aps N --expect-mask 0xH` (whole-token anchored final mask, per-AP ordered quadruple won→commit→mask→honored, exact AP count/mask, calibration, HPET-restore-before-INIT, per-AP epoch, forbids `#PF #UD KERNEL PANIC panic at`) | ✓ verified |
| smp=1 semantics | External **BspOnly** classification: `[R02BI3AF0] BSP-only before INIT` present; zero AP/terminal/panic markers (per step13-boot-matrix.md convention) | ✓ verified |
| Canonical environment (from sealed production sidecar `kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt` + live probe) | QEMU 10.2.1 (Debian 1:10.2.1+ds-1ubuntu3.1); `-accel kvm -cpu host,migratable=off -machine q35 -m 256M -smp N -serial stdio -no-reboot -no-shutdown -drive format=raw,file=fat:rw:<esp> -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=<fresh writable OVMF_VARS copy> -display none`; `timeout --foreground 90s`; exit 124 expected; backend=WSL2-KVM; host kernel 6.18.33.2-microsoft-standard-WSL2; AMD Ryzen 5 7500F; /dev/kvm + svm | ✓ live-verified identical NOW |
| OVMF hashes (frozen) | `OVMF_CODE_4M.fd` = `a5708766c49ee39db0f4e7e53d73376e2dbc0d45bf12501c0977c48412bf8902`; `OVMF_VARS_4M.fd` = `5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e` | ✓ measured |
| WS2 race signature (pre-R2 profile; reference for WS5 trigger) | `[R02BI3A] bootstrap timeout classified clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=PerCpuInitialized elapsed_us=250000 deadline_us=250000` + `[SMP] ERROR: Timeout booting AP Core N! Diagnostic flag: 5` + `post-INIT deadline timeout is terminal; slot quarantined` + `WrongState` (from `kernel/logs/r02bi3ar2/ws2/CLASSIFICATION.md` at 4012f12) | ✓ verified |
| REVIEW.md §6 D4 (at 552c5e7) | Line ~197: "Plan Step 5's literal 'real two-threaded races for scenarios 1, 2, 5' were not implemented as such… covered by scripted single-threaded interleavings"; recommendation 5 (line ~247): "Consider adding the scenario-1/2/5 threaded races (D4) if the formal close-out matrix reopens host concurrency evidence." | ✓ verified |
| Build toolchain | repo `rust-toolchain.toml` = nightly (cargo 1.99.0-nightly / rustc 1.99.0-nightly installed); repo `.cargo/config.toml` sets build-std `["core","alloc","compiler_builtins"]` + `compiler-builtins-mem` for `x86_64-unknown-none` → ALWAYS use a dedicated `CARGO_TARGET_DIR`; `llvm-objcopy` present in rustup sysroot | ✓ verified |
| Disk | 155 GB free on `/mnt/c` | ✓ sufficient |

---

## 2. Scaffolding (already performed by the planner — branch + worktree + record archiving ONLY, no code/content changes)

1. Worktree created: `git -C MAIN worktree add -b phase1-integration /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration 4d69764b517be78eac1305c93c4fa8737abf8f5a`.
   Verified: `HEAD == 4d69764b517be78eac1305c93c4fa8737abf8f5a`, branch `phase1-integration`, `git status --porcelain` initially empty; sealed refs untouched by this operation.
2. I3B root records archived via content-preserving `git mv` renames (staged, NOT yet committed — executor commits them in C0):
   - `PLAN.md` → `PLAN-I3B.md` (content sha256 `5d4f9ca50083b6da8ce6be86c995bf0cd6e088ed3db3c56816015566c361c8e4` — identical before/after)
   - `REVIEW.md` → `REVIEW-I3B.md` (content sha256 `9f1b6a3a130712a0728dc93e650448c1bddeae0528b284e704889b5963b3a3b6` — identical before/after)
   - `.claude/APPROVED` → `.claude/APPROVED-I3B` (stale I3B approval must not masquerade as WS4 approval; the WS4 reviewer issues a fresh `.claude/APPROVED`)
3. This PLAN.md written at the worktree root (untracked). Executor state at handover: 3 staged renames + untracked `PLAN.md`. Nothing else changed.

If the worktree already existed (it did not at plan time), the executor must verify HEAD == 4d69764…, branch `phase1-integration`, and the staged-renames state before proceeding; reuse, do not recreate.

---

## 3. Commit map (execution overview — one commit per sub-step, steps never interleaved)

| Commit | Directive step | Contents |
| --- | --- | --- |
| C0 | pre-step scaffolding record | Staged I3B record renames + this `PLAN.md` + `kernel/logs/ws4/baseline/SEALS-PRE.txt` |
| C1 | Step 1 (merge) | `git merge --no-ff` of `8e96d70965fce7d410e2374197d2fafe3a9fec34` (the single integration merge commit) |
| C2 | Step 1 (verification) | `kernel/logs/ws4/step1/` evidence + `kernel/logs/ws4/quarantine/QUARANTINE-RECORD.md` + `.gitignore` ws4-evidence exception |
| C3 | Step 2 | `kernel/logs/ws4/CANONICAL-ENV.md` + `kernel/logs/ws4/env/env-probe.txt` |
| C4 | Step 3 (smp=1 cell) | `kernel/logs/ws4/matrix/smp1/` (3 runs: logs, cmd sidecars, classifications) |
| C5 | Step 3 (smp=2 cell) | `kernel/logs/ws4/matrix/smp2/` (10 runs: logs, cmd sidecars, verifier outputs) |
| C6 | Step 3 (smp=4 cell) | `kernel/logs/ws4/matrix/smp4/` (10 runs: logs, cmd sidecars, verifier outputs) |
| C7 | Step 5 (final seal) | `kernel/logs/ws4/RESULTS.md` + `kernel/logs/ws4/FINAL-SEAL.md` + `kernel/logs/ws4/MANIFEST.sha256` + closure review request |

Step 4 (WS5) is conditional; if triggered, the matrix HALTS, WS5 commits live on a separate branch/worktree, and after the fix is merged back into `phase1-integration` the ENTIRE Step 3 matrix restarts from run 01 of every cell.

Environment constants for all commands:

```bash
MAIN=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os
WT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration
RUNROOT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/ws4-runroot      # outside the git worktree; build/ESP/OVMF staging only, never committed
CLEANTGT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/ws4-cleanbuild-target
QDIR=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-quarantine
SEAL_I3B=4d69764b517be78eac1305c93c4fa8737abf8f5a
SEAL_R2E=552c5e7dcd6f4e88de99d3313360ad5a4e56df1f
MERGE_TARGET=8e96d70965fce7d410e2374197d2fafe3a9fec34
FEATURES=r02b-i3ar2-linearizable
```

---

## 4. STEP 0 — scaffolding record (commit C0)

```bash
cd "$WT"
git status --short   # expected EXACTLY:
#  R  .claude/APPROVED -> .claude/APPROVED-I3B
#  R  PLAN.md -> PLAN-I3B.md
#  R  REVIEW.md -> REVIEW-I3B.md
#  ?? PLAN.md

mkdir -p kernel/logs/ws4/baseline
{
  echo "# WS4 baseline seal state — planner-verified $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "worktree=$WT"
  echo "branch=$(git branch --show-current)"
  echo "HEAD=$(git rev-parse HEAD)  # required: $SEAL_I3B"
  echo "refs/seals/r02b-i3b-head=$(git rev-parse refs/seals/r02b-i3b-head)"
  echo "refs/seals/r02b-i3ar2-evidence=$(git rev-parse refs/seals/r02b-i3ar2-evidence)"
  echo "master=$MAIN HEAD=$(git -C "$MAIN" rev-parse master)"
  echo "merge-target=$MERGE_TARGET"
  echo "merge-tree-dry-run=79cd4e5322cb2a02d1c6cab471027b4c0da91be4 exit=0 conflicts=none"
} > kernel/logs/ws4/baseline/SEALS-PRE.txt

git add PLAN.md kernel/logs/ws4/baseline/SEALS-PRE.txt
git commit -m "ws4 step 0: integration scaffolding record — archive I3B PLAN/REVIEW/APPROVED as *-I3B (content hashes verified identical), add WS4 PLAN.md and baseline seal state"
```

Verification checklist (all must hold before proceeding):
- [ ] `git show --stat HEAD` lists exactly: the 3 renames, `PLAN.md`, `kernel/logs/ws4/baseline/SEALS-PRE.txt`.
- [ ] `git rev-parse HEAD^` == `4d69764b517be78eac1305c93c4fa8737abf8f5a`.
- [ ] `git status --porcelain` empty.
- [ ] `sha256sum PLAN-I3B.md REVIEW-I3B.md` match the archived hashes in §2.

---

## 5. STEP 1 — integration branch (directive Step 1)

### 5.1 Pre-merge re-verification

```bash
cd "$WT"
mkdir -p kernel/logs/ws4/step1 kernel/logs/ws4/quarantine
[ -z "$(git status --porcelain)" ] || { echo "ABORT: dirty tree"; exit 1; }
git rev-parse refs/seals/r02b-i3b-head refs/seals/r02b-i3ar2-evidence | tee kernel/logs/ws4/step1/seals-pre-merge.txt
# must print EXACTLY $SEAL_I3B then $SEAL_R2E
```

### 5.2 The merge (commit C1)

```bash
git merge --no-ff --no-commit "$MERGE_TARGET"
```

**Conflict policy (directive 1.2):** if conflicts appear, they may ONLY be resolved in:
`kernel/src/font8x16.raw`, `tools/gen-font8x16.py`, `kernel/src/font8x16.PROVENANCE.md`, `.gitignore`, `kernel/logs/font-asset/MANIFEST.sha256`.
Any conflict in any other path ⇒ `git merge --abort`, preserve `kernel/logs/ws4/step1/merge-abort.txt` with the conflict list, and escalate (do NOT improvise). The planner's `git merge-tree` dry run predicts zero conflicts.

```bash
git diff --cached --name-only | sort | tee kernel/logs/ws4/step1/merge-file-scope.txt
# expected EXACTLY (5 lines):
#   .gitignore
#   kernel/logs/font-asset/MANIFEST.sha256
#   kernel/src/font8x16.PROVENANCE.md
#   kernel/src/font8x16.raw
#   tools/gen-font8x16.py
git commit -m "ws4 step 1: integrate WS1 provenance-resolved font asset — merge 8e96d70965fce7d410e2374197d2fafe3a9fec34 (ws1-font-asset; branch tip 43a5275 intentionally NOT merged) into phase1-integration @ 4d69764 (sealed I3B_HEAD, merge-base 552c5e7). Scope: .gitignore, font8x16.raw sha256 5b28d741..., gen-font8x16.py, PROVENANCE, MANIFEST.sha256. Upstream: SeaBIOS vgasrc/vgafonts.c @ 81ec9ec0bcf45df11fb7f98339ec9036b546fca0. Opaque asset cef40873... quarantined in C2."
```

### 5.3 Verification (commit C2)

```bash
# (a) porcelain empty after merge
git status --porcelain | tee kernel/logs/ws4/step1/porcelain-post-merge.txt   # must be 0 bytes

# (b) merged asset byte-identity
sha256sum kernel/src/font8x16.raw tools/gen-font8x16.py | tee kernel/logs/ws4/step1/merged-font-hashes.txt
# required: 5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f  kernel/src/font8x16.raw
#           af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673  tools/gen-font8x16.py
python3 tools/gen-font8x16.py --verify 2>&1 | tee kernel/logs/ws4/step1/gen-verify.txt   # generator's own byte-identity proof

# (c) clean-checkout build, EXIT 0 (dedicated target dir; never the shared/global one)
CARGO_TARGET_DIR="$CLEANTGT" cargo build -p veridian-kernel --target x86_64-unknown-none \
  --features "$FEATURES" > kernel/logs/ws4/step1/clean-build.log 2>&1; CB=$?
echo "CLEAN_BUILD_EXIT=$CB" | tee -a kernel/logs/ws4/step1/clean-build.log
[ "$CB" -eq 0 ] || { echo "ABORT: clean-checkout build failed"; exit 1; }

# (d) sealed refs byte-identical after merge
git rev-parse refs/seals/r02b-i3b-head refs/seals/r02b-i3ar2-evidence | tee kernel/logs/ws4/step1/seals-post-merge.txt
diff kernel/logs/ws4/step1/seals-pre-merge.txt kernel/logs/ws4/step1/seals-post-merge.txt

# (e) opaque font quarantine (the ONLY permitted touch of the MAIN working tree)
mkdir -p "$QDIR"
sha256sum "$MAIN/kernel/src/font8x16.raw"
# MUST equal cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50, else ABORT
mv "$MAIN/kernel/src/font8x16.raw" "$QDIR/font8x16.raw.cef40873"
sha256sum "$QDIR/font8x16.raw.cef40873"   # must be unchanged by the move
git -C "$MAIN" status --porcelain | wc -l   # must STILL be 22 (the file was untracked+ignored → no porcelain delta)
```

Write `$QDIR/QUARANTINE-RECORD.md` and copy it to `kernel/logs/ws4/quarantine/QUARANTINE-RECORD.md`, containing at minimum: original path; sha256 `cef40873…`; quarantine destination path; destination sha256; UTC date; reason (directive Step 1.3 — opaque, provenance-unverifiable asset superseded by committed `5b28d741…`); pointer to `kernel/logs/font-asset/MANIFEST.sha256` traceability line and `kernel/src/font8x16.PROVENANCE.md`. The quarantined binary itself stays OUTSIDE the repo (never committed).

```bash
# (f) ws4 evidence exception in .gitignore (mirrors the existing r02bi3ar2 precedent; needed to commit raw serial logs)
printf '\n# WS4 integration evidence logs are tracked (classification evidence).\n!kernel/logs/ws4/**/*.log\n' >> .gitignore

git add .gitignore kernel/logs/ws4/step1 kernel/logs/ws4/quarantine
git commit -m "ws4 step 1 verification: porcelain empty post-merge; clean-checkout kernel build EXIT 0 (dedicated CARGO_TARGET_DIR); merged asset hashes + generator --verify; sealed refs byte-identical; opaque font cef40873... quarantined to veridian-os-quarantine/ with record; ws4 evidence gitignore exception"
```

Step 1 checklist:
- [ ] C1 is a two-parent merge commit; parent1 == C0, parent2 == `8e96d70965fce7d410e2374197d2fafe3a9fec34`.
- [ ] File scope of the merge == the 5 permitted files.
- [ ] porcelain empty; clean build EXIT 0; seals identical pre/post; quarantine record committed; MAIN tree porcelain count unchanged.

---

## 6. STEP 2 — canonical gate environment (directive Step 2, commit C3)

The canonical validation environment is FROZEN. It matches the production validation profile used by prior production evidence (sealed sidecar `kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt`). **Environment shopping is forbidden**: running the gate on TCG, `qemu64`, any `-cpu` other than `host,migratable=off`, any other machine type, or altered timeout/features merely to pass is a shortcut and will be rejected.

Commit `kernel/logs/ws4/CANONICAL-ENV.md` with EXACTLY this frozen record (id `WS4-CANON-1`):

```
ENV_ID            WS4-CANON-1
qemu_version      QEMU emulator version 10.2.1 (Debian 1:10.2.1+ds-1ubuntu3.1)
accelerator       KVM: -accel kvm; /dev/kvm present; svm flag present
machine           q35 (-machine q35)
cpu_model_qemu    -cpu host,migratable=off   (migratable=off unmasks invariant TSC — REQUIRED; dropping it changes the timing profile and is forbidden)
cpu_model_host    AMD Ryzen 5 7500F 6-Core Processor (12 threads)
memory            -m 256M
smp               per cell: 1 / 2 / 4
serial            -serial stdio
boot_flags        -no-reboot -no-shutdown -display none
disk              -drive format=raw,file=fat:rw:<runroot esp dir>
firmware          OVMF 4M pflash:
                    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd
                    -drive if=pflash,format=raw,file=<fresh per-run copy of /usr/share/OVMF/OVMF_VARS_4M.fd>
                  OVMF_CODE_4M.fd sha256 a5708766c49ee39db0f4e7e53d73376e2dbc0d45bf12501c0977c48412bf8902
                  OVMF_VARS_4M.fd sha256 5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e
timeout           90 s via `timeout --foreground 90s`; exit 124 = EXPECTED idle-boot terminal of a booted monolithic kernel (NOT a failure)
feature_profile   r02b-i3ar2-linearizable  (modern: R2 + I.3B enabled — I.3B lives in the R2 code path, no separate feature flag)
runner            tools/run-r02bi3ar2-kvm.sh (defaults; --run-root for dedicated CARGO_TARGET_DIR/esp/ovmf)
backend           WSL2-KVM
host_kernel       Linux Computador 6.18.33.2-microsoft-standard-WSL2 #1 SMP PREEMPT_DYNAMIC Thu Jun 18 21:54:43 UTC 2026 x86_64 GNU/Linux
forbidden         -accel tcg; -cpu qemu64/max/any non-host; dropping migratable=off; other machine types; timeout tuning; feature-profile substitution; any change made to obtain a pass
```

Then capture a live probe and diff it against the frozen values:

```bash
mkdir -p kernel/logs/ws4/env
{
  qemu-system-x86_64 --version | head -1
  uname -a
  lscpu | sed -n 's/^Model name:[[:space:]]*//p'
  grep -m1 -Ewo 'svm' /proc/cpuinfo && echo 'svm present'
  ls -l /dev/kvm
  sha256sum /usr/share/OVMF/OVMF_CODE_4M.fd /usr/share/OVMF/OVMF_VARS_4M.fd
  nproc
  uptime
  date -u +%Y-%m-%dT%H:%M:%SZ
} > kernel/logs/ws4/env/env-probe.txt
# EVERY line must match the frozen record above. Any mismatch ⇒ HALT and escalate
# (a drifted host invalidates the canonical-environment claim; do not adapt the gate to the drift).
git add kernel/logs/ws4/CANONICAL-ENV.md kernel/logs/ws4/env/env-probe.txt
git commit -m "ws4 step 2: freeze canonical gate environment WS4-CANON-1 (matches sealed production evidence profile); live probe attached"
```

---

## 7. STEP 3 — boot matrix on the integration branch (directive Step 3)

### 7.1 Matrix

| Cell | Runs | Features | Verifier / classification | Expected per run |
| --- | --- | --- | --- | --- |
| smp=1 | 3 (sanity) | `r02b-i3ar2-linearizable` | External BspOnly classification (§7.4) | exit 124; `[R02BI3AF0] BSP-only before INIT`; zero AP/terminal/panic markers |
| smp=2 | 10 | `r02b-i3ar2-linearizable` | `tools/verify-r02bi3ar2-log.sh --mode Success --expect-aps 1 --expect-mask 0x3` | exit 124; PASS |
| smp=4 | 10 | `r02b-i3ar2-linearizable` | `tools/verify-r02bi3ar2-log.sh --mode Success --expect-aps 3 --expect-mask 0xf` | exit 124; PASS |

Every run records: full serial log, log SHA-256 (in the cmd sidecar), exit code, wall time (ns resolution), and the WS4-CANON-1 environment string.

### 7.2 Run execution recipe (one runner invocation per run; wall time via `date +%s%N`)

For cell `smpN` (N ∈ {1,2,4}), runs `i` = 01..K (K=3 for smp1, else 10):

```bash
cd "$WT"
CELL="$RUNROOT/smp$N"
mkdir -p "$CELL"
R="run$i"   # zero-padded: run01..run10

T0=$(date +%s%N)
bash tools/run-r02bi3ar2-kvm.sh --features "$FEATURES" --smp "$N" --repeat 1 --timeout 90 \
  --run-root "$CELL" --log "$CELL/logs/$R.log" \
  $([ "$i" != "01" ] && echo --skip-build) \
  > "$CELL/logs/$R.runner.out" 2>&1; RC=$?
T1=$(date +%s%N)

cat >> "$CELL/logs/$R.cmd.txt" <<EOF
ws4_run_id=smp$N-$R
ws4_runner_exit=$RC
ws4_wall_time_ns=$((T1-T0))
ws4_wall_time_ms=$(( (T1-T0) / 1000000 ))
ws4_env_string=WS4-CANON-1|qemu=10.2.1(Debian 1:10.2.1+ds-1ubuntu3.1)|accel=kvm|cpu=host,migratable=off|machine=q35|mem=256M|smp=$N|features=$FEATURES|timeout=90s|ovmf=4M|backend=WSL2-KVM|host=6.18.33.2-microsoft-standard-WSL2
ws4_recorded_at=$(date -u +%Y-%m-%dT%H:%M:%SZ)
EOF
```

Notes:
- Run 01 of each cell performs the full multi-crate build into `$CELL/target` (dedicated `CARGO_TARGET_DIR` — never a shared/global target dir). Runs 02..K pass `--skip-build` (budget protection; ESP + kernel.bin persist in the runroot). OVMF vars are re-copied fresh by the runner on every invocation.
- `RC=124` is EXPECTED. `RC=0`, `RC=1`, panics, or any non-124 ⇒ treat as a matrix event (§7.6 / Step 4).
- The runner writes the QEMU command, backend/host/cpu_model/load_avg, per-iter exit/timeout status, and log SHA-256 into `$R.cmd.txt` automatically; the block above appends the WS4 additions (run id, wall time, env string).
- Build outputs, ESP, OVMF staging stay in `$RUNROOT` (outside the worktree; never committed). `tools/generate_dummy.py` writes `target/dummy.safetensors` inside the worktree, which is ignored by `target/` — verify porcelain stays empty after each cell.

### 7.3 Evidence staging per cell

```bash
mkdir -p kernel/logs/ws4/matrix/smp$N
cp "$CELL"/logs/run*.log "$CELL"/logs/run*.cmd.txt "$CELL"/logs/run*.runner.out \
   kernel/logs/ws4/matrix/smp$N/
```

### 7.4 Verification per cell

smp=2 and smp=4 (per run):

```bash
L=kernel/logs/ws4/matrix/smp$N/$R.log
bash tools/verify-r02bi3ar2-log.sh --log "$L" --mode Success \
  --expect-aps $([ "$N" -eq 2 ] && echo 1 || echo 3) \
  --expect-mask $([ "$N" -eq 2 ] && echo 0x3 || echo 0xf) \
  > kernel/logs/ws4/matrix/smp$N/$R.verify.txt 2>&1; V=$?
grep -E 'iter1_exit_status=|ws4_wall_time_ms=|ws4_env_string=' "$L.cmd.txt..." # sanity: 124 + env string identical to WS4-CANON-1
[ "$V" -eq 0 ] || { echo "CELL smp$N RUN $R FAILED — HALT, go to STEP 4"; }
```

Also grep every run log for the absence of the race signature: `bootstrap timeout classified`, `Timeout booting AP`, `slot quarantined`, `WrongState`, `KERNEL PANIC`, `panic at`, `#PF`, `#UD` (the Success verifier already forbids the panics; the timeout-class markers are the extra WS4 watch-list).

smp=1 external BspOnly classification (per run):

```bash
L=kernel/logs/ws4/matrix/smp1/$R.log
{
  grep -c -F '[R02BI3AF0] BSP-only before INIT' "$L"          # must be >= 1
  for pat in 'AP Online arbitration won' 'Online commit completed' 'online mask updated' \
             'AP deadline honored' 'final online mask' 'bootstrap timeout classified' \
             'Timeout booting AP' 'slot quarantined' 'WrongState' 'KERNEL PANIC' \
             'panic at' '#PF' '#UD'; do
    grep -Fq "$pat" "$L" && echo "FORBIDDEN PRESENT: $pat"
  done
  grep -E 'iter1_exit_status=' "$(dirname "$L")/$R.cmd.txt"   # must be iter1_exit_status=124
  echo "CLASSIFICATION=BspOnly"
} > kernel/logs/ws4/matrix/smp1/$R.classify.txt 2>&1
```

### 7.5 Per-cell commits

```bash
git add kernel/logs/ws4/matrix/smp$N
git commit -m "ws4 step 3: boot matrix smp=$N ×K on phase1-integration — K/K PASS (<Success aps=.. mask=..> | <clean BspOnly>), all exit 124, WS4-CANON-1 env string, wall times in sidecars"
```

(→ C4 for smp1, C5 for smp2, C6 for smp4. Cell order is 1 → 2 → 4.)

### 7.6 Cell stop rule

Any single failed run (verifier FAIL, forbidden marker, non-124 exit, missing quadruple/mask markers, env-string drift) ⇒ STOP the matrix immediately, commit nothing further for the cell, preserve all runroot artifacts, and proceed to STEP 4. **Do NOT rerun a failed run to obtain a pass** — a rerun-for-pass is flake-hiding and is treated as environment shopping. The only legitimate rerun is a full fresh matrix after a WS5 fix (Step 4.6).

---

## 8. STEP 4 — race contingency / WS5 (directive Step 4; CONDITIONAL)

**Trigger:** any modern-profile run on the integration branch fails with a `PerCpuInitialized`-class outcome — concretely any of: verifier FAIL; `bootstrap timeout classified … stage=PerCpuInitialized` (WS2 boundary signature `elapsed_us=250000 deadline_us=250000`); `[SMP] ERROR: Timeout booting AP`; `slot quarantined` / `WrongState`; incomplete per-AP quadruple; panic markers.

**Procedure:**
1. HALT WS4 Step 3. Commit a failure-preservation record: copy the failing log + sidecar + runner.out into `kernel/logs/ws4/failures/<cell>-<run>/` on `phase1-integration` (commit: `ws4 step 4: preserve failing evidence for WS5 — <cell>/<run>`).
2. Open WS5 as a separate workstream: new branch `ws5-p1-deadline-race` from the CURRENT integration HEAD (never from a sealed branch), in its own worktree. Fix target: `P1-DEADLINE-RACE` in the R2 admission path (I.3B's `boot_aps`/`ap_start_64_rust` area on `phase1-integration`).
3. **Forbidden in WS5:** tuning the 250 ms AP deadline (`deadline_us=250000`); changing the 90 s wrapper timeout; ANY canonical-environment change (no TCG, no qemu64, no `-cpu` variants — WS2's env sweep already proved those merely hide the timing exposure); weakening the verifier (`no || true`).
4. **Correlation with REVIEW.md §6 D4:** reclassify D4 (at sealed 552c5e7, `REVIEW-I3B.md` archived copy lines ~197–203 and recommendation 5 line ~247): D4 recorded the scenario-1/2/5 "real two-threaded races" as deferred, covered by scripted single-threaded interleavings. If the race reproduces on the integration branch, D4 is reclassified from *deferred/scripted-coverage* to *live-reproduced at the integration gate*, with an explicit marker-to-scenario mapping written into `kernel/logs/ws4/ws5/D4-RECLASSIFICATION.md` (which scenario semantics the failing interleaving exercises: first-publish / busy-republish / BSP-advance / commit-help duplication).
5. **Bounded regression tests BEFORE the fix:** add host-side regression tests (kernel/tests/r01a-host pattern) that reproduce the failing race/interleaving, commit them on the WS5 branch while still RED (failing against the unfixed code), then implement the fix and drive them GREEN. Order is mandatory: reproducing test first, fix second.
6. Merge the WS5 fix back into `phase1-integration` (never into sealed branches; seal refs untouched). Then **restart the ENTIRE Step 3 matrix from scratch** (fresh runroots, all 23 runs) on the new integration HEAD — partial carry-over of pre-fix runs is forbidden.

---

## 9. STEP 5 — final seal (directive Step 5, commit C7)

### 9.1 Gate preconditions (ALL must hold)

- [ ] smp=1: 3/3 clean BspOnly; smp=2: 10/10 Success PASS (aps=1, mask=0x3); smp=4: 10/10 Success PASS (aps=3, mask=0xf).
- [ ] All 23 runs: `iter1_exit_status=124`, no forbidden markers, `ws4_env_string` identical (`WS4-CANON-1…`) in all 23 sidecars.
- [ ] `git rev-parse refs/seals/r02b-i3b-head refs/seals/r02b-i3ar2-evidence` still exactly `$SEAL_I3B` / `$SEAL_R2E`; `git -C "$MAIN" rev-parse master` still `c63927e9c89fafd6459b513454129693ce4eff02`; MAIN porcelain count still 22.
- [ ] `git status --porcelain` empty on `phase1-integration`.
- [ ] `sha256sum kernel/src/font8x16.raw` still `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f`.

### 9.2 Seal artifacts

```bash
cd "$WT"
GATE_HEAD=$(git rev-parse HEAD)   # == C6 full hash: integration HEAD at gate completion
```

1. `kernel/logs/ws4/RESULTS.md` — success/failure tables: one row per run (run_id, smp, exit code, wall_time_ms, log sha256 from sidecar, verifier PASS/BspOnly result, env-string match, verdict) + per-cell summary (3/3, 10/10, 10/10) + verifier invocations used.
2. `kernel/logs/ws4/FINAL-SEAL.md` — the hash chain, FULL unabbreviated hashes:

```
Integration gate HEAD (C6)            <40-hex>
Seal commit (C7)                      <recorded in the closure review request after commit>
Sealed baseline I3B_HEAD              4d69764b517be78eac1305c93c4fa8737abf8f5a
Sealed R2 evidence baseline           552c5e7dcd6f4e88de99d3313360ad5a4e56df1f
ws1-font-asset merged commit          8e96d70965fce7d410e2374197d2fafe3a9fec34
WS2 triage commit                     4012f127f63cf0aad95e8c4c58bcb26426a676de
Regenerated font asset (SHA-256)      5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f
Generator script (SHA-256)            af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673
SeaBIOS revision (vgasrc/vgafonts.c)  81ec9ec0bcf45df11fb7f98339ec9036b546fca0
Quarantined opaque asset (SHA-256)    cef4087334a3af69cd8c435d87a08cc565356af1e9bc0318d72739eb3f393e50
Quarantine destination                /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-quarantine/font8x16.raw.cef40873
Canonical environment                 WS4-CANON-1 (kernel/logs/ws4/CANONICAL-ENV.md)
Matrix result                         smp1 3/3 BspOnly; smp2 10/10 Success; smp4 10/10 Success; all exit 124
```

3. SHA-256 manifest over ALL WS4 evidence (run after RESULTS.md + FINAL-SEAL.md exist, before commit):

```bash
( cd kernel/logs/ws4 && find . -type f ! -name MANIFEST.sha256 | sort | xargs sha256sum ) \
  > kernel/logs/ws4/MANIFEST.sha256
sha256sum -c kernel/logs/ws4/MANIFEST.sha256 --quiet && echo MANIFEST_OK
```

4. Commit C7:

```bash
git add kernel/logs/ws4/RESULTS.md kernel/logs/ws4/FINAL-SEAL.md kernel/logs/ws4/MANIFEST.sha256
git commit -m "ws4 step 5: final seal — 23/23 clean matrix on phase1-integration (modern profile); raw logs + SHA-256 manifest + success/failure tables; full hash chain recorded; requesting PHASE 1 CLOSURE REVIEW"
SEAL_COMMIT=$(git rev-parse HEAD)   # C7 — record this in the closure review request
```

### 9.3 Phase 1 closure review request

Invoke the reviewer agent with `ultrathink`, providing: branch `phase1-integration`; gate HEAD `$GATE_HEAD` (C6); seal commit `$SEAL_COMMIT` (C7); this PLAN.md; directive steps 1–5 completion pointers (§4–§9 artifacts). The reviewer writes `REVIEW.md` at the worktree root and issues `.claude/APPROVED` only if every gate holds. **No claim of Phase 1 closure may be made before the reviewer approves.**

---

## 10. Evidence layout (committed under the integration branch)

```
PLAN.md                                   WS4 plan (this file)
PLAN-I3B.md / REVIEW-I3B.md / .claude/APPROVED-I3B   archived I3B records (renames, content-identical)
kernel/logs/ws4/
  baseline/SEALS-PRE.txt                  pre-work seal + branch state
  step1/                                  merge scope, seals pre/post, porcelain proof,
                                          merged-font-hashes, gen-verify, clean-build.log (+exit)
  quarantine/QUARANTINE-RECORD.md         opaque font quarantine record
  CANONICAL-ENV.md                        frozen WS4-CANON-1 environment
  env/env-probe.txt                       live probe matching the frozen record
  matrix/smp1/runNN.{log,cmd.txt,runner.out,classify.txt}   (NN=01..03)
  matrix/smp2/runNN.{log,cmd.txt,runner.out,verify.txt}     (NN=01..10)
  matrix/smp4/runNN.{log,cmd.txt,runner.out,verify.txt}     (NN=01..10)
  failures/<cell>-<run>/                  ONLY if Step 4 triggered
  ws5/D4-RECLASSIFICATION.md              ONLY if Step 4 triggered
  RESULTS.md                              success/failure tables (23 rows + cell summaries)
  FINAL-SEAL.md                           full hash chain + gate HEAD + closure data
  MANIFEST.sha256                         sha256 over every ws4 evidence file (self-excluded)
```

RUN_ROOT artifacts (`$RUNROOT/{smp1,smp2,smp4}/target,esp,ovmf,build-stage,logs`) stay outside the repo; retained until the closure review completes, then purgeable.

---

## 11. Closure criteria

Phase 1 closure may be REQUESTED (not claimed) when, on `phase1-integration`:
1. Step 1: ws1 merged at exactly 8e96d70 within the 5-file scope; porcelain empty; clean-checkout build EXIT 0; sealed refs byte-identical; opaque font quarantined with record.
2. Step 2: WS4-CANON-1 frozen and live-probe matched; no forbidden environment elements.
3. Step 3: 3/3 + 10/10 + 10/10 in the modern profile, every run exit 124, full sidecars (log sha256, exit, wall time, env string), verifier PASS / BspOnly classification committed.
4. Step 4: either not triggered, or completed per §8 with regression tests committed before the fix and a full fresh 23-run matrix afterwards.
5. Step 5: C7 committed with RESULTS.md, FINAL-SEAL.md, MANIFEST.sha256; full hash chain recorded; sealed refs still byte-identical; closure review requested.
…and the reviewer agent has approved (`.claude/APPROVED` present for WS4).

---

## 12. FORBIDDEN (directive + workflow)

- No PHASE 2 work of any kind.
- No merge into sealed baseline branches (`r02b-i3b-logical-topology`, `r02b-i3ar2-linearizable`, or anything else); merges flow INTO `phase1-integration` only.
- No seal ref rewrite (`refs/seals/*` are read-only for this workstream).
- No claim of Phase 1 closure before this directive completes AND the closure review approves.
- No tuning of the 250 ms AP deadline or the 90 s wrapper timeout.
- No environment shopping: TCG, qemu64, `-cpu` variants, other machine types, dropping `migratable=off`, feature substitution — at any stage.
- No rerunning a failed matrix run to obtain a pass.
- No touching the MAIN working tree beyond the directed opaque-font quarantine (no commits, no checkouts, no stash operations there; master stays at c63927e with its 22 uncommitted entries).
- No merging ws1 branch tip `43a52752e6b47f8d7a4a9021904312f9874f2bcc` (directive names `8e96d70` only).
- No clobbering records (I3B PLAN/REVIEW/APPROVED archived, not overwritten).
- No committing RUN_ROOT binaries/build artifacts; only serial logs, sidecars, and text evidence.
- No weakening the verifier or adding `|| true` escapes.

---

## 13. Risk register

| # | Risk | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R1 | `P1-DEADLINE-RACE` reproduces at 10-run scale (prior R2 evidence was 3-run scale ×2 cells; WS2 showed the pre-R2 profile fails 4/5 and 5/5 at the exact 250 ms boundary; I.3B changed the boot path since) | Low–Medium (R2's ApBootstrapControlR2 removed the unconditional `fail_terminal` store that caused the WS2 capsize, but the boundary-timing exposure on the integration tree at 20 AP boots is unproven evidence) | Schedule: matrix restart + WS5 fix cycle | Step 4 fully specified: preserve evidence, regression tests BEFORE fix, no tuning/shopping, D4 reclassification, full matrix restart. All logs committed either way — failure is evidence, not waste |
| R2 | Build-time budget: full multi-crate build-std build (bootloader+kernel+init+registry+llm_agent+vision_agent) on /mnt/c is slow | High (known slow filesystem) | Wall-clock overrun | First build per cell only; runs 02..K use `--skip-build` (23 runs ⇒ 3 matrix builds + 1 clean-checkout build). Estimate: builds ~3×10–20 min, 23 runs × ~95–100 s ≈ 38 min QEMU ⇒ total ~1.5–2.5 h |
| R3 | Disk for 23 serial logs + build staging | Low | None | Serial logs ≈ 100–300 KB each (≈ <7 MB committed total); RUN_ROOT target dirs ≈ 5–15 GB across cells; 155 GB free on /mnt/c. RUN_ROOT outside the repo, purged after closure approval |
| R4 | Exit 124 misread as failure (by executor or reviewer) | Medium (counter-intuitive) | Wrong WS5 trigger / false halt | Stated in §6, §7.2, §12: 124 = EXPECTED idle-boot terminal; success = machine-parseable Online trace + no PerCpuInitialized timeout + verifier PASS/BspOnly. Only non-124 exits or marker failures are events |
| R5 | Host/environment drift mid-matrix (QEMU/OVMF upgrade, WSL restart, kernel update) | Low | Invalidated runs | WS4-CANON-1 env string embedded in every sidecar + OVMF hashes frozen; Step 5 gate checks string identity across all 23 sidecars; any drift ⇒ re-probe and re-run affected cells from scratch |
| R6 | Long-running matrix interrupted (WSL sleep/restart, shell death) | Low–Medium | Partial cell state | Cells are sequential and independently resumable: evidence is copied + committed per cell; on interruption, re-verify runroot integrity and restart the incomplete cell from run01 (never resume mid-cell with mixed builds) |
| R7 | `.gitignore` interactions hide evidence (`*.log` global ignore) | Low | Uncommitted logs | Explicit `!kernel/logs/ws4/**/*.log` exception added in C2 (mirrors the existing `!kernel/logs/r02bi3ar2/**/*.log` precedent); `git status --porcelain` checked after every cell |
| R8 | Quarantine action on MAIN tree disturbs unrelated in-flight work | Low | Confusion in main repo | Single `mv` of one untracked+ignored file; porcelain count asserted unchanged (22) before/after; record committed |
| R9 | Merge unexpectedly conflicts outside the 5 permitted files (planner dry-run says zero) | Very low | Halt | Abort-and-escalate policy (§5.2); no improvised resolution |
| R10 | Seal-commit self-reference: FINAL-SEAL.md cannot contain C7's own hash | Certain | Record gap | Resolved by convention: FINAL-SEAL.md records gate HEAD = C6; the C7 hash is recorded in the closure review request and by the reviewer in REVIEW.md |

---

## 14. Reviewer hand-off notes

- This worktree intentionally carries staged-then-committed renames (`PLAN-I3B.md`, `REVIEW-I3B.md`, `.claude/APPROVED-I3B`); content hashes in §2 prove zero content change.
- The reviewer must independently re-verify: sealed ref values (§9.1), the 23 sidecars' env strings, MANIFEST.sha256 (`sha256sum -c`), verifier outputs, and the hash chain in FINAL-SEAL.md — not trust this document.
- The directive's FORBIDDEN list (§12) is binding for the reviewer as well: no closure approval if any forbidden action occurred, even if the matrix is green.

---

*End of PLAN.md — WS4 planner deliverable. Execution proceeds step-by-step, commit per step, starting at §4 (commit C0).*
