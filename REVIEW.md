# REVIEW.md — R0.2B-I.3A-R2 (linearizable post-INIT admission and terminalization)

Reviewer: Claude (reviewer agent, ultrathink pass)
Date: 2026-08-10
Worktree: /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-i3ar2-wt
Branch: r02b-i3ar2-linearizable (reviewed implementation HEAD f411ed2; evidence CODE_HEAD 541437d)
Plan: /mnt/c/Users/leo1l/PLAN.md (18-step authority); sole architectural authority:
docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md

## Verdict: PASS

All 18 plan steps are committed one-step-per-commit with the exact planned messages;
every non-negotiable constraint held; the I.3B prohibition held verbatim; closure
criteria 1–13 have supporting committed evidence, re-verified independently below;
the forbidden-surface audit reproduces exactly; the worktree is clean. Seven minor
deviations were found (section 4); none defeats a closure criterion or a
non-negotiable constraint. `.claude/APPROVED` created.

## 1. Method (independent re-verification, not trust in evidence prose)

Everything below was re-executed or re-derived by the reviewer from the repository
state on 2026-08-10:

- git lineage, per-commit file scoping, numstat, forbidden-surface diffs.
- `bash tools/test-verify-r02bi3ar2-log.sh` → **16 passed, 0 failed** (exit 0).
- `bash tools/test-verify-r02bi3af-log.sh` → **14 passed, 0 failed** (exit 0).
- Host harness (config-move guard, `cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml -- --test-threads=1`) → **217 passed; 0 failed**.
- R2 verifier re-run over all committed matrix logs: smp=2 r1..r3 Success
  (aps=1 mask=0x3) **3/3 PASS**; smp=4 r1..r3 Success (aps=3 mask=0xf) **3/3 PASS**.
- R2 verifier re-run over all 8 fault logs in their modes → **8/8 PASS**
  (timeout-after-sipi/SipiSent, timeout-before-rust/TrampolineEntered,
  timeout-before-online/SchedulerReady, 3× helping Success, late-ap PostInitTerminal,
  calibration-unstable PreInitRejectedRestored).
- Adversarial verifier probes: wrong mask (0x7 vs 0x3) rejected; wrong AP count
  rejected; terminal log rejected as Success. No `|| true` in any R2 tool; the three
  `set +e` sites in the verifier are scoped status-capture patterns with immediate
  `set -e` restore.
- `tools/verify-r02bi3ar2-production.sh` re-run: r01c2 PASS, r01d-runtime PASS,
  r01d-timeout PASS, r01e-tcb-pf-diagnostic PASS → **4/4**.
- Kernel builds forced from committed sources (touched smp.rs/bootstrap_slot.rs,
  dedicated CARGO_TARGET_DIR): `r02b-i3ar2-linearizable` EXIT 0;
  `r02b-i3af-hpet-tsc-calibration` (legacy twin) EXIT 0;
  `r02b-i3ar2-fi-late-ap-after-terminal` EXIT 0.
- Cargo.lock: HEAD blob `5149b7970df5edac241e01e4471823c911858c56` (ls-tree) and raw
  file SHA-1 `d291d35ef35e085433ab5c6cdf1d147ab817bc6f` (sha1sum) — both canonical.
- Step 3 classification citations spot-checked against
  diag/smp2-run2/logs/r02bi3af-smp2.log (lines match CLASSIFICATION.md verbatim).
- Diag citations, cmd.txt sidecar fields (backend/host/cpu_model/load_avg/repeat/
  per-iteration exit + sha256/timestamps) verified on matrix/fault/production runs.
- Fuzz evidence: run.log `Done 59402644 runs in 601 second(s)`,
  op_sequence_run.log `Done 5292933 runs in 606 second(s)`, both DONE, no crashes.
- git status --short empty; branch r02b-i3ar2-linearizable; 18 commits in range,
  every commit single-parent (linear); rejected commits 4cd4569/0e85ec0 NOT ancestors.

## 2. Requirement findings

### 2.1 All 18 steps committed, one per step, exact messages — PASS

