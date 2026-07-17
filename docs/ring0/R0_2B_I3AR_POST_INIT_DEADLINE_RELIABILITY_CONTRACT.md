# R0.2B-I.3A-R — post-INIT architectural deadline reliability contract

Status: **IMPLEMENTED (pending Codex review)**

## Scope

Corrects post-INIT reliability of I.3A/I.3A-F waits and Online publication
ordering. Does not implement I.3B, does not change dense target lists,
`legacy_boot_cpu_count`, ICR destinations, or HPET calibration.

## Root findings

1. Each stage wait creates its own deadline via `deadline_after` at wait entry.
2. Final Acquire after expiry is mandatory (implemented in `wait_for_ap_stage`).
3. Pre-corrective A.1 path published ready/online masks and `OnlinePublished`
   **before** the I.2 `SchedulerReady → Online` CAS.

## Correct Online transaction (I.2 path)

```text
SchedulerReady CAS
→ sti
→ OnlineAttempted
→ Online CAS
→ only if accepted:
     A.1 ready/online masks + OnlinePublished
     TLB/CPU-online registration
→ else LateTransitionRejected / OnlineCasRejected (no side effects)
```

## Terminal containment

`fail_terminal` Release-publishes Failed/Quarantined. Late AP CAS against live
expected stages fails. Masks and TLB registration do not run after rejection.

## Trace feature

`r02b-i3ar-deadline-trace`: static bounded records, dump after Success or terminal.
