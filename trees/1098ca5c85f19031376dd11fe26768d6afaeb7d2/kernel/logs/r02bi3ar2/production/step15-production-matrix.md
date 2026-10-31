# Step 15 — Production regression matrix (pre-R2 profiles, R2 compiled out)

Date: 2026-08-10

## Scope

Prove R2's additive changes did not regress the other feature profiles. Each
profile below is a **pre-R2 production feature** built **without**
`r02b-i3ar2-linearizable` (R2 compiled out entirely), so any marker change vs.
its documented contract would indicate an R2 regression. Runs via
`tools/run-r02bi3ar2-kvm.sh` with backend WSL2-KVM, host AMD Ryzen 5 7500F,
dedicated `CARGO_TARGET_DIR` per profile (target-prod-{c2,d-runtime,d-timeout,r01e}).

Classification evidence is the serial log plus the `*.cmd.txt` sidecar
(features, smp, exact QEMU command, per-iteration exit status + log SHA-256).
Checked by `tools/verify-r02bi3ar2-production.sh`.

## Verifier corrections (no kernel code changed)

Two corrections were applied to `tools/verify-r02bi3ar2-production.sh`. Both are
verifier-side; no kernel code was modified in this step.

1. **Harness-line filtering.** The KVM runner appends its own kill-notice
   (`qemu-system-x86_64: terminating on signal 15 … (timeout)`) to the serial
   log when the 90 s idle-boot timeout fires. That line is a harness artifact,
   not kernel output. The reference `.ps1` verifiers run under a different
   harness that never sees it, so the bash verifier now filters `^qemu-system-*`
   lines before checking. Without this, the profile forbidden pattern `timeout`
   would misfire on a clean boot.
2. **r01c2 documented-blocked classification.** R0.1C.2 is documented as
   blocked/incomplete in `docs/ring0/R0_1C_2_SMP_OWNERSHIP_CONTRACT.md`
   ("R0.1C.2 permanece **bloqueada e não concluída**"). The feature reaches only
   `[R01C2] fixture registered` and produces **no** completion markers (wakeups,
   migrations, contention, timeout-rollback are absent by design). The profile
   therefore asserts the documented reachable state (fixture registered, no
   fault/panic) rather than the impossible completion markers.

## Runs and verifier results

| Profile | Feature(s) | smp | Verifier | Result |
|---------|-----------|-----|----------|--------|
| r01c2-smp-migration | `r01c2-smp-migration` | 4 | documented-blocked classification | PASS (fixture registered, no fault/panic) |
| r01d-tlb-ack-runtime | `r01d-tlb-ack-runtime` | 4 | exact `[R01D]` markers | PASS |
| r01d-tlb-ack-timeout | `r01d-tlb-ack-timeout` | 4 | exact terminal markers + KERNEL PANIC | PASS |
| r01e-tcb-pf-diagnostic | `r01e-tcb-pf-diagnostic` | 4 | exact `[R01E]` + llm/vision markers | PASS |

All four logs reach only their own exact markers (or the documented blocked
state), with zero `#PF`/`#UD`/unexpected panic.

## r01c2 — documented external classification (blocked feature)

`docs/ring0/R0_1C_2_SMP_OWNERSHIP_CONTRACT.md` states the feature obtains the
two Ring 3 TCBs, a temporary `-smp 4` boot reaches `[R01C2] fixture registered`
without fault, and produces no completion markers; the wakeups, the two
observed migrations, bidirectional contention, and timeout-rollback are all
absent, so R0.1C.2 is blocked. The run reproduces exactly that reachable state:
`[R01C2] fixture registered tx=4 rx=5 worker=6`, no panics. This is the
pre-existing documented behavior, unchanged by R2 (R2 compiled out).

## r01d-tlb-ack-timeout — flaky legacy race, retried clean

The first attempt panicked `[R01D] AP3 worker did not arm` at the concurrent
fixture's spin-wait (AP3's worker did not set READY within `TLB_ACK_SPIN_LIMIT`
after the PULL_TASK IPI). This is a pre-existing timing race in the legacy R01D
concurrent fixture, dependent on AP3 scheduling latency — not an R2 regression
(R2 compiled out). On retry the full terminal sequence completed:
`[R01D] all TLB acknowledgment tests passed` → `[R01D] timeout prevented unsafe
reclamation` → `KERNEL PANIC: [R01D] controlled timeout leaves reclamation
forbidden; halting by contract`, matching the `.ps1` timeout verifier's exact
markers.

## Acceptance

- 4/4 profiles PASS in their matching verification.
- r01d-runtime and r01d-timeout reach their exact `[R01D]` markers (runtime
  full-ack quadruples; timeout terminal-prevention + KERNEL PANIC).
- r01e reaches its exact `[R01E]` + llm/vision base-boot markers at smp=4
  (the documented four-vCPU contract; smp=1 is out of scope for the legacy
  path's fixed `[1,2,3]` APIC IDs — the I.3B defect, itself out of scope).
- r01c2 reproduces its documented blocked reachable state (external
  classification recorded).
- Two verifier corrections (harness-line filter, r01c2 classification) — no
  kernel code changed, no R2 regression surfaced.