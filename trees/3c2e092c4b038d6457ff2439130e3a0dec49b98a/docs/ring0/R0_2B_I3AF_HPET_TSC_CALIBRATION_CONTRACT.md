# R0.2B-I.3A-F — HPET temporary calibration of invariant TSC

Status: **CLOSED** (feature `r02b-i3af-hpet-tsc-calibration`)

Closure is specific: I.3A is CLOSED via I.3A-F on the WSL/KVM backend. The
isolated CPUID-only I.3A profile remains BLOCKED-EXTERNAL there because CPUID
0x15/0x16 are absent. The separate historical `LegacyBootstrapDeadline` timeout
is tracked by R0.2B-I.LD and is not evidence against this calibration contract.

The later current-tip `PerCpuInitialized` production timeout is not a
calibration-source regression: HPET calibration and restore complete first. It
is owned by the separate I.3A-R post-INIT reliability corrective, which must
revalidate terminal containment and production runtime evidence before I.3B;
it does not reopen CPUID priority, HPET calibration arithmetic, or F.0E.

## Goal

Publish `BootstrapClock::InvariantTsc` with a measured frequency when CPUID
leaves 0x15 and 0x16 are genuinely absent. HPET is only a temporary reference;
there is no `HpetClock`.

## Selection order (immutable)

1. Require TSC (CPUID.01H:EDX[4])
2. Require invariant TSC (CPUID.80000007H:EDX[8])
3. CPUID 0x15 if present and valid → `TscFrequencyOrigin::Cpuid15`
4. Else CPUID 0x16 if present and valid → `TscFrequencyOrigin::Cpuid16`
5. Else both absent → temporary HPET calibration → `HpetCalibrated`
6. Else reject BSP-only before INIT

HPET **must not** repair a present-but-malformed leaf, zero denominator,
overflow, or 0x15/0x16 divergence.

## F.0E integration

Calibration runs inside `run_with_temporarily_enabled`:

1. snapshot / quiesce / watchdog ready
2. enable + enable readback
3. consumer samples only (no HPET writes)
4. sole restore via `f0e_restore_once`
5. frequency is final **only** after `RestoreReadbackPassed`

## Algorithm

| Constant | Value |
| --- | --- |
| `CALIBRATION_SAMPLE_COUNT` | 5 |
| `CALIBRATION_WINDOW_US` | 10_000 |
| `CALIBRATION_WATCHDOG_US` | 100_000 |
| `MAX_SAMPLE_DEVIATION_PPM` | 10_000 (1%) |
| `MIN_TSC_FREQUENCY_HZ` | 1_000_000 |
| `MAX_TSC_FREQUENCY_HZ` | 20_000_000_000 |

Per window: PM deadline; bracketed `lfence;rdtsc` / HPET / `lfence;rdtsc` with
midpoint TSC; wait until HPET delta ≥ target ticks or watchdog expires.

```
target_hpet_ticks = ceil(window_us × 1e9 / period_fs)
hpet_elapsed_fs   = delta_hpet × period_fs
tsc_hz            = round_nearest_ties_up(delta_tsc × 1e15 / hpet_elapsed_fs)
```

Final frequency is the **median** of all samples. No silent outlier removal.
Stability: every sample within 1% of the median (ppm check, u128).

## Terminals

| Outcome | State |
| --- | --- |
| CPUID 0x15 | `Cpuid15Final` |
| CPUID 0x16 | `Cpuid16Final` |
| HPET + restore verified | `HpetCalibratedFinal` |
| fail pre-enable | `PreInitRejectedNoWrite` |
| fail post-enable + restore OK | `PreInitRejectedRestored` |
| restore unproven | `PreInitRejectedRestoreUnproven` |

Only the three Final states allow INIT.

## KVM expectation (WSL)

invariant TSC present; CPUID 0x15/0x16 absent; HPET calibrated; restore before
first INIT; normal BSP/AP bootstrap continues (no F.0E isolation halt).
