# PLAN-CLOSURE.md — VeridianOS Phase 1 Final Closure Bundle (Directives A–H)

Status: **PLAN ONLY — no code has been modified.** Execution is step-by-step,
one commit per step, ultrathink reviewer at the end, `.claude/APPROVED` required.

- Date: 2026-08-11
- Planner: ultrathink planning pass (reconnaissance-verified, same day)
- Worktree: `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration`
  (branch `phase1-integration`, HEAD `1a91ceb104c8c0b7506672f744ea8ccfd12910dc`, porcelain 0)
- Main repo: `/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os`
  (branch `master`, HEAD `c63927e9c89fafd6459b513454129693ce4eff02`, porcelain 22 = 10 M + 12 ??)

---

## 0. Objective

Produce the bounded, last-call **Phase 1 Final Closure Bundle** for VeridianOS:
verify the sealed gate chain and evidence, freeze the Phase 4 in-flight work on
MAIN exactly as the architect override prescribes, close the remaining fuzz
surface (MADT parse → normalize → freeze) with a real campaign, cross-validate
the whole bundle from both Linux and Windows PowerShell 5.1 with identical
verdicts, dispose of every open follow-up in a ledger, and land exactly one of
two verdicts:

- **PHASE 1 CLOSED** — all directives A–H complete and mutually consistent; or
- **NARROW CORRECTION** — any failed check; the bundle records which check and
  the correction loop re-enters at that step only.

Nothing outside directives A–H may be changed. No tuning, no environment
shopping, no evidence regeneration of sealed material.

---

## 1. Directive index (A–H)

| Dir | Name | Scope |
|-----|------|-------|
| A | Gate chain & seal integrity | C6→C7→REVIEW commits resolve; seals resolve to pinned hashes; WS1/WS2 ancestry; provenance hashes (font generator, font blob, SeaBIOS source ref) |
| B | Boot matrix & idemprofile | Marker table 3/10/10 with semantics; sidecar fields; idemprofile comparison vs sealed production sidecar `kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt`; exit-124 semantics per PLAN.md:242 |
| C | MAIN WIP freeze (ARCHITECT OVERRIDE, binding) | Preservation manifest; `frozen/phase4-inflight` branch with exactly one WIP commit; MAIN porcelain 0 + HEAD unchanged; PROC-VIOL-1 ledger entry |
| D | Evidence manifest verification | All 105 `kernel/logs/ws4/MANIFEST.sha256` entries verify; hash-table document completed |
| E | MADT fuzz closure | E1: libfuzzer-sys harness over production `madt.rs` (parse → normalize → freeze) included by path, no rewrites. E2: bounded campaign ≥5M runs OR ≥600 s; committed stats; **zero crashes required** |
| F | Cross-platform validation gate | `tools/validate_phase1.sh` + `tools/validate_phase1.ps1` (PS 5.1-compatible) producing IDENTICAL verdicts + exit codes over 4 checks; both outputs committed |
| G | Follow-up ledger | Disposition of REVIEW-I3B.md §6 items 1–5 + P1-DEADLINE-RACE + PROC-VIOL-1 |
| H | Closure review & verdict | ultrathink reviewer, REVIEW-CLOSURE.md, `.claude/APPROVED`, final verdict commit |

---

## 2. Verdict path

```
A ∧ B ∧ C ∧ D ∧ E ∧ F ∧ G ∧ H  ⇒  VERDICT: PHASE 1 CLOSED
otherwise                       ⇒  VERDICT: NARROW CORRECTION
                                  (identify failing directive/check; fix only that;
                                   re-run from the failed step; re-review)
```

Rules:
1. A check that cannot be executed (tooling missing, path unreachable) is a
   FAIL, not a skip. Gate deviations are NOT pre-approved: if F is impossible,
   record a formal deviation (risk, compensating controls, expiration) and the
   verdict is NARROW CORRECTION until the deviation is resolved by the architect.
2. Any fuzz crash fails E. Crash artifacts are committed as evidence either way.
3. The two validators disagreeing (different verdict text or exit code) fails F.
4. Any ledger item marked blocking-for-Phase-1 = YES fails G.

---

## 3. Verified baseline (reconnaissance of 2026-08-11 — do not re-litigate, re-verify only)

| Item | Value |
|------|-------|
| Worktree HEAD (REVIEW gate) | `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` |
| C6 gate commit | `7a5230747049f353358a3bba05cba24b377db30d` (exists, type=commit) |
| C7 seal commit | `34822ca454b3580b170f0b48ac2f96b642e0e175` (exists, type=commit) |
| MAIN HEAD | `c63927e9c89fafd6459b513454129693ce4eff02` |
| Seal `refs/seals/r02b-i3b-head` | `4d69764b517be780ac1305c93c4fa8737abf8f5a` (resolves) |
| Seal `refs/seals/r02b-i3ar2-evidence` | `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` (resolves) |
| WS1 commit | `8e96d70965fce7d410e2374197d2fafe3a9fec34` |
| WS2 commit | `4012f127f63cf0aad95e8c4c58bcb26426a676de` |
| `tools/gen-font8x16.py` sha256 | `af52bd24b47554603c3e59e50838ce81fcea67911dea642fb54c6e7b2ed89673` |
| `kernel/src/font8x16.raw` sha256 | `5b28d741221ef28317783e4129834ed0246d0d3a6814128dbf1ee70a232d943f` (1520 B) |
| Font source | SeaBIOS `vgasrc/vgafonts.c` @ `81ec9ec0bcf45df11fb7f98339ec9036b546fca0` |
| `kernel/logs/ws4/MANIFEST.sha256` | 105 entries, paths `./…` relative to `kernel/logs/ws4/` |
| Matrix | smp1: 3 runs, smp2: 10 runs, smp4: 10 runs; per run `runNN.{log,cmd.txt,runner.out}` + `smpN-runNN.{classify,verify}.txt` |
| smp1 markers | `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets` (**appears ×2 per log by design** — R2 path + non-R2 modern path both emit it, see REVIEW-I3B reviewer follow-up 1/C5), `[R02BI3AF0] BSP-only before INIT`, `[R02BI1] topology frozen … compatibility=BspOnly`; classify: `CLASSIFICATION=BspOnly` |
| smp2/smp4 markers | whole-token anchor `^\[R02BI3AR2\] final online mask mask=0x[0-9a-fA-F]+ expected_aps=N` (smp2: `mask=0x3 expected_aps=1`; smp4: `mask=0xf expected_aps=3`); plus `[R02BI3AR2] Online commit completed …` and `[R02BI3AR2] AP deadline honored …`; verify: `PASS: R2 Success aps=N mask=0xM` |
| Sidecar fields (all 23) | `iter1_exit_status=124`, `timeout_status=timed_out`, `ws4_env_string=WS4-CANON-1|…` |
| Sealed production sidecar | `kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt` EXISTS; shows `timeout_s=90`, `iter1_exit_status=124`, `exit_status=124`, `timeout_status=timed_out`, `backend=WSL2-KVM`. NOTE: its `features=r01e-tcb-pf-diagnostic` (R2-era base boot), NOT `r02b-i3ar2-linearizable` — idemprofile is the environment envelope, feature-profile identity rests on frozen `CANONICAL-ENV.md` |
| Timeout wrapper | runner `tools/run-r02bi3ar2-kvm.sh` line ~283: `timeout --foreground "${timeout_s}s" qemu-system-x86_64 …`; exit 124 = EXPECTED idle-boot terminal (PLAN.md:242) |
| Fuzz precedent | `kernel/tests/r02bi3ar2-fuzz` (model crate includes `smp_bootstrap_model.rs` + `bootstrap_slot.rs` by path, `#![no_std]`, own `[workspace]`); prior campaigns in `kernel/logs/r02bi3ar2/fuzz/{run.log,op_sequence_run.log}` (59.4M runs/601 s precedent for word_classifier) |
| `madt.rs` deps for E1 | **self-contained: only `use heapless::Vec`** (kernel pins `heapless 0.8, default-features=false`). No `crate::` references. `#[cfg(test)]` module at EOF does not compile into the harness. `current_bsp_apic_id()` is host-compilable (`cfg(target_arch="x86_64")`, `#[allow(unused_unsafe)]` already present) |
| Production freeze pipeline | `r02bi1_freeze_topology` (kernel/src/main.rs:493): `parse` → `normalize(madt, bsp)` → convert to `NormalizedMadtTopology` → `select_bootstrap_topology(Some(&input), bsp, CurrentApicMode::XApic, MAX_CPUS, 1)` → `FrozenCpuTopology::freeze_with_cardinality(&plan, topology.boot_candidate_count)` |
| Toolchain | `cargo-fuzz` installed; `nightly-x86_64-unknown-linux-gnu` active+default; rustc 1.99.0-nightly |
| Windows side | PowerShell 5.1.26100.8894 at `/mnt/c/WINDOWS/System32/WindowsPowerShell/v1.0/powershell.exe`; `git.exe` 2.54.0.1 at `C:\Program Files\Git\cmd\git.exe` (on Windows PATH) |
| `.claude/` state | `APPROVED` (WS4, committed 1a91ceb) + `APPROVED-I3B` exist |

Build-isolation rule (memory + prior evidence): host validation crates must
use a dedicated target dir and neutralize the workspace build-std — the
existing `tools/fuzz-r02bi3ar2.sh` already does this (`cd /tmp`,
`--config 'unstable.build-std=[]'`, dedicated `CARGO_TARGET_DIR=$WT/target-r2-fuzz`).
Reuse it; do not reinvent.

---

## 4. Ordered step map (S0–S11)

Shell variables used by every step (state does NOT persist between shells — re-declare):

```sh
WT=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-phase1-integration
MAIN=/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os
CLOS=$WT/kernel/logs/ws4/closure
```

### S0 — Commit this plan (phase1-integration)

```sh
git -C $WT add PLAN-CLOSURE.md
git -C $WT commit -m "closure step 0: PLAN-CLOSURE.md — final closure bundle plan (directives A-H, verdict path)"
```
Accept: `git -C $WT status --porcelain` empty; HEAD advanced by 1.
Commit message: `closure step 0: PLAN-CLOSURE.md — final closure bundle plan (directives A-H, verdict path)`

### S1 — Directive A: gate chain, seals, provenance

```sh
mkdir -p $CLOS
{
  echo "== worktree HEAD ==";          git -C $WT rev-parse HEAD
  echo "== gate objects =="
  for c in 7a5230747049f353358a3bba05cba24b377db30d 34822ca454b3580b170f0b48ac2f96b642e0e175 1a91ceb104c8c0b7506672f744ea8ccfd12910dc; do
    printf '%s %s\n' "$(git -C $WT cat-file -t $c)" "$c"; done
  echo "== gate chain parentage ==";   git -C $WT log --format='%H %P' -3
  echo "== seals ==";                   git -C $WT rev-parse refs/seals/r02b-i3b-head refs/seals/r02b-i3ar2-evidence
  echo "== ancestry =="
  git -C $WT merge-base --is-ancestor 8e96d70965fce7d410e2374197d2fafe3a9fec34 HEAD && echo WS1-ANCESTOR-OK
  git -C $WT merge-base --is-ancestor 4012f127f63cf0aad95e8c4c58bcb26426a676de HEAD && echo WS2-ANCESTOR-OK
  echo "== provenance ==";              sha256sum $WT/tools/gen-font8x16.py $WT/kernel/src/font8x16.raw
  echo "== MAIN HEAD ==";               git -C $MAIN rev-parse HEAD
} > $CLOS/gate-chain.out 2>&1
```

Then write `$CLOS/HASH-TABLE.md` (filled from `gate-chain.out`): one row per
pinned value of §3 with columns `item | expected | observed | MATCH`. Include
rows for: WT HEAD, C6, C7, both seals, WS1/WS2 ancestry, generator sha256,
font sha256+size, SeaBIOS source ref (documentation row), MAIN HEAD. D will
append the MANIFEST row; C will append the frozen-branch row.

Accept (S1/A): every row MATCH; `gate-chain.out` contains `WS1-ANCESTOR-OK`,
`WS2-ANCESTOR-OK`, 3× `commit <hash>`, seal hashes equal §3 values.

```sh
git -C $WT add kernel/logs/ws4/closure/gate-chain.out kernel/logs/ws4/closure/HASH-TABLE.md
git -C $WT commit -m "closure step 1(A): gate chain + seal integrity and provenance HASH-TABLE"
```

### S2 — Directive B: boot-matrix table + idemprofile

Create generator `tools/closure_boot_matrix.sh` (deterministic, no timestamps):
for each cell smp1 (run01–03), smp2 (run01–10), smp4 (run01–10):
1. count file presence `runNN.{log,cmd.txt,runner.out}`;
2. grep whole tokens in `runNN.log`:
   - smp1: ≥1× `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets` (record actual count; ×2 is expected/documented), ≥1× `[R02BI3AF0] BSP-only before INIT`, ≥1× line matching `\[R02BI1\] topology frozen .*compatibility=BspOnly`;
   - smp2: line `^\[R02BI3AR2\] final online mask mask=0x3 expected_aps=1$` (exact whole-token), ≥1× `[R02BI3AR2] Online commit completed`, ≥1× `[R02BI3AR2] AP deadline honored`;
   - smp4: same with `mask=0xf expected_aps=3`;