a8e8285 (Step 1 handoff; parent c63927e verified), 33f70e5 (S2 baseline),
9d9a58a (S3 diag), 3f93675 (S4 word+classifiers), dbfda0a (S5 control),
89d84dc (S6 features), c8fc3d9 (S7 BSP), ae916db (S8 AP), cbb009f (S9 runner),
94b8c6d (S10 verifier), c1e3ca9 (S11 suite), 02e31a3 (S12 fuzz), fd30773 (S13 matrix),
b7eed7a (S14 faults), 2e3ed31 (S15 production), 5b9630c (S16 static), 5dec113
(S17 docs), f411ed2 (S18 final audit). All commit messages match PLAN.md verbatim.
Per-commit file lists are scoped to each step's files (evidence pathspecs explicit;
no commit spans unrelated areas — consistent with explicit-pathspec discipline;
no `git add -A` fingerprint).

### 2.2 Non-negotiable constraints — PASS

- **250 ms not increased**: smp.rs diff is 785 insertions / **0 deletions** — no
  existing constant could have changed. New R2 constant
  `AP_AUTHORIZE_TIMEOUT = BootstrapDuration::from_micros(250_000)` (cfg-gated R2),
  final stage target moved Online→OnlineAuthorized at unchanged duration. Legacy
  `AP_ONLINE_TIMEOUT` (250 ms) intact. fi-only `R2_LATE_AP_DELAY_TICKS = 2e9` is the
  declared shortcut S4, not a deadline.
- **Explicit pathspecs**: per-commit scoping in 2.1; nothing suggests `-A`/`.` adds.
- **No plain root `cargo test`**: host harness runs recorded and reproduced via
  `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` (own `[workspace]`
  crate) with the build-std root config moved aside and restored. NOTE: the plan's
  named wrapper `tools/verify-r01a-host.sh` has never been committed anywhere; it
  exists only as an UNTRACKED main-tree file (verified). Its content is exactly the
  config-move guard the implementer reproduced, so the reproduction is faithful.
  Fuzz builds used a neutral-directory resolution for the build-std conflict
  (documented in step12). r01a-host pulls the REAL kernel bootstrap_slot.rs via
  `#[path]` (lib.rs:176) — models/fuzz exercise production types, not copies.
- **Main-tree audit-tests work NOT committed**: none of the audit-test files
  (syscall/audit_tests.rs, run-audit-tests-kvm.sh, idt.rs, interrupts.rs, syscall*,
  main.rs, tcb.rs, KERNEL_INVARIANTS.md, UNSAFE_INVENTORY.md, KNOWN_LIMITATIONS.md,
  diag/audit-tests features) appears in the R2 diff; the main tree still carries
  them uncommitted (verified via `git -C MAIN status`). The Step 2
  `r01a-host/src/{acpi,cap,ipc}/.gitkeep` files are EMPTY (0 bytes) and required by
  the c63927e baseline itself (nested `#[path]` resolution needs the parent dirs;
  pre-existing NOTE at lib.rs:2692 documents this). They carry no content.

### 2.3 I.3B constraint held VERBATIM — PASS

- R2 `boot_aps` keeps the dense compatibility list: `for cpu_id in 1..legacy_boot_cpu_count`
  with comment "Dense 1..count boot list (R2 never materializes targets from topology)".
- No FrozenCpuTopology consumer added for target materialization; `r02bi1_topology()`
  used only for the pre-existing identity resolution, as in legacy.
- ICR writes (`lapic_write(0x310, expected_apic_id << 24)`), INIT/SIPI values/order
  (`0x00004500`, `0x00004600 | 0x08` twice), trampoline copy to 0x8000, payload/CR3
  layout: replicated byte-for-byte in the R2 path; legacy originals untouched
  (0 deletions in smp.rs).
- Grep of the full R2 diff finds exactly one I.3B mention: the comment "I.3B is out
  of scope". No authorization text.
- docs/ring0/RING0_ROADMAP.md: "## R0.2B-I.3B (NOT STARTED / not authorized)" with
  entry gate "B — blocked" unchanged. Handoff formal state: "R0.2B-I.3B: NOT STARTED
  / blocked". Step 17 diff confined to status lines of the R/R2 sections.

### 2.4 Closure criteria 1–13 — PASS (with recorded reservations on 10 and 12)

| # | Criterion | Evidence (committed) | Reviewer re-verification |
|---|-----------|----------------------|--------------------------|
| 1 | one CAS authority arbitrates timeout vs progress | bootstrap_slot.rs `arbitrate_deadline_expiry`; smp.rs R2 stage waits | code read; host s08/s09/s10; fault terminals 3/3 PASS |
| 2 | no unconditional terminal store | `fail_terminal` absent on R2 control (grep + code read); quarantine only via exact CAS | host r2_no_terminal_word_without_successful_cas; terminal logs show single-CAS markers |
| 3 | linearizable terminal/authorization | single packed-word CAS decisions; host scenarios | s08/s09/s10 + threaded races; matrix 6/6 |
| 4 | Online == OnlineCommitted | R2 transaction order; verifier Success contract | verifier re-run; r2_success_predicate_requires_onlinecommitted |
| 5 | no global effect before authorization | AP local prep precedes OnlineAuthorized CAS; effects in commit chain | code read; synthetic fixture 10 rejects effect-before-auth |
| 6 | bounded idempotent helping | `help_commit_chain` cap 6 (panic on exceed); idempotency audit comment | host s13 + threaded_commit_duplicate_effects; KVM helping runs 3/3 Success |
| 7 | no trace in normative Success | R2 feature built without trace; step13 feature set only | feature tree diff checked |
| 8 | zero serial I/O in critical paths | poll loops pure spin_loop; all serial_println post-decision | full smp.rs R2 diff read; no prints between deadline_after and arbitration or inside effect closures |
| 9 | verifier validates exact AP count + mask | verify-r02bi3ar2-log.sh whole-token mask, per-AP quadruple | adversarial probes (wrong mask/count rejected); 16/16 fixtures |
| 10 | smp=1/2/4 ×3 pass or proved classification | step13-boot-matrix.md + 9 logs + sidecars | smp=2/4 6/6 re-verified PASS; smp=1 3× clean BspOnly (see D2) |
| 11 | terminal faults: no late effect/reuse/next AP | step14 + logs | re-verified: 0 Online-effect markers in all 4 terminal logs; exactly one late-rejection in late-ap; verifier PostInitTerminal rejects Online-after-terminal |
| 12 | production exact markers | step15 + logs + verify-r02bi3ar2-production.sh | 4/4 re-verified PASS (r01c2 = documented-blocked reachable state; contract doc verified: "R0.1C.2 permanece bloqueada e não concluída") |
| 13 | canonical lock + forbidden surface | step16 static matrix | fully reproduced in section 2.5 |

### 2.5 Forbidden-surface audit — PASS (reproduced)

- `git diff c63927e..HEAD -- Cargo.lock .cargo` → empty. HEAD Cargo.lock blob
  `5149b797…` and raw SHA-1 `d291d35e…` both match the audited baseline.
- `kernel/src/mm/tlb.rs`, `kernel/src/sched/**`, `smp_bootstrap_model.rs`,
  `bootstrap_deadline.rs` → empty diff vs c63927e.
- `kernel/src/arch/x86_64/smp.rs` → **785 insertions, 0 deletions**; all R2 code in
  `#[cfg(feature = "r02b-i3ar2-linearizable")]` blocks; legacy twins gated
  `#[cfg(not(feature = "r02b-i3ar2-linearizable"))]`, bodies byte-identical.
- `bootstrap_slot.rs` 733/0 (additive below I.2 items); `r01a-host/src/lib.rs`
  654/0; `kernel/Cargo.toml` 12/0 (exactly the five planned features, no dependency
  changes).
- `git diff --check` (plain, per plan wording) clean; source-scoped range check
  clean (only the committed serial-log artifacts contain trailing whitespace/CR —
  inherent to QEMU serial capture).

### 2.6 Worktree state — PASS

`git status --short` empty; branch `r02b-i3ar2-linearizable`; history strictly
linear (18 single-parent commits over c63927e); rejected commits 4cd4569/0e85ec0
are not ancestors of HEAD.

## 3. Architecture conformance (code read of the full R2 diff)

bootstrap_slot.rs R2 authority matches plan §4.1–4.6: 15-state enum (no `Failed`;
`CommitPoisoned` reserved/unreachable), 4-value TerminalCause, 56/4/4 bit layout,
`word==0 == (0, Empty, None)`, exact ownership table, AcqRel-success/Acquire-
failure on every CAS, owner validation before CAS with CAS-failure reclassification,
`quarantine_active` restricted to active pre-authorization states with non-None
cause, bounded arbitration (reclassification bound; CAS is the decision; never
creates deadlines/INIT/SIPI), `help_commit_chain` cap 6 with panic proof-obligation,
slot reuse only from `(0,Empty,0)|(e,OnlineCommitted,0)`, `observed_epoch`
diagnostic-only, no `fail_terminal`. smp.rs R2 paths match §4.6–4.7 transaction
order (local prep → sti → authorization CAS → A.1 effects → TLB effects → commit;
BSP helper instance; post-decision markers; diag printed only post-decision; fi
spins at the planned locations including TSC-based late-AP delay).

## 4. Deviations found (minor; none defeats a closure criterion)

D1 — **Marker format deviates from the handoff's "Exact post-decision markers".**
Implementation emits `logical_id=/apic_id=/attempt_epoch=/clock=` instead of
`logical=<n> epoch=<e>`; the per-AP `online mask updated` marker lacks the
handoff's `mask=<hex>` field; `late AP transition rejected` lacks `epoch=<e>`.
Disclosed in step10-verifier.md ("Verifier marker grammar (R2)"), and the
normative `final online mask mask=<hex> expected_aps=<n>` anchor IS exact; the
verifier/fixtures/logs are self-consistent and strict. Cosmetic/diagnostic; no
weakening. Recommended: reconcile the grammar with the handoff text (or record the
grammar as the R2 contract) at close-out.

D2 — **smp=1 was not verified in Success mode** (plan Step 13: `--mode Success
--expect-aps 0 --expect-mask 0x1`). The R2 `boot_aps` BspOnly early-return (a
byte-faithful replica of the legacy gate at c63927e) emits no final-mask marker, so
Success mode could not pass; the implementer classified smp=1 ×3 as clean BspOnly
(3 logs: zero AP/terminal/panic markers) and invoked closure criterion 10's
classification alternative. This is defensible (with zero APs the admission
machinery is vacuous; behavior is the pre-existing I.LC/I.1 gate, forbidden
surface), but the evidence cites a **"plan's GATE C"/"Step 3/10 GATE C" that does
not exist** in PLAN.md, the handoff, or any step evidence — an attribution error
that must be corrected in the record. Also note the handoff future-matrix line
"smp=1 → APs=0, final mask=0x1" remains unmet by R2's BspOnly path.

D3 — **step16 evidence needed the canonical Cargo.lock hash-domain explanation.**
`d291d35e…` is the raw file SHA-1 (sha1sum), distinct from the git blob id by
construction. Both canonical values were re-verified and match; the seal record
states their separate domains explicitly.

D4 — **Plan Step 5's literal "real two-threaded races for scenarios 1, 2, 5" were
not implemented as such.** Threaded races exist for other operations
(first-publish, busy-republish, BSP-advance, commit-help duplication) and the
scenario semantics are covered by scripted single-threaded interleavings over the
real control (s08/s09/s10/s12/s13/s14) plus classifier tests, per the plan's own
shortcut S10 (scripted primary, races auxiliary). Scenario 3's CAS-failure
TargetWon reclassification is exercised only at classifier level; scenario 5's
concurrent-advance-during-arbitration has no race test. Residual coverage gap is
small (structural single-CAS argument + KVM fault evidence) but real.

D5 — **`tools/verify-r01a-host.sh` was never committed** (plan referenced it; it
exists only untracked in the main tree). The implementer's documented manual guard
is behaviorally identical (verified against the main-tree script). The empty
`.gitkeep` placeholders in Step 2 are required by the baseline's nested `#[path]`
resolution and carry no content.

D6 — **`.gitignore` edits** (15 added lines across steps 3/12/13/14/15/16) sit
outside the plan's exhaustively-worded permitted surface. They are instrumental
(base `.gitignore` ignores `*.log`; the exceptions admit the committed evidence and
exclude R2 target dirs), scoped strictly to R2 paths, and touch no forbidden
surface. `tools/fuzz-r02bi3ar2.sh` is likewise beyond the enumerated tool list but
squarely "R2-specific runner" in spirit. Recorded, not blocking.

D7 — **r01e production run used the pre-existing feature `r01e-tcb-pf-diagnostic`**
where the plan table said "<no extra features> (R0.1E base boot)". The exact-marker
contract comes from verify-r01e-log.ps1, whose markers require that feature; R2 was
compiled out of the run. Interpretive deviation; recorded.

## 5. Cross-checks on honesty of the evidence record

- FINAL_AUDIT.txt claims all reproduce (217/217 host; 16/16 synthetic; 6/6 Successmatrix; 8/8 faults; 4/4 production; 785/0 smp.rs; clean status; commit list).
- The two mid-stream verifier corrections (per-AP epoch in Step 13; calibration-
cascade marker permission in Step 14) are disclosed in the step docs, align the
verifier with plan §4.8's own per-AP epoch wording and the I.3A-F contract
respectively, and do not weaken Success mode (re-verified by adversarial probes).
- The Step 14 harness build-isolation race (shared CARGO_TARGET_DIR) is disclosed
and corrected with dedicated target dirs; rerun evidence is what's committed.
- r01d-tlb-ack-timeout first-attempt flake (pre-existing legacy race, R2 compiled
out) is disclosed with the clean retry committed.

## 6. Required follow-ups (non-blocking for this approval)

1. Correct the "GATE C" citations in step13-boot-matrix.md/FINAL_AUDIT.txt (the
   gate does not exist in any authoritative document), or record smp=1 BspOnly as
   an implementer-declared classification with its true basis (legacy
   compatibility gate at selected_count()==1).
2. Decide the smp=1 final-mask question for the formal close-out matrix (handoff
   future matrix expects `APs=0, final mask=0x1`).
3. Reconcile the R2 marker grammar with the handoff's exact-marker block (D1).
4. Preserve the canonical Cargo.lock raw-SHA-1 versus git-blob explanation in the step16 evidence (D3).
5. Consider adding the scenario-1/2/5 threaded races (D4) if the formal close-out
   matrix reopens host concurrency evidence.

Approved this day on the basis of sections 1–3: the R2 implementation is faithful to the handoff architecture, the non-negotiable constraints held, I.3B remains blocked and untouched, and every closure criterion has committed, independently re-verified evidence.


## 7. Evidence seal follow-up

The evidence-only seal is bound to CODE_HEAD `541437dcb3bdd3384e03feb369cc2d25f03424b0`.
It adds raw command transcripts, SHA-256/Git-object manifests, and approval metadata
only. It does not modify kernel logic, timeout constants, `Cargo.lock`, `.cargo/`,
`smp.rs`, `bootstrap_slot.rs`, or any forbidden surface. The canonical Cargo.lock
record is: the first value is the raw file SHA-1; the second value is the git blob
object ID. They differ by git's "blob <size>\0" prefix and are both canonical in
their respective domains.

---

# R0.2B-I.3B review record (2026-08-11)

Scope: `r02b-i3b-logical-topology` (commits ad8789e..aa3a19c + C5), diff vs
sealed `552c5e7`. Reviewer: ultrathink deepseek-flash.

## Outcome: APPROVED (code-level) — no bugs found

- R2 `boot_aps`: gate replaced by `frozen_ap_targets` materialization; boot
  list bounded (<=3 targets, `boot_buf[4]` cannot overflow); smp=1 early
  return with explicit semantics marker.
- Non-R2 modern path converted; bare profile -> BSP-only (deliberate
  fail-closed change, mandated by fixed-target removal).
- AP topology-epoch validation placed before the first AP CAS in both paths;
  `r02bi1_topology()` AP read is safe (immutable post-freeze; comment added).
- `freeze_with_cardinality` semantics correct (`selected_count ==
  min(cardinality, MAX_CPUS)`); stricter-than-baseline cases documented in
  MANIFEST.md section 2 (deliberate).
- MADT `InconsistentCpuEntry` rejection deterministic and fail-closed.
- Host coverage: 8 model tests + 1 madt inline test (smp=1 semantics,
  firmware IDs, dense regression anchor, cardinality match/mismatch/cap,
  epoch validation, inconsistent rejection).
- Scheduler/TLB ordering contract preserved: `help_commit_chain`
  (OnlineAuthorized -> A1EffectsPublished -> TlbEffectsPublished ->
  OnlineCommitted) and publish closures untouched. Deadlines unchanged.

## Reviewer follow-ups (all addressed)

1. Non-R2 modern path now emits the explicit smp=1 BspOnly log + early return
   (consistency with R2 path) — fixed in C5.
2. Deliberate behavior changes documented in MANIFEST.md section 2.
3. `r02bi1_legacy_compatibility` retained as public API (model/diagnostic)
   — noted in MANIFEST.md.
4. AP-side lock-free guarantee comment added in C5.
