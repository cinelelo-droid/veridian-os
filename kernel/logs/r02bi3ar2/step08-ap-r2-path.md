# Step 8 — AP R2 path: authorization transaction and bounded commit helping

Date: 2026-08-07

## Scope

`kernel/src/arch/x86_64/smp.rs` gains the R2 `ap_start_64_rust` (gated by
`r02b-i3ar2-linearizable`). The pre-R2 `ap_start_64_rust` becomes the
`#[cfg(not(feature = "r02b-i3ar2-linearizable"))]` twin, moved but byte-unmodified
(verified: `git diff 33f70e5 -- smp.rs` shows 0 deletions, 785 insertions across
Steps 7+8; the legacy AP path is unchanged).

## Build results (all EXIT 0)

Base + R2 + all fault-injection sub-features and their matrix combinations:

- `--features r02b-i3ar2-linearizable` => EXIT 0
- `--features r02b-i3ar2-fi-ap-pause-after-authorization` => EXIT 0
- `--features r02b-i3ar2-fi-ap-pause-after-a1-effects` => EXIT 0
- `--features r02b-i3ar2-fi-ap-pause-after-tlb-effects` => EXIT 0
- `--features r02b-i3ar2-fi-late-ap-after-terminal` => EXIT 0
- `--features r02b-i3af-hpet-tsc-calibration` (legacy) => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-after-sipi` => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-before-rust` => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i3a-fi-timeout-before-online` => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i2-fi-timeout` => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i2-fi-stale-epoch` => EXIT 0
- `--features r02b-i3ar2-linearizable,r02b-i2-fi-apic-mismatch` => EXIT 0

## Implementation notes

1. `ap_start_64_rust` reads the payload, validates it and the AP identity against
   `AP_BOOTSTRAP_CONTROL_R2` (mirrors `observe_ap` but splits the two AP CASes so
   fault-injection spins slot between). On validation/CAS failure it emits
   `late AP transition rejected … observed=<state>` exactly once (in the
   diverging `r2_ap_late_reject` helper), then quiet halts — no panic, no
   terminal store, no effects.
2. Fault-injection placements under R2:
   - `r02b-i3a-fi-timeout-after-sipi`: spin before `SipiSent -> TrampolineEntered`.
   - `r02b-i3a-fi-timeout-before-rust`: spin after `TrampolineEntered`, before
     `TrampolineEntered -> RustEntered`.
   - `r02b-i3a-fi-timeout-before-online`: spin after `SchedulerReady` + `sti`,
     before `SchedulerReady -> OnlineAuthorized`.
   - `r02b-i3ar2-fi-ap-pause-after-authorization`: spin after the successful
     `OnlineAuthorized` CAS.
   - `r02b-i3ar2-fi-ap-pause-after-a1-effects`: partial chain to
     `A1EffectsPublished`, then spin (BSP helper completes the rest).
   - `r02b-i3ar2-fi-ap-pause-after-tlb-effects`: partial chain to
     `TlbEffectsPublished`, then spin.
   - `r02b-i3ar2-fi-late-ap-after-terminal`: ~2 s TSC delay (R2_LATE_AP_DELAY_TICKS)
     before payload validation; the AP's later CAS is rejected with one marker.
3. AP local private preparation before authorization publishes nothing global:
   PAT, FPU, syscall init, TSS, GDT, IDT load; CAS `RustEntered -> PerCpuInitialized`;
   LAPIC enable; `setup_local_timer`; `init_ap_idle`; CAS
   `PerCpuInitialized -> SchedulerReady`; `sti` (interrupt-capable before
   authorization). `register_online_cpu` is NOT called here — moved to the TLB
   effect closure in the commit chain.
4. CAS `SchedulerReady -> OnlineAuthorized` (epoch from payload). On rejection:
   one marker, quiet halt.
5. AP instance of the bounded commit chain: A.1 no-I/O ready+online `fetch_or`
   publisher; CAS `A1EffectsPublished`; TLB `register_online_cpu` effect; CAS
   `TlbEffectsPublished`; CAS `OnlineCommitted`. Under the fi-pause-after-*
   fixtures a partial chain + spin proves BSP mid-chain helping.
6. AP observes `OnlineCommitted` (Acquire) then enters `ap_idle_loop`. Bounded
   6-iteration cap lives in `help_commit_chain`; exceeding it panics
   (CommitPoisoned-unreachability proof obligation).
7. Idempotency audit comment committed at the transaction site (A.1 `fetch_or`
   idempotent; TLB `register_online_cpu` idempotent given pre-validated logical ID
   and PML4; any future non-idempotent effect stops for architecture review).

## Inspection checklist (Step 8 acceptance)

- Zero `serial_println!` between the CASes on the AP path (verified: the R2
  `ap_start_64_rust` body contains no `serial_println`; the only marker is in the
  diverging `r2_ap_late_reject` helper).
- Rejection path emits exactly one line then spins.
- TLB/scheduler policies unmodified: `register_online_cpu` call-site moved into
  the commit-chain effect closure; the call itself is unchanged.
- Legacy (`not(r02b-i3ar2-linearizable)`) AP path byte-identical to the pre-R2
  behavior (0 deletions vs baseline).