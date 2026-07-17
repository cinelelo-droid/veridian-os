# R0.2B-I.3A-R2 — linearizable post-INIT admission contract

Status: **IN PROGRESS — implementation on branch `r02b-i3ar2-linearizable-admission`**

## Formal state

```text
R0.2B-I.3A-R:  REJECTED
R0.2B-I.3A-R2: IN PROGRESS
R0.2B-I.3A-F:  IMPLEMENTED — formal close-out pending
R0.2B-I.3A:    NOT CLOSED
R0.2B-I.3B:    NOT STARTED / blocked
```

Normative handoff:
`docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md`.

## Authority

Sole attempt authority is one packed `AtomicU64` in
`kernel/src/arch/x86_64/bootstrap_slot.rs`:

```text
bits [63:8] AttemptEpoch (56 bits)
bits [7:4]  ApAuthorityState
bits [3:0]  TerminalCause
```

Pure encode/decode/transition model:
`kernel/src/arch/x86_64/bootstrap_authority.rs`.

All authority mutations use CAS with:

```text
success: AcqRel
failure: Acquire
```

Static `AtomicU64::new(0)` is the only non-CAS write.

## Online semantics

```text
Online == OnlineCommitted
```

`OnlineAuthorized` is not Online. Normative A.1 ready/online masks and TLB
online membership publish only after `OnlineAuthorized`, via bounded helping
(≤3 effect transitions) to `OnlineCommitted`.

## Timeout

Deadline expiry authorizes a CAS race to `Quarantined(Timeout)` from an active
pre-authorization state. There is no intermediate `Failed` state and no
unconditional terminal store.

## Verifier

```text
tools/verify-r02b-i3ar2-log.sh
tools/test-verify-r02b-i3ar2-log.sh
tools/run-r02b-i3ar2-kvm.sh
```

Success requires exact `--expect-aps` and `--expect-mask`, ordered
arbitration → commit → mask → deadline-honored markers per logical/epoch, and
exactly one final online mask marker.

## Forbidden surface

Unchanged relative to the handoff: topology freeze, dense target list, ICR,
INIT/SIPI, trampoline payload layout, HPET calibration policy, TLB/scheduler
policy, I.LC, `Cargo.lock`, `.cargo/config.toml`. I.3B is not authorized.
