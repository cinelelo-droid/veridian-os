# REVIEW.md — Phase 21, steps 21.1 + 21.2: concurrency contract + evidence build-out — REVIEW

**Verdict: APPROVED (step 21.1) and APPROVED (step 21.2)**

- Reviewer: Devin (reviewer pass — mandatory workflow step 3)
- Date: 2026-09-13
- Branch: `hoplite/parion-f1e092d0`
- Commits under review:
  - `87ce176c` `phase21 21.1: R0_10_CONCURRENCY_CONTRACT.md —
    normative lock order + protocol inventory`
  - `4cbefd81` `phase21 21.2: R0.10 evidence build-out — host
    interleaving tests + TCG -smp fixtures; F-21-2-1 migration defect
    found`
- Scope note: per-step approvals only. 21.1 covers the contract
  document; 21.2 covers the evidence build-out. No phase-level or
  R0.10 gate claim is made or implied; 21.3 (adversarial audit) and
  closure still require their own reviews. **F-21-2-1 is an open
  product defect carried forward, not a closed item.**

## Findings

1. **R-21.1-1 — edge-table completeness claim was imperfect (CLOSED
   in `4cbefd8`).** 21.1's 59-edge verified table missed the real
   production edges `CDT → CNODE_POOL` and `THREADS[i] → CNODE_POOL`
   (cnode `get`/`insert`/`remove` under held `CDT` in
   `revoke_cap_in_slot`/`object_referenced_valid`, space.rs:3484-3539,
   5848-5899; receiver `insert` under CAP_SPACE+THREADS in
   `ipc_deposit_and_commit`, space.rs:3729-3738). The 21.2 host
   lock-edge monitor caught them on real harness paths; the contract
   was amended in the same commit as E60/E61, honoring the contract's
   own discovered-edge rule. Order-consistent: CNODE_POOL remains a
   pure sink. Noted for 21.3: the audit must not assume the table is
   complete just because the scanner ran — the monitor's runtime
   instrumentation found what the lexical pass missed.
2. **R-21.2-1 — F-21-2-1 line references drifted (CLOSED this
   pass).** Contract §4.2 cited `enqueue_remote_ready` at :1861,
   `switch_out_pending` set at :1992, clear at :3538; actual: :1863,
   :1994, and clear inside `clear_last_switched_out` (:3521, clear
   statement :3539). Corrected in contract + sidecar.
3. **R-21.2-2 — toolchain label wrong (CLOSED this pass).** Sidecar
   and ledger recorded `cargo +1.100.0`; no such toolchain exists on
   this host. Actual pin: `nightly-2026-09-02`. Corrected and the
   suite re-verified under it.
4. **R-21.2-3 — verifier invocation shape misstated (CLOSED this
   pass).** Ledger said `verify-r01d-log.ps1` PASS ×2; the script
   takes `-LogPath` + mandatory `-TimeoutLog` and emits ONE verdict
   covering both logs. Re-ran and corrected the phrasing in ledger +
   sidecar.

## Verification performed (independent re-derivation)

1. **21.1 commit scope** — `git show 87ce176 --stat`: contract doc
   (+543), sidecar (+97), ledger row (+1). Docs-only, nothing else.
   Contract has all 7 promised sections; committed table = 59 edges.
2. **Inventory counts** — `grep "static.*Mutex" kernel/src -r` = 27,
   matching the contract claim. Per-object `Vcpu.latch`, MPMC queues,
   atomics, `static mut`, `spin::Once` all present in §1.
3. **E60/E61 sites re-read** — `revoke_cap_in_slot` holds `cdt` guard
   across the cnode-slot sweep (space.rs:3484-3539);
   `object_referenced_valid` iterates `cnode.get` under `CDT`
   (5848-5899); `ipc_deposit_and_commit` inserts into the receiver
   cnode under CAP_SPACE+THREADS (3729-3738). Both edges real,
   blocking, leafward-consistent.
4. **21.2 commit scope** — 48 files: 6 fixture roots (esp + cmd.txt +
   force-added .log, matching the r20-2 convention), sidecar, harness
   (monitor + EDIT serialization + r21_2.rs 1017 lines), cfg(test)
   seams (cnode.rs +7, space.rs +17, compile only under the host
   facade — kernel `cargo check` never builds them), AtomicU8 import
   fix, runner script. `.claude/APPROVED` correctly NOT included.
