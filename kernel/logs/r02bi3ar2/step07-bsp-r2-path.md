# Step 7 — BSP R2 path: linearizable stage arbitration and post-decision markers

Date: 2026-08-07

## Scope

`kernel/src/arch/x86_64/smp.rs` gains the R2 `boot_aps` (gated by
`r02b-i3ar2-linearizable`). The pre-R2 `boot_aps` becomes the
`#[cfg(not(feature = "r02b-i3ar2-linearizable"))]` twin, moved but byte-unmodified
(verified: `git diff 33f70e5 -- smp.rs` shows 0 deletions, 495 insertions; the
legacy body is unchanged).

## Build results (all EXIT 0)

- `CARGO_TARGET_DIR=$WT/target-r2 cargo build -p veridian-kernel --target x86_64-unknown-none --features r02b-i3ar2-linearizable`
  => EXIT 0 (189 warnings, all pre-existing dead-code; no unused-import warnings)
- `--features r02b-i3ar2-fi-ap-pause-after-authorization` => EXIT 0
- `--features r02b-i3ar2-fi-ap-pause-after-a1-effects` => EXIT 0
- `--features r02b-i3ar2-fi-ap-pause-after-tlb-effects` => EXIT 0
- `--features r02b-i3ar2-fi-late-ap-after-terminal` => EXIT 0
- `--features r02b-i3af-hpet-tsc-calibration` (legacy twin) => EXIT 0

## Implementation notes

1. `boot_aps` uses `AP_BOOTSTRAP_CONTROL_R2` (prepare/advance/observe/reuse) and
   the same five stage durations — TrampolineEntered 50 ms, RustEntered 50 ms,
   PerCpuInitialized 250 ms, SchedulerReady 250 ms, OnlineAuthorized 250 ms. The
   final target is `OnlineAuthorized` (not `Online`); `AP_AUTHORIZE_TIMEOUT` is
   250 ms (no duration increased).
2. Fixed-size stack `R2AttemptDiag` per attempt: frequency_hz, per-stage
   start/deadline/final TSC, durations, last epoch-state word, arbitration
   result, final progress. Printed only after `OnlineCommitted` or terminal.
3. Stage wait: pure `spin_loop` polling on Acquire word loads until expired or
   `>= target`; on expiry `arbitrate_deadline_expiry`; typed result handled:
   `TargetWon` -> proceed (or commit after final stage); `TimeoutWon` /
   `AlreadyTerminal` / `StaleEpoch` / `WrongState` -> emit `BSP terminal
   arbitration won`, print diag, panic terminal (no next AP, no slot reuse).
4. After final-stage `TargetWon`: emit `AP Online arbitration won`; run
   `help_commit_chain` (BSP instance; A.1 ready+online `fetch_or` publisher +
   TLB `register_online_cpu` effect). On `Err` (a concurrent AP helper is
   completing the chain) the BSP polls until `OnlineCommitted` — the effects are
   idempotent and the slot, once `OnlineAuthorized`, cannot regress to terminal.
   On `OnlineCommitted`: emit `Online commit completed`, `online mask updated`,
   `AP deadline honored target=OnlineAuthorized`, then next AP.
5. After the loop: emit `final online mask mask=<hex> expected_aps=<n>`
   (success path only).
6. R02A1 per-stage serial notes are suppressed in R2 hot paths; the A.1
   started-mask `fetch_or` in the INIT phase and ready+online `fetch_or` in the
   commit publisher are no-I/O.

## Inspection checklist (Step 7 acceptance)

- No `serial_println!` between `deadline_after` and the `arbitrate_deadline_expiry`
  call in the stage loop (only `diag` memory writes + `spin_loop`).
- No `serial_println!` between the INIT-phase CASes (`advance_bsp` calls are
  separated by `lapic_write` + `wait_bootstrap_duration`, both serial-free).
- No `serial_println!` inside the `help_commit_chain` effect closures
  (`publish_a1` / `publish_tlb`).
- Every R2 `serial_println!` is post-decision.