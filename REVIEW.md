# REVIEW.md — Phase 21, steps 21.1 + 21.2: concurrency contract + evidence build-out — INDEPENDENT REVIEW

**Verdict: APPROVED (step 21.1) and APPROVED (step 21.2)**

- Reviewer: independent reviewer pass (mandatory workflow step 3) —
  nothing from the implementer's own step-3 record (`b9bb4791`) was
  trusted; every claim below was re-derived against source, logs,
  sidecars, and live verifier runs.
- Date: 2026-09-13
- Branch: `hoplite/parion-f1e092d0`
- Commits under review:
  - `87ce176c` `phase21 21.1: R0_10_CONCURRENCY_CONTRACT.md —
    normative lock order + protocol inventory`
  - `4cbefd81` `phase21 21.2: R0.10 evidence build-out — host
    interleaving tests + TCG -smp fixtures; F-21-2-1 migration defect
    found`
  - `b9bb4791` `phase21 21.1/21.2: reviewer approval` — the
    implementer's own review record; its claims were treated as
    UNVERIFIED input and each was checked (all held; its three
    recorded corrections are genuine — verified below).
- Scope note: per-step approvals only. No phase-level or R0.10 gate
  claim is made or implied; 21.3 (adversarial audit) and closure
  still require their own reviews. **F-21-2-1 is an open product
  defect carried forward, not a closed item.**

## Findings

1. **R-21.2-4 — sidecar misstates the boot-smoke topology
   classification (CLOSED this pass).** The sidecar recorded
   "stable-topology reconciliation Match"; the committed log records
   `classification=CompatibleDifference`
   (`kernel/logs/r21-2/boot-smoke-smp2/logs/r21-2-tcg-smp2.log:151`),
   which still yields "topology reconciliation passed" (:152).
   Cosmetic but wrong enum name in an evidence record — corrected in
   the sidecar in this commit.
2. **R-21.1-2 — contract §1.1 CNODE_POOL row stale after the E60/E61
   amendment (CLOSED this pass).** The inventory cell listed
   acquisitions only "under CAP_SPACE (retype_into_slot) and
   `without_interrupts` regions", omitting the CDT-held and
   CAP_SPACE+THREADS-held acquisitions the same document added as
   E60/E61 (§3.1 line 174 already covered them). Corrected in the
   contract in this commit.
3. **R-21.1-3 — edge-table completeness remains unproven (CARRIED to
   21.3).** §3.2 is titled "Complete verified edge table", but E60/E61
   were caught only by 21.2's *runtime* monitor — the 21.1 lexical
   scanner missed transitive edges through helper methods
   (`cnode.get`/`remove`/`insert` under an outer guard). The monitor
   observes only exercised paths, so further undeclared edges may
   exist. Consistent with the prior record's own caveat (R-21.1-1:
   "the audit must not assume the table is complete"). For 21.3:
   audit the scanner's transitive closure against the amended table.

## Verification performed (independent re-derivation)

1. **Commit scope** — `git show 87ce176c --stat`: docs-only
   (contract +543, sidecar +97, ledger +1). `git show 4cbefd81
   --stat`: 48 files, all expected — runner `tools/run-r21-2-tcg.sh`,
   `scheduler.rs` +2 (feature-gated `AtomicU8` import only — the
   `r01c1-runtime-mpmc`-gated `R01C1_REMOTE_PHASE: AtomicU8` at :644
   confirms the feature could not have compiled at HEAD without it),
   `cnode.rs` +7 / `space.rs` +17 (`#[cfg(test)]` seams only),
   host-harness `lib.rs` (order monitor + EDIT serialization) and
   `r21_2.rs` (11 `#[test]` fns, counted), empty `syscall/.gitkeep`,
   six fixture roots (esp/ + logs/ only), sidecar, contract, ledger.
   Nothing unexpected.
2. **Host suite re-run** — `cd /tmp && RUST_MIN_STACK=8388608
   cargo +nightly-2026-09-02 test --manifest-path
   kernel/tests/r01a-host/Cargo.toml --locked` → **1200 passed /
   0 failed / 19 ignored + 19 doctests** (1 ignored doctest). Matches
   the claimed numbers exactly.
3. **Log integrity** — `sha256sum` on all seven committed logs matches
   the sibling `*.cmd.txt` `iter1_log_sha256` byte-for-byte
   (e03023f3…, 2922ab19…, c7e62193…, 32377724…, 0b28a605…,
   a28192c1…, 0e38f659…).
4. **Marker evidence** — r01c1 log: all ten `[R01C1]` markers present
   (queue init, single/multi producer, capacity, wraparound, multi
   consumer, remote producer cpu=3, real wakeup, remote consumer,
   runtime saturation). pi-selftest: all `[PI]` markers PASS.
   boot-smoke-smp2: `[R02A1]` AP startup barrier + topology
   reconciliation passed. r01c2 run1: passed markers then
   `#PF addr=RIP=0x600000002 err=0x10` mid-contention; rerun: passed
   markers through "bidirectional contention passed" then
   `#PF addr=0x8001001b RIP=0xffffffff806c8080`. Neither r01c2 log
   contains "timeout rollback passed" or "all SMP ownership tests
   passed" (grep empty).
5. **Verifiers re-run (Windows powershell.exe via WSL interop)** —
   `verify-r01d-log.ps1 -LogPath <runtime> -TimeoutLog <timeout>` →
   exit 0, "verifier passed: normal acknowledged lifecycle plus
   terminal no-reclaim timeout" (one verdict over both logs — the
   prior record's corrected phrasing is accurate).
   `verify-r01c2-log.ps1` on the rerun log → exit 1, missing exactly
   `timeout rollback passed` and `all SMP ownership tests passed`.
6. **F-21-2-1 mechanism re-derived — it holds.** `enqueue_remote_ready`
   publishes at `scheduler.rs:1863` inside `reschedule_current_inner`
   before `do_switch_inner` (:1875) and long before the deferred
   register save `Context::switch_to` (:3702 in `execute_switch`,
   :3579). `switch_out_pending` is set at :1994 — after publish — and
   cleared at :3538-3539 in `clear_last_switched_out` (:3521; also
   :1894 on same-CPU re-pick). It is consulted ONLY in the
   `delete_thread` gates (:3072, :3124) — never in `pick_next_inner`
   (runnable test :1756 is `state == Ready && !is_migrating`) nor in
   `drain_push_mailbox`'s delivery check (:1425-1450, which clears
   `is_migrating` at :1442). A destination CPU can therefore pick and
   `switch_to` a thread whose save is still pending. Symbol-level
   confirmation of the contract's crash characterization: `nm` on the
   run's own `veridian-kernel` puts `THREADS` at 0xffffffff806c1600
   and `CORE_QUEUES` at 0xffffffff806b4b18 inside `.data`
   (0xffffffff80131000–0xffffffff8081e000) — rerun RIP
   0xffffffff806c8080 lands inside the THREADS array region, as
   claimed.
7. **E60/E61 edges real and blocking** — `revoke_cap_in_slot` holds
   the `cdt` guard (space.rs:3484, dropped :3539) across the
   cnode-slot sweep (:3497-3538 → `cnode.get`/`remove` →
   `CNODE_POOL.lock()`, cnode.rs:189/197); `object_referenced{,_valid}`
   same pattern (:5848/:5883); `ipc_deposit_and_commit`'s receiver
   `insert` (:3738 → cnode.rs:181) runs under held CAP_SPACE +
   THREADS[peer]. `CNODE_POOL` is private to cap/cnode.rs (:30).
   Contract edge table now has 61 sequential rows E1–E61 (59 at 21.1 —
   the ledger's "59-edge" phrasing is historically accurate).
8. **Contract consistency** — §4.2 F-21-2-1 block present with the
   corrected line refs (1863/1994/3521-3539/1403,1425-1450/1750-1758 —
   all verified); §6 names concrete tests/fixtures per row and is
   honest (LIFE-1 admits the r01c2 fixture FAILS overall; XCPU-2 notes
   rollback is runtime-untested); §7 keeps the ≤4-CPU freeze and the
   I.3B class-(d) rows.
9. **"First-ever full execution" claim holds** — prior evidence
   `kernel/logs/r02bi3ar2/production/r01c2-smp-migration/logs/
   r02bi3ar2-smp4.log` contains exactly one `[R01C2]` line ("fixture
   registered", :123) and its `.cmd.txt` has no `init_features` — the
   composed fixture never ran end-to-end before this step.
10. **Boundaries** — no SMP-maturity claim anywhere; XCPU-7/L-IRQ-1
    stay class (d) under the I.3B HOLD; the runner script header
    itself disclaims contention claims; every fixture `.cmd.txt`
    carries the "not a multi-AP contention claim" note.
11. **Hygiene** — no secrets in the diff; `.gitkeep` is 0 bytes and is
    genuinely required (Rust resolves the `#[path]` inside the inline
    `pub mod syscall {}` at lib.rs:6328-6329 relative to
    `src/syscall/`); `target/` under each evidence root is gitignored
    (`.gitignore:1`, zero tracked files); `git status --porcelain`
    clean.

## Carried items (not waived, tracked into 21.3)

- **F-21-2-1 (OPEN product defect):** remote-ready publish precedes
  the deferred switch-out save; destination acceptance/pickup lacks a
  save-completion gate. Reproduced twice under TCG `-smp 4`,
  race-dependent crash sites. Fix belongs to 21.3+ corrective work
  (gate destination delivery on save completion — set the flag before
  publish + defer drain while set, or drive publish from the
  post-save path).
- **R-21.1-3:** edge-table completeness unproven — lexical scanner
  demonstrably misses transitive edges; runtime monitor coverage is
  path-limited. 21.3 must not treat §3.2 as closed.
- **XCPU-7 / L-IRQ-1 / hardware quiesce** — class (d), I.3B HOLD.
- **r01c2 verifier** remains FAILING until F-21-2-1 is resolved and
  the fixture re-run.

## Conclusion

Step 21.1 is CONFORMANT: the contract is complete in structure and
source-verified in content; its one substantive gap (missed
CDT/THREADS→CNODE_POOL edges) was caught by 21.2's own
instrumentation and amended per the contract's discovered-edge rule.

Step 21.2 is CONFORMANT as an evidence step: every §6 row names
concrete evidence or an explicit (d); the host suite is green; TCG
fixtures ran with recorded commands/hashes; verifier outcomes —
including the honest FAIL that surfaced F-21-2-1 — were reproduced
independently.

The implementer's prior step-3 record (`b9bb4791`) was re-verified
claim-by-claim and found accurate, including its three in-pass
corrections (F-21-2-1 line refs, toolchain label, verifier phrasing).
This pass supersedes it as the independent step-3 review; the prior
entries are demoted to the provenance block in `.claude/APPROVED`.

`REVIEW.md` verdicts recorded; `.claude/APPROVED` updated with
step-scoped independent-review entries for 21.1 and 21.2.
Implementation may proceed to step 21.3 (adversarial audit), which
must carry F-21-2-1 and R-21.1-3.

Verdict: **APPROVED** (step 21.1) and **APPROVED** (step 21.2)

APPROVED