5. **Host suite re-run** — `cd /tmp && RUST_MIN_STACK=8388608
   cargo +nightly-2026-09-02 test --manifest-path
   kernel/tests/r01a-host/Cargo.toml --locked` → **1200 passed /
   0 failed / 19 ignored + 19 doctests** (baseline 1189 → +11 r21_2).
6. **TCG log contents vs claims** — all seven `.log` SHA-256s match
   the `.cmd.txt` sidecars byte-for-byte. r01c1 log contains all 10
   `[R01C1]` markers including remote producer/consumer + real wakeup
   + saturation. PI log: all 7 `[PI]` markers PASS. smp2 boot: AP1
   full stage sequence + topology reconciliation Match.
7. **Verifiers re-run (Windows powershell.exe via WSL interop)** —
   `verify-r01d-log.ps1 -LogPath <runtime> -TimeoutLog <timeout>` →
   "verifier passed: normal acknowledged lifecycle plus terminal
   no-reclaim timeout". `verify-r01c2-log.ps1` on the rerun log →
   FAIL, missing exactly `timeout rollback passed` and `all SMP
   ownership tests passed`. Both outcomes match the sidecar.
8. **F-21-2-1 mechanism re-derived, not trusted** —
   `switch_out_pending` appears only at tcb.rs:210/408 (field+init),
   scheduler.rs:1894/1994 (bookkeeping), :3072/:3124 (deletion-safety
   gates, AUD-055), :3538-3539 (clear), sched/mod.rs:137/152 (test
   helpers). **No use in `pick_next_inner` or `drain_push_mailbox`** —
   destination pickup genuinely lacks a save-completion gate. Publish
   precedes save: `enqueue_remote_ready` at :1863 runs before the
   deferred `switch_to` save; flag set at :1994 (after publish).
   Both fault signatures present in committed logs: run 1
   `#PF addr=RIP=0x600000002` (a live message_id), run 2
   `#PF addr=0x8001001b RIP=0xffffffff806c8080` (.data/THREADS region)
   after "bidirectional contention passed".
9. **"First-ever full execution" claim** — prior evidence
   `kernel/logs/r02bi3ar2/production/r01c2-smp-migration/logs/
   r02bi3ar2-smp4.log` contains ONLY `fixture registered tx=4 rx=5
   worker=6`; init's protocol loop is `r01c2-runtime`-gated and no
   prior run enabled it. Claim holds.
10. **Boundaries** — contract §7: no SMP-maturity claim, ≤4-CPU
    freeze, XCPU-7/L-IRQ-1 stay class (d) under I.3B HOLD; sidecar
    repeats "TCG proves markers, not contention freedom". Honest.
11. **Hygiene** — `.gitkeep` placeholder fix is minimal and matches
    the latent `#[path]` resolution requirement; no secrets in the
    commit; evidence roots contain only esp/ + logs/ (build `target/`
    gitignored).

## Carried items (not waived, tracked into 21.3)

- **F-21-2-1 (OPEN product defect):** remote-ready publish precedes
  the deferred switch-out save; destination acceptance/pickup lacks a
  save-completion gate. Reproduced twice, race-dependent crash sites.
  Fix belongs to 21.3+ corrective work (gate destination delivery on
  save completion — set flag before publish + defer drain while set,
  or drive publish from the post-save path).
- **XCPU-7 / L-IRQ-1 / hardware quiesce** — class (d), I.3B HOLD.
- **r01c2 verifier** remains FAILING until F-21-2-1 is resolved and
  the fixture re-run.

## Conclusion

Step 21.1 is CONFORMANT: the contract is complete, structured, and
source-verified; the one missed edge class was caught by 21.2's own
instrumentation and amended per the contract's rule.

Step 21.2 is CONFORMANT as an evidence step: every §6 row now names
concrete evidence or an explicit (d); the host suite is green; TCG
fixtures ran with recorded commands/hashes; verifier outcomes were
reproduced independently — including the honest FAIL that surfaced
F-21-2-1. The defect is recorded in the contract and carried to 21.3
rather than hidden or patched out-of-step.

`REVIEW.md` verdicts recorded; `.claude/APPROVED` updated with
step-scoped entries for 21.1 and 21.2. Implementation may proceed to
step 21.3 (adversarial audit), which must carry F-21-2-1.