3. grep sidecar `runNN.cmd.txt`: `iter1_exit_status=124`, `ws4_env_string` prefix `WS4-CANON-1|`;
4. cross-check verifier artifact: smp1 `smp1-runNN.classify.txt` contains `CLASSIFICATION=BspOnly`; smp2/smp4 `smpN-runNN.verify.txt` equals `PASS: R2 Success aps=N mask=0xM`;
5. emit markdown table rows `cell | run | files | markers | sidecar | verifier | PASS/FAIL` plus summary counts 3/10/10 → `$CLOS/boot-matrix.md` (script stdout also to `$CLOS/boot-matrix-gen.out`).

Idemprofile check (append section to `boot-matrix.md`, data to `$CLOS/idemprofile.out`):
```sh
P=$WT/kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt
for k in timeout_s iter1_exit_status exit_status timeout_status backend; do
  echo "prod.$k=$(grep -m1 "^$k=" $P)"; done
grep -m1 -o 'accel kvm\|migratable=off\|-machine q35\|OVMF_CODE_4M' $P | sort -u
# repeat for a WS4 sidecar (matrix/smp4/run01.cmd.txt) and diff the two field sets
```
Record explicitly: envelope fields identical (`timeout_s=90`, exit 124,
timed_out, WSL2-KVM, kvm/host,migratable=off/q35/OVMF-4M layout per
CANONICAL-ENV.md); `features` differs by documented design
(`r01e-tcb-pf-diagnostic` production base vs `r02b-i3ar2-linearizable` WS4);
exit-124 semantics citation PLAN.md:242. The timeout wrapper itself is applied
by the runner (`timeout --foreground 90s`, line ~283 of
`tools/run-r02bi3ar2-kvm.sh`); sidecars record it via the timeout_* fields.

Accept (S2/B): boot-matrix.md shows 3/10/10 all PASS; idemprofile envelope
MATCH with the feature difference documented (not hidden).

```sh
git -C $WT add tools/closure_boot_matrix.sh kernel/logs/ws4/closure/boot-matrix.md kernel/logs/ws4/closure/boot-matrix-gen.out kernel/logs/ws4/closure/idemprofile.out
git -C $WT commit -m "closure step 2(B): boot-matrix table + idemprofile verification vs sealed production sidecar"
```

### S3 — Directive C: MAIN WIP freeze (ARCHITECT OVERRIDE — binding, exact order)

All git operations in `$MAIN`. Execute in this order, capturing every output
into `$CLOS/freeze-verify.out`:

```sh
# (1) preservation manifest BEFORE any staging (hash of exact working-tree bytes)
cd $MAIN
git status --porcelain | cut -c4- > $CLOS/wip-file-list.txt   # 22 entries (10 M + 12 ??)
: > $CLOS/preservation-manifest.sha256
while IFS= read -r f; do
  if [ -f "$MAIN/$f" ]; then (cd $MAIN && sha256sum "$f"); else
    (cd $MAIN && find "$f" -type f -print0 | sort -z | xargs -0 sha256sum); fi
done < $CLOS/wip-file-list.txt >> $CLOS/preservation-manifest.sha256
wc -l $CLOS/wip-file-list.txt          # must print 22
# (2) branch from exact MAIN HEAD
git -C $MAIN switch -c frozen/phase4-inflight c63927e9c89fafd6459b513454129693ce4eff02
# (3) stage + commit with the EXACT message (single line, no trailers, no Co-Authored-By)
git -C $MAIN add -A
test "$(git -C $MAIN status --porcelain | grep -c '^M\|^A')" -eq 22   # staged count sanity
git -C $MAIN commit -m "wip: preserve pre-closure Phase 4 in-flight work (unreviewed, frozen)"
# (4) return to master
git -C $MAIN switch master
# (5) verification (all into freeze-verify.out)
{ git -C $MAIN status --porcelain | wc -l                              # == 0
  git -C $MAIN rev-parse HEAD                                          # == c63927e…
  git -C $MAIN rev-list --count master..frozen/phase4-inflight         # == 1
  git -C $MAIN log --format='%H %s' -1 frozen/phase4-inflight
  # manifest vs committed content:
  ok=0; bad=0
  while read -r h f; do
    gh=$(git -C $MAIN show "frozen/phase4-inflight:$f" | sha256sum | cut -d' ' -f1)
    [ "$gh" = "$h" ] && ok=$((ok+1)) || { bad=$((bad+1)); echo "MISMATCH $f"; };
  done < $CLOS/preservation-manifest.sha256
  echo "manifest-match ok=$ok bad=$bad"; } > $CLOS/freeze-verify.out 2>&1
```

Note on (3): the staged-count grep pattern must count ` M`→`M ` staged entries;
use `git diff --cached --name-only | wc -l` as the authoritative count (==22
paths expanded; directories `kernel/tests/r01a-host/src/{acpi,cap,ipc}/`
expand to their files — the path count may exceed 22; assert ==22 on
`wip-file-list.txt` and that every listed path is fully staged via
`git status --porcelain` showing no ` M`/`??` leftovers).

**Freeze rules (record in freeze-verify.out + LEDGER):** no further commits on
`frozen/phase4-inflight` until Phase 4 is authorized; never merged without
architect approval; no Phase 4 implementation until Phase 3 is sealed;
preservation artifact only.

**PROC-VIOL-1 (mandatory, opened here, disposed in G):** "Phase 4
implementation work existed uncommitted on MAIN before Phase 1 closure."
NON_BLOCKING for Phase 1; owner: architect; expiry: Phase 4 authorization.

Accept (S3/C): MAIN porcelain == 0; MAIN HEAD == c63927e…; `rev-list --count`
== 1; manifest `bad=0`; freeze commit message byte-exact. **C passes only if
MAIN porcelain 0 AND MAIN HEAD unchanged.**

```sh
git -C $WT add kernel/logs/ws4/closure/wip-file-list.txt kernel/logs/ws4/closure/preservation-manifest.sha256 kernel/logs/ws4/closure/freeze-verify.out
git -C $WT commit -m "closure step 3(C): MAIN WIP freeze evidence — preservation manifest + freeze-verify + PROC-VIOL-1 opened"
```
(That commit is on phase1-integration; the WIP commit itself lives on MAIN's
`frozen/phase4-inflight` as required.) Append the frozen-branch hash row to
HASH-TABLE.md in the S10 amendment or in this commit's files as a small
`HASH-TABLE.md` edit — include it here: `git add` it too if amended.

### S4 — Directive D: MANIFEST.sha256 full verification

```sh
(cd $WT/kernel/logs/ws4 && sha256sum -c MANIFEST.sha256) > $CLOS/manifest-check.out 2>&1
test "$(grep -c ': OK$' $CLOS/manifest-check.out)" -eq 105
test "$(grep -c 'FAILED\|No such file' $CLOS/manifest-check.out)" -eq 0
```
Append the MANIFEST row to HASH-TABLE.md (105/105 OK, list of entry kinds:
4 top docs + env probe + seals-pre + 23×3 matrix logs/sidecars/runner + 23
classify/verify + …, total 105).

Accept (S4/D): 105/105 OK, zero FAILED.

```sh
git -C $WT add kernel/logs/ws4/closure/manifest-check.out kernel/logs/ws4/closure/HASH-TABLE.md
git -C $WT commit -m "closure step 4(D): WS4 MANIFEST.sha256 full verification (105/105 OK)"
```

### S5 — Directive E1: MADT parse→normalize→freeze fuzz harness + smoke

Pre-step hygiene (keeps porcelain 0 through the campaign):
```sh
grep -q '^target-r2-fuzz/$' $WT/.git/info/exclude || echo 'target-r2-fuzz/' >> $WT/.git/info/exclude
```

Code changes (all inside `kernel/tests/r02bi3ar2-fuzz`, which is a host-only
crate with its own `[workspace]`, outside the freestanding workspace):

1. `Cargo.toml` (model crate) — add dependency, matching the kernel pin:
   ```toml
   [dependencies]
   heapless = { version = "0.8", default-features = false }
   ```
2. `src/lib.rs` — include the production parser by path (no rewrite), mirroring
   the existing slot/model includes:
   ```rust
   // Production ACPI MADT parser/normalizer (core + heapless only, no crate:: refs).
   #[path = "../../../src/acpi/madt.rs"]
   pub mod acpi_madt;
   ```
   Verified: `madt.rs` depends only on `heapless::Vec`; its `#[cfg(test)]`
   module does not compile here; `current_bsp_apic_id()` is host-compilable.
3. `fuzz/Cargo.toml` — add:
   ```toml
   [[bin]]
   name = "madt_normalize"
   path = "fuzz_targets/madt_normalize.rs"
   test = false
   doc = false
   ```
4. New target `fuzz/fuzz_targets/madt_normalize.rs`, faithful to
   `r02bi1_freeze_topology` (main.rs:493+):
   ```rust
   //! libFuzzer target: MADT bytes -> parse -> normalize -> select -> freeze_with_cardinality.
   //! Mirrors kernel/src/main.rs r02bi1_freeze_topology; bsp_apic_id is input-derived
   //! (first 4 LE bytes, zero-padded) to widen fail-closed coverage beyond the single
   //! host CPUID value used in production (documented, strictly broader).
   #![no_main]
   use libfuzzer_sys::fuzz_target;
   use r02bi3ar2_fuzz::acpi_madt as madt;
   use r02bi3ar2_fuzz::arch::x86_64::smp_bootstrap_model as model;

   fuzz_target!(|data: &[u8]| {
       let (b, m) = data.split_at(data.len().min(4));
       let mut id = [0u8; 4]; id[..b.len()].copy_from_slice(b);
       let bsp = u32::from_le_bytes(id);
       let Ok(parsed) = madt::parse(m) else { return };
       let Ok(topo) = madt::normalize(&parsed, bsp) else { return };
       let mut input = model::NormalizedMadtTopology::valid();
       for cpu in &topo.cpus {
           let kind = match cpu.interface {
               madt::ApicInterface::XApic => model::MadtCpuKind::LocalApic,
               madt::ApicInterface::X2Apic => model::MadtCpuKind::LocalX2Apic,
           };
           let availability = match cpu.availability {
               madt::CpuAvailability::Enabled => model::MadtCpuAvailability::Enabled,
               madt::CpuAvailability::OnlineCapable => model::MadtCpuAvailability::OnlineCapableOnly,
               madt::CpuAvailability::Disabled => model::MadtCpuAvailability::Disabled,
               madt::CpuAvailability::Inconsistent => model::MadtCpuAvailability::Inconsistent,
           };
           if input.push(model::NormalizedMadtCpu { firmware_uid: cpu.firmware_uid,
               apic_id: cpu.apic_id, kind, availability }).is_err() { return; } // bounded overflow path
       }
       let plan = model::select_bootstrap_topology(Some(&input), bsp,
           model::CurrentApicMode::XApic, model::MAX_CPUS, 1);
       if let Ok(frozen) = model::FrozenCpuTopology::freeze_with_cardinality(&plan, topo.boot_candidate_count) {
           // fail-closed invariants on every successful freeze
           assert!(frozen.selected_count() >= 1, "empty freeze");
           assert!(frozen.selected_count() as usize
               <= core::cmp::min(topo.boot_candidate_count, model::MAX_CPUS), "cardinality violated");
           assert!(!frozen.selected_mask().bits() == 0, "zero mask");
           if frozen.selected_count() == 1 { assert!(frozen.is_bsp_only(), "non-BSP singleton"); }
           for i in 0..frozen.selected_count() {
               let l = model::LogicalCpuId::try_new(i).unwrap();
               assert!(frozen.is_selected(l), "mask/index inconsistency");
               let idn = frozen.identity(l).unwrap();
               assert_eq!(idn.logical_id, l, "identity mismatch");
           }
       }
       // Any Err from parse/normalize/select/freeze is a legal fail-closed outcome.
   });
   ```
   (Field/variant names must match the production modules verbatim; the
   executor verifies each name against `madt.rs`/`smp_bootstrap_model.rs`
   before building. `assert!(!x == 0)` is intentional shorthand — write it as
   `assert_ne!(frozen.selected_mask().bits(), 0)` in the real code.)
5. Seed corpus `fuzz/corpus/madt_normalize/`: ≥3 hand-built seeds —
   `valid-1cpu` (minimal 44-byte header + 1 LocalAPIC entry, checksummed),
   `valid-4cpu` (4 entries, dense IDs), `bad-checksum`. Built with a small
   throwaway Python/printf snippet recorded in `$CLOS/fuzz/seed-gen.txt`.
6. Runner: extend `tools/fuzz-r02bi3ar2.sh` — accept `madt_normalize` as
   `target`; `all` keeps the original two targets (do not disturb sealed R2
   evidence paths; the new target writes only to the closure dir).
7. Smoke (60 s):
   ```sh
   bash $WT/tools/fuzz-r02bi3ar2.sh madt_normalize 60 $CLOS/fuzz | tee $CLOS/fuzz/madt-smoke.log
   ```
Accept (S5/E1): build succeeds via the script's neutralized build-std path;
smoke completes ≥60 s; zero `crash-*`/`oom-*`/`timeout-*` artifacts; final
stat block present; corpus grew or stayed ≥3.

```sh
git -C $WT add kernel/tests/r02bi3ar2-fuzz tools/fuzz-r02bi3ar2.sh kernel/logs/ws4/closure/fuzz/
git -C $WT commit -m "closure step 5(E1): MADT parse->normalize->freeze libFuzzer harness + seed corpus + 60s smoke"
```

### S6 — Directive E2: bounded campaign (≥5M runs OR ≥600 s; zero crashes)

```sh
bash $WT/tools/fuzz-r02bi3ar2.sh madt_normalize 600 $CLOS/fuzz > $CLOS/fuzz/madt_normalize_run.log 2>&1
```
Wall time ≈ 600 s + build ≈ 10–12 min total: run as a **background** Bash
task (or foreground with timeout ≥ 660000 ms) so the tool timeout cannot kill
the campaign mid-run. Prior precedent: ~99k exec/s; even at 10k exec/s the
600 s bound yields ≥6M runs; the directive's OR-condition makes time the
authoritative bound — record both.

Then write `$CLOS/fuzz/FUZZ-STATS.md` parsed from the run log:
`stat::number_of_executed_units`, `stat::average_exec_per_second`,
`stat::new_units_added`, final `cov:` / `ft:` / `corp:` (coverage/edges if
available), corpus dir size (`find … | wc -l` + byte total), campaign seconds,
crash count = number of `crash-*` artifacts (MUST be 0; also check
`oom-*`/`timeout-*`), seed/ASan/sancov flags (from script header, unchanged).

Accept (S6/E2): runs ≥ 5 000 000 OR seconds ≥ 600 (record both); crash count
== 0; FUZZ-STATS.md complete; corpus additions committed. Any crash ⇒ verdict
NARROW CORRECTION (triage in `$CLOS/fuzz/TRIAGE.md`, fix, restart E1/E2).

```sh
git -C $WT add kernel/logs/ws4/closure/fuzz/ kernel/tests/r02bi3ar2-fuzz/fuzz/corpus/madt_normalize/
git -C $WT commit -m "closure step 6(E2): MADT fuzz campaign >=600s — stats, corpus, zero crashes"
```

### S7 — Directive F (1/2): tools/validate_phase1.sh + committed output

Validator contract (implemented identically in S8 — see §7):
- 10 check lines + VERDICT + EXIT lines, deterministic ASCII, no timestamps, no host paths.
- Exit code 0 ⇔ VERDICT: PHASE 1 CLOSED; exit 1 ⇔ VERDICT: NARROW CORRECTION.
- Checks: 1a seals; 1b gate objects; 2 manifest 105; 3a counts 3/10/10;
  3b smp1 BspOnly; 3c smp2 Success; 3d smp4 Success; 3e sidecars; 3f verifier
  artifacts; 4 porcelain clean.
- Self-cleanliness: output is redirected to `/tmp/validate-sh.out`, so during
  CHECK-4 the worktree is genuinely clean; only afterwards is the file
  installed into `$CLOS/`.

```sh
bash $WT/tools/validate_phase1.sh > /tmp/validate-sh.out; echo "exit=$?"
install -m 644 /tmp/validate-sh.out $CLOS/validate-sh.out
```
Accept (S7): script exists, runs, exits 0, output matches §7 contract.

```sh
git -C $WT add tools/validate_phase1.sh kernel/logs/ws4/closure/validate-sh.out
git -C $WT commit -m "closure step 7(F1): validate_phase1.sh + committed verdict output"
```

### S8 — Directive F (2/2): tools/validate_phase1.ps1 (PS 5.1) + identity gate

PS 5.1 constraints (binding): no `&&`/`||`/ternary/`??`; `$ErrorActionPreference='Stop'`;
use `[System.IO.File]::ReadAllLines/ReadAllText` with explicit UTF8 (evidence
files are ASCII/LF); `Get-FileHash -Algorithm SHA256` for MANIFEST; parse
`"<64-hex>␣␣./path"` lines manually (Split on first double-space); no
Select-String needed. Path strategy (verified): the worktree is on NTFS —
from Windows it is `C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os-phase1-integration`
(`/mnt/c` ⇔ `C:\`), no `\\wsl$` hop needed.
- CHECK-1/2/3: pure file reads + hashes + `git.exe rev-parse` executed in the
  MAIN repo dir `C:\Users\leo1l\.gemini\antigravity\scratch\veridian-os`
  (ordinary `.git` dir; seals are shared refs — resolves natively).
- CHECK-4: `git.exe -C C:\…\veridian-os-phase1-integration status --porcelain`
  FIRST (git.exe is confirmed reachable, 2.54.0.1). KNOWN RISK: the worktree's
  `.git` file contains a POSIX `/mnt/c/…` gitdir pointer that Windows git may
  not resolve. Fallback pinned before the committed run: invoke
  `wsl.exe -- git -C /mnt/c/… status --porcelain`. Test both now; hard-code
  the working mode in the committed script (determinism over tool preference).

```sh
PS=/mnt/c/WINDOWS/System32/WindowsPowerShell/v1.0/powershell.exe
"$PS" -NoProfile -ExecutionPolicy Bypass -File $WT/tools/validate_phase1.ps1 > /tmp/validate-ps1.out; echo "exit=$?"
install -m 644 /tmp/validate-ps1.out $CLOS/validate-ps1.out
diff $CLOS/validate-sh.out $CLOS/validate-ps1.out   # MUST be byte-identical
```
Accept (S8/F): ps1 exit code == sh exit code; outputs byte-identical
(including VERDICT line); PS 5.1 ran it (record `$PSVersionTable.PSVersion`
in the run transcript `$CLOS/validate-ps1-transcript.txt`, which MAY contain
host-specific lines — only the `.out` must be identical).

```sh
git -C $WT add tools/validate_phase1.ps1 kernel/logs/ws4/closure/validate-ps1.out kernel/logs/ws4/closure/validate-ps1-transcript.txt
git -C $WT commit -m "closure step 8(F2): validate_phase1.ps1 (PS 5.1) + committed verdict output + identical-verdict diff"
```

### S9 — Directive G: follow-up ledger

Write `$CLOS/LEDGER.md` with the table of §9 below — every row must carry:
ID, origin (file+section), description, disposition ∈ {CLOSED, RISK_ACCEPTED},
owner, risk statement, blocking-for-Phase-1 ∈ {NO, YES + justification},
expiry/review trigger. Rows: FU-1…FU-5 (REVIEW-I3B.md §6 items 1–5),
P1-DEADLINE-RACE, PROC-VIOL-1. Disposition decision rules per row are given
in §9; the executor applies them and records the evidence pointer. Any row
blocked on missing evidence becomes NARROW CORRECTION input, not a forced YES.

Accept (S9/G): 7 rows, all fields present; no row is blocking=YES;
P1-DEADLINE-RACE (if NON_BLOCKING) carries the explicit risk statement +
legacy-profile deprecation note; PROC-VIOL-1 present with owner=architect and
expiry=Phase 4 authorization.

```sh
git -C $WT add kernel/logs/ws4/closure/LEDGER.md
git -C $WT commit -m "closure step 9(G): follow-up ledger — REVIEW-I3B sec6 x5 + P1-DEADLINE-RACE + PROC-VIOL-1"
```

### S10 — Consolidated closure report + verdict recommendation

Write `$CLOS/CLOSURE.md`: directive-by-directive summary quoting the committed
artifacts (HASH-TABLE.md, boot-matrix.md, freeze-verify.out, manifest-check.out,
FUZZ-STATS.md, validate-sh/ps1.out + diff result, LEDGER.md), the verdict-path
computation, and the recommended verdict. Amend HASH-TABLE.md with the
frozen-branch head row if not done in S3.

Accept (S10): CLOSURE.md covers A–H each with pass/fail + artifact path;
recommendation is consistent with the recorded check results (no prose verdict
may contradict a recorded FAIL).

```sh
git -C $WT add kernel/logs/ws4/closure/CLOSURE.md kernel/logs/ws4/closure/HASH-TABLE.md
git -C $WT commit -m "closure step 10: CLOSURE.md — consolidated closure report and verdict recommendation"
```

### S11 — Directive H: ultrathink reviewer, APPROVED, final verdict

1. Re-run both validators at final HEAD (porcelain is clean at this moment;
   outputs to /tmp, then `cmp` against the committed copies — they must be
   identical, proving stability of the bundle):
   ```sh
   bash $WT/tools/validate_phase1.sh > /tmp/final-sh.out; e1=$?
   "$PS" -NoProfile -ExecutionPolicy Bypass -File $WT/tools/validate_phase1.ps1 > /tmp/final-ps1.out; e2=$?
   cmp /tmp/final-sh.out $CLOS/validate-sh.out && cmp /tmp/final-ps1.out $CLOS/validate-ps1.out && [ $e1 -eq 0 ] && [ $e2 -eq 0 ] && [ $e1 -eq $e2 ]
   ```
2. Invoke the reviewer agent with **ultrathink** in the task prompt; scope:
   this plan, all 12 commits (11 on phase1-integration + 1 on
   `frozen/phase4-inflight`), every artifact under `kernel/logs/ws4/closure/`,
   the ledger dispositions, and §11 acceptance table. Reviewer output:
   `$WT/REVIEW-CLOSURE.md`.
3. If APPROVED: write/refresh `.claude/APPROVED` (keep prior approvals'
   provenance noted inside), then commit:
   ```sh
   git -C $WT add REVIEW-CLOSURE.md .claude/APPROVED
   git -C $WT commit -m "closure step 11(H): ultrathink reviewer APPROVED — VERDICT: PHASE 1 CLOSED"
   ```
   If NOT approved: fix per REVIEW-CLOSURE.md, re-invoke reviewer (repeat step
   3 of the mandatory workflow); the commit message carries
   `VERDICT: NARROW CORRECTION` until a clean pass, then the CLOSED commit.
4. `.claude/APPROVED` MUST exist at the end (mandatory workflow).

---

## 5. Commit map

| # | Repo/branch | Message (exact) | Step |
|---|-------------|------------------|------|
| 1 | phase1-integration | `closure step 0: PLAN-CLOSURE.md — final closure bundle plan (directives A-H, verdict path)` | S0 |
| 2 | phase1-integration | `closure step 1(A): gate chain + seal integrity and provenance HASH-TABLE` | S1 |
| 3 | phase1-integration | `closure step 2(B): boot-matrix table + idemprofile verification vs sealed production sidecar` | S2 |
| 4 | MAIN (`frozen/phase4-inflight`, branched from `c63927e`) | `wip: preserve pre-closure Phase 4 in-flight work (unreviewed, frozen)` — EXACT, no trailers | S3 |
| 5 | phase1-integration | `closure step 3(C): MAIN WIP freeze evidence — preservation manifest + freeze-verify + PROC-VIOL-1 opened` | S3 |
| 6 | phase1-integration | `closure step 4(D): WS4 MANIFEST.sha256 full verification (105/105 OK)` | S4 |
| 7 | phase1-integration | `closure step 5(E1): MADT parse->normalize->freeze libFuzzer harness + seed corpus + 60s smoke` | S5 |
| 8 | phase1-integration | `closure step 6(E2): MADT fuzz campaign >=600s — stats, corpus, zero crashes` | S6 |
| 9 | phase1-integration | `closure step 7(F1): validate_phase1.sh + committed verdict output` | S7 |
| 10 | phase1-integration | `closure step 8(F2): validate_phase1.ps1 (PS 5.1) + committed verdict output + identical-verdict diff` | S8 |
| 11 | phase1-integration | `closure step 9(G): follow-up ledger — REVIEW-I3B sec6 x5 + P1-DEADLINE-RACE + PROC-VIOL-1` | S9 |
| 12 | phase1-integration | `closure step 10: CLOSURE.md — consolidated closure report and verdict recommendation` | S10 |
| 13 | phase1-integration | `closure step 11(H): ultrathink reviewer APPROVED — VERDICT: PHASE 1 CLOSED` | S11 |

Rules: one commit per step, nothing squashed, no step skipped; `master` never
touched except the branch-out in S3; `frozen/phase4-inflight` receives exactly
one commit ever (until Phase 4 authorization).

---

## 6. Evidence layout

```
kernel/logs/ws4/closure/
├── HASH-TABLE.md                 (A+D+C rows: expected vs observed, all MATCH)
├── gate-chain.out                (A raw probes)
├── boot-matrix.md                (B generated table 3/10/10 + semantics)
├── boot-matrix-gen.out           (B generator stdout)
├── idemprofile.out               (B production-sidecar field comparison)
├── wip-file-list.txt             (C 22 paths)
├── preservation-manifest.sha256  (C SHA-256 of all frozen bytes)
├── freeze-verify.out             (C porcelain 0 / HEAD unchanged / 1 commit / bad=0 + freeze rules)
├── manifest-check.out            (D sha256sum -c, 105 OK)
├── fuzz/
│   ├── seed-gen.txt              (E1 seed construction record)
│   ├── madt-smoke.log            (E1 60 s smoke)
│   ├── madt_normalize_run.log    (E2 full campaign raw)
│   └── FUZZ-STATS.md             (E2 runs/corpus/cov/crashes=0)
├── validate-sh.out               (F bash verdict, exit 0)
├── validate-ps1.out              (F PS 5.1 verdict, byte-identical to sh)
├── validate-ps1-transcript.txt   (F PS version + mode pin; host-specific ok)
├── LEDGER.md                     (G 7 rows)
└── CLOSURE.md                    (H-prep consolidated report + verdict)
```
Plus: `tools/closure_boot_matrix.sh`, `tools/validate_phase1.sh`,
`tools/validate_phase1.ps1`, the harness files under
`kernel/tests/r02bi3ar2-fuzz/`, `REVIEW-CLOSURE.md` at worktree root,
`.claude/APPROVED` updated. Sealed material under `kernel/logs/ws4/` outside
`closure/` is read-only for this bundle.

---

## 7. Validator design (F) — shared contract for sh and ps1

Check table (identical logic both languages):

| ID | Check | Pass condition |
|----|-------|----------------|
| 1a | sealed refs | `rev-parse refs/seals/r02b-i3b-head` == `4d69764b517be780ac1305c93c4fa8737abf8f5a` AND `refs/seals/r02b-i3ar2-evidence` == `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f` |
| 1b | gate objects | `cat-file -t` == `commit` for C6 `7a5230747049f353358a3bba05cba24b377db30d`, C7 `34822ca454b3580b170f0b48ac2f96b642e0e175`, REVIEW `1a91ceb104c8c0b7506672f744ea8ccfd12910dc` |
| 2 | MANIFEST | every one of the 105 lines `<sha256>␣␣./<path>` of `kernel/logs/ws4/MANIFEST.sha256` verifies against the file bytes (sha256sum -c / Get-FileHash) |
| 3a | matrix counts | exactly 3 smp1, 10 smp2, 10 smp4 runs with all three per-run files |
| 3b | smp1 semantics | every smp1 log: ≥1× whole token `[R02BI3B] smp=1 semantics BspOnly mask=0x1 zero AP targets`, ≥1× `[R02BI3AF0] BSP-only before INIT`, ≥1× `[R02BI1] topology frozen` line containing `compatibility=BspOnly`; classify file `CLASSIFICATION=BspOnly` |
| 3c | smp2 semantics | every smp2 log: exact line `[R02BI3AR2] final online mask mask=0x3 expected_aps=1` + ≥1 `Online commit completed` + ≥1 `AP deadline honored`; verify file `PASS: R2 Success aps=1 mask=0x3` |
| 3d | smp4 semantics | same with `mask=0xf expected_aps=3`, `aps=3` |
| 3e | sidecars | all 23 `runNN.cmd.txt`: `iter1_exit_status=124` AND `ws4_env_string` starts with `WS4-CANON-1\|` |
| 3f | verifier artifacts | all 23 classify/verify files carry PASS/BspOnly verdicts |
| 4 | porcelain | `git status --porcelain` in the worktree is empty (checked before the validator's own output enters the tree) |

Output contract (byte-identical between implementations):

```
VERIDIANOS PHASE 1 CLOSURE VALIDATOR
CHECK-1a sealed refs resolve: PASS
CHECK-1b gate-chain objects present: PASS
CHECK-2 manifest entries verified 105/105: PASS
CHECK-3a matrix run counts smp1=3 smp2=10 smp4=10: PASS
CHECK-3b smp1 BspOnly semantics 3/3: PASS
CHECK-3c smp2 Success aps=1 mask=0x3 10/10: PASS
CHECK-3d smp4 Success aps=3 mask=0xf 10/10: PASS
CHECK-3e sidecars exit124+env WS4-CANON-1 23/23: PASS
CHECK-3f verifier artifacts PASS 23/23: PASS
CHECK-4 worktree porcelain clean: PASS
VERDICT: PHASE 1 CLOSED
EXIT: 0
```

Any FAIL replaces PASS on its line, sets `VERDICT: NARROW CORRECTION`,
`EXIT: 1`, process exit code 1. Counts are computed, never hard-coded
(except the 105/23 denominators which are sealed facts; a count mismatch is a
FAIL of the corresponding check). No timestamps, no absolute paths in output.

---

## 8. Fuzz design (E) — summary

- Harness crate: existing `kernel/tests/r02bi3ar2-fuzz` (host-only, own
  workspace, `#![no_std]` model crate including production sources by path).
  E1 adds `madt.rs` by `#[path]` include + `heapless 0.8 default-features=false`.
  Production code is NOT copied or rewritten; the fuzz target mirrors the
  conversion loop of `r02bi1_freeze_topology` exactly.
- BSP id: input-derived (first 4 LE bytes) — strictly broader than production
  CPUID-derived single value; documented in target header + FUZZ-STATS.md.
- Build: `tools/fuzz-r02bi3ar2.sh` neutralized build-std path
  (`cd /tmp`, `--config 'unstable.build-std=[]'`, `CARGO_TARGET_DIR=$WT/target-r2-fuzz`,
  sancov+ASan RUSTFLAGS unchanged) — dedicated target dir per memory note.
- Campaign: `-max_total_time=600`, artifact prefix `$CLOS/fuzz/`, corpus dir
  committed. Acceptance: ≥5M runs OR ≥600 s (both recorded), crashes == 0,
  stats block complete (runs, exec/s, cov/ft, corpus files+bytes, new units).
- Existing R2 evidence (`kernel/logs/r02bi3ar2/fuzz/*`) untouched.

---

## 9. Ledger (G) — rows and disposition rules

Origin: REVIEW-I3B.md §6 (items 1–5, lines 237–248), PLAN.md (P1-DEADLINE-RACE
R1/WS5), directive C (PROC-VIOL-1).

| ID | Origin | Description | Disposition rule | Owner | Blocking? |
|----|--------|-------------|------------------|-------|-----------|
| FU-1 | §6.1 | "GATE C" citations in step13-boot-matrix.md/FINAL_AUDIT.txt refer to a gate absent from authoritative docs | CLOSED by errata: sealed files stay immutable; LEDGER records smp=1 BspOnly as implementer-declared classification with true basis (legacy compatibility gate at `selected_count()==1`) | architect | NO |
| FU-2 | §6.2 | smp=1 final-mask question for close-out matrix | CLOSED: WS4 matrix realized exactly `APs=0, final mask=0x1` (smp1 BspOnly 3/3, marker `mask=0x1`) — evidence: boot-matrix.md | architect | NO |
| FU-3 | §6.3 | R2 marker grammar vs handoff exact-marker block (D1) | CLOSED if boot-matrix whole-token anchors match the handoff block verbatim (verified in S2); else RISK_ACCEPTED with grammar-diff statement | architect | NO |
| FU-4 | §6.4 | Canonical Cargo.lock raw-SHA-1 vs git-blob explanation | CLOSED: explanation preserved in REVIEW-I3B.md §7 (archived at repo root + worktree) — cite it | architect | NO |
| FU-5 | §6.5 | Scenario-1/2/5 threaded races (D4) if host concurrency evidence reopens | RISK_ACCEPTED: close-out matrix did not reopen host concurrency; risk statement = races only observable under host-threaded model tests, kernel boot path single-threaded at freeze; review trigger = any concurrency rework | architect | NO |
| P1-DEADLINE-RACE | PLAN.md R1/WS5 | Deadline-boundary race observed on pre-R2 legacy profile (WS2 failed 4/5, 5/5 at 250 ms) | NON_BLOCKING RISK_ACCEPTED only with: (a) explicit risk statement — race is timing-boundary exposure of the legacy admission path, never reproduced on the modern `r02b-i3ar2-linearizable` profile (WS4 23/23 clean incl. `AP deadline honored` anchors); (b) legacy deprecation note — R2 `ApBootstrapControlR2` + I.3B freeze replace the legacy admission path; legacy profile retained for diagnostics only; (c) expiry: WS5 fix cycle (`ws5-p1-deadline-race`) or Phase 2 | architect | NO |
| PROC-VIOL-1 | directive C | "Phase 4 implementation work existed uncommitted on MAIN before Phase 1 closure." | Mandatory entry. NON_BLOCKING; risk statement = unreviewed work risked loss and broke gate hygiene; mitigated by `frozen/phase4-inflight` preservation + manifest; owner architect; expiry Phase 4 authorization | architect | NO |

Every row in the committed LEDGER.md must additionally carry the risk
statement text and the evidence pointer. Any YES in the Blocking column
forces NARROW CORRECTION.

---

## 10. Risk register

| # | Risk | Likelihood | Impact | Mitigation |
|---|------|-----------|--------|------------|
| R1 | PS 5.1 + git.exe cannot resolve the WSL worktree (`.git` file holds POSIX `/mnt/c/…` gitdir) | Medium | F fails | CHECK-1 runs git.exe in MAIN repo (ordinary `.git`, seals shared); CHECK-4 tests native `git.exe -C C:\…` first, pinned fallback `wsl.exe -- git -C /mnt/c/…`; mode hard-coded before the committed run |
| R2 | PS 5.1 language/encoding traps (`&&`, ternary, ANSI default encoding, CRLF) | Medium | script error ≠ FAIL verdict | PS 5.1-only constructs; `[System.IO.File]` UTF8 APIs; `$ErrorActionPreference='Stop'`; ASCII-only output; evidence files verified ASCII/LF |
| R3 | libFuzzer build of `madt.rs` in no_std model crate (heapless dep, host CPUID intrinsics) | Low | E1 blocked | Deps verified: only `heapless 0.8`; `#[allow(unused_unsafe)]` already host-aware; `#[cfg(test)]` excluded; heapless pin matches kernel exactly |
| R4 | Campaign exceeds tool timeout / exec/s collapses | Low–Medium | E2 starved | Background execution; directive OR-bound (600 s authoritative); precedent 99k exec/s; record both numbers |
| R5 | MANIFEST verification portability (path prefix `./`, hash line format) | Low | CHECK-2 divergence | Explicit parse contract `<64-hex>␣␣./path`; sha256sum -c vs Get-FileHash both byte-exact; byte-identical output diff is the gate |
| R6 | Generated dirs (`target-r2-fuzz/`) break porcelain 0 | Medium | CHECK-4 fails late | `.git/info/exclude` entry added in S5 pre-step; validator re-run at S11 proves stability |
| R7 | Validators disagree (counts, token matching) | Low–Medium | F fails | Single shared contract §7; both compute counts; `diff`/`cmp` gate at S8 and S11 |
| R8 | smp1 BspOnly marker ×2 per log misread as anomaly | Low | false FAIL | Documented: dual-path emission is deliberate (C5); validator uses ≥1 + records count |
| R9 | Idemprofile misclaim: production sidecar `features=r01e-tcb-pf-diagnostic` ≠ WS4 profile | Low (already spotted) | honesty defect | Envelope-only identity claim; feature delta explicitly recorded in boot-matrix.md + idemprofile.out; authority = frozen CANONICAL-ENV.md |
| R10 | Frozen branch discipline erodes later | Low | governance | Freeze rules text in freeze-verify.out + LEDGER PROC-VIOL-1 expiry binding to Phase 4 authorization |
| R11 | Heapless version drift between kernel and harness | Low | subtle behavior delta | Both pinned `0.8 default-features=false`; harness resolves its own lock — record resolved version in FUZZ-STATS.md |
| R12 | Reviewer finds a ledger disposition unsupported | Low | H loops | Disposition rules fixed here (§9); reviewer re-checks evidence pointers; loop = fix + re-review, never verdict edit |

---

## 11. Acceptance checks per directive (final table)

| Dir | Acceptance check (mechanical, artifact-bound) |
|-----|-----------------------------------------------|
| A | HASH-TABLE.md: all rows MATCH; gate-chain.out shows 3 commits, 2 seal hashes == §3, WS1/WS2-ANCESTOR-OK, generator+font sha256 == §3 |
| B | boot-matrix.md: 3/10/10 PASS with exact semantics rows; idemprofile.out: envelope MATCH + documented feature delta; exit-124 citation present |
| C | freeze-verify.out: MAIN porcelain 0, MAIN HEAD == c63927e…, rev-list count 1, commit message byte-exact, manifest bad=0; freeze rules + PROC-VIOL-1 recorded |
| D | manifest-check.out: 105 `: OK`, 0 FAILED |
| E | harness includes production sources by path (no rewrite); smoke 60 s clean; campaign ≥5M runs OR ≥600 s; FUZZ-STATS.md complete; crash artifacts == 0 |
| F | both scripts committed; both exit codes equal; validate-sh.out and validate-ps1.out byte-identical; VERDICT consistent with all checks; PS 5.1 transcript recorded; S11 re-run reproduces both |
| G | LEDGER.md: 7 rows fully populated; all non-blocking; P1-DEADLINE-RACE carries risk statement + legacy deprecation note; PROC-VIOL-1 owner/expiry correct |
| H | REVIEW-CLOSURE.md committed by ultrathink reviewer; `.claude/APPROVED` present; final commit message carries the VERDICT; S11 validator re-run `cmp` clean |

**Closure condition: every row above green at the same HEAD of
`phase1-integration`, with `frozen/phase4-inflight` holding exactly one commit
and `master` unchanged at `c63927e`.**

---

## 12. Governance / freeze rules (binding)

1. `frozen/phase4-inflight`: no further commits until Phase 4 authorized; no
   merge ever without architect approval; preservation artifact only.
2. No Phase 4 implementation until Phase 3 sealed.
3. Sealed evidence (`kernel/logs/ws4/*` outside `closure/`, seals, production
   sidecars) is read-only for this bundle.
4. No environment shopping (CANONICAL-ENV.md frozen fields are binding).
5. Mandatory workflow: one commit per step; ultrathink reviewer at the end;
   `.claude/APPROVED` required before declaring PHASE 1 CLOSED.

— end of PLAN-CLOSURE.md —
