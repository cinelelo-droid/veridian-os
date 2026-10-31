# R0.2B-I.3A-R2 — linearizable post-INIT admission and terminalization

Status: **CLOSED — formal close-out review 2026-09-07 (PLAN-PHASE11 11.5)**

This is the architectural handoff for a future implementation in a separate
worktree. It implements no runtime code and does not authorize I.3B.

## Formal state

```text
R0.2B-I.3A-R:  REJECTED
R0.2B-I.3A-R2: CLOSED — formal close-out review 2026-09-07
R0.2B-I.3A-F:  IMPLEMENTED — formal close-out pending
R0.2B-I.3A:    NOT CLOSED
R0.2B-I.3B:    NOT STARTED / blocked
```

Commits `4cd4569` and `0e85ec0` are rejected negative evidence. They must not
be integrated, cherry-picked, or used as a functional base.

## Audited baseline

```text
branch: master
HEAD:   c63927e9c89fafd6459b513454129693ce4eff02

Cargo.lock Git blob:
5149b7970df5edac241e01e4471823c911858c56

Cargo.lock raw SHA-1:
d291d35ef35e085433ab5c6cdf1d147ab817bc6f
```

Preserve this pre-existing worktree state:

```text
 M .cargo/config.toml
?? docs/ring0/R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_HANDOFF.md
```

## Confirmed negative evidence

1. A final isolated Acquire load can accept `Online` after expiry.
2. A load cannot establish whether publication preceded the deadline.
3. `ApBootstrapControl::fail_terminal` performs unconditional `Failed` and
   `Quarantined` stores and can overwrite concurrent `Online`.
4. The rejected implementation behaved differently with and without trace.
5. It performed serial I/O in waits and in the Online transaction.
6. Its trace did not prove partial-read or late-writer safety.
7. Its verifier accepted `--expected-mask` without validating it.
8. No-trace `smp=2` still expired at `PerCpuInitialized`.
9. Its earlier green matrix is non-normative.

## Current code authority

The current I.2 authority is
`kernel/src/arch/x86_64/bootstrap_slot.rs`:

- `ApBootstrapState`;
- `ApBootstrapControl` and its epoch/state/failure fields;
- `prepare_and_publish`;
- `advance_bsp`, `advance_ap`, and `observe_ap`;
- `fail_terminal`.

Runtime integration is in `kernel/src/arch/x86_64/smp.rs`:

- `state_reached` and `wait_for_ap_stage`;
- `boot_aps` and `ap_start_64_rust`;
- `r02a1_publish_scheduler_ready` and A.1 masks/stages;
- calls to `mm::tlb::register_online_cpu`;
- AP acknowledgement, next-AP iteration, and terminal paths.

`bootstrap_slot.rs` must become the sole authority for epoch-tagged progress,
deadline arbitration, terminalization, and late-transition classification.
`smp.rs` may execute effects only after typed authorization returned by that
authority.

## One epoch-state CAS authority

R2 replaces independently decided epoch and state with one CAS-comparable
`EpochStateWord`. The selected representation is an `AtomicU64` containing a
non-zero monotonically increasing 56-bit `AttemptEpoch`, a 4-bit state, and a
4-bit terminal-cause field. State, epoch, and any winning terminal cause are
therefore published by the same CAS. The decoded epoch remains the integral
epoch in the payload. Exhaustion is checked and terminal; epochs never wrap or
repeat. This narrows only the unreachable numeric capacity, not the epoch
contract: every accepted attempt still has a unique increasing integral epoch,
and exhaustion remains fail-closed.

If review refuses the 56-bit checked bound, implementation requires a separate
approved lock-free wide-CAS prerequisite. It must not silently use two mutable
authority words.

Conceptual states:

```text
Empty
Prepared
Published
InitSent
SipiSent
TrampolineEntered
RustEntered
PerCpuInitialized
SchedulerReady
OnlineAuthorized
A1EffectsPublished
TlbEffectsPublished
OnlineCommitted
Quarantined
CommitPoisoned
```

`Failed` is not a transient state. A terminal cause is a distinct typed field
inside the same authority word and is meaningful only for a terminal state.
`published_epoch()` decodes the authority. `observed_epoch` may remain a
diagnostic, never progression permission.

Only an exact CAS from `OnlineCommitted(old_epoch)` may prepare a strictly
greater epoch. A terminal epoch is never reusable.

## Linearization points and ordering

Every post-INIT transition uses:

```text
CAS EpochState(expected_epoch, exact_predecessor)
 -> EpochState(expected_epoch, exact_successor)
```

Normative linearization points are:

- AP progress: its successful predecessor/successor CAS;
- Online authorization: `SchedulerReady -> OnlineAuthorized` CAS;
- Online completion: `TlbEffectsPublished -> OnlineCommitted` CAS;
- timeout: active pre-authorization state to `Quarantined` CAS;
- slot reuse: `OnlineCommitted(old_epoch) -> Prepared(new_epoch)` CAS.

All authority CAS operations use:

```text
success: AcqRel
failure: Acquire
```

Acquire observes predecessor publication; Release publishes initialization or
terminal cause associated with the successor. A weaker choice needs a separate
proof and is outside this handoff.

## Conditional BSP/AP progression

The future API requires epoch plus exact transition, conceptually:

```rust
fn advance_ap(
    &self,
    expected_epoch: AttemptEpoch,
    predecessor: ApBootState,
    successor: ApBootState,
) -> Result<AdvanceAccepted, AdvanceRejected>;
```

Audit and convert every state progression associated with INIT and later.
BSP ownership covers:

```text
Published -> InitSent
InitSent -> SipiSent
```

AP ownership covers:

```text
SipiSent -> TrampolineEntered
TrampolineEntered -> RustEntered
RustEntered -> PerCpuInitialized
PerCpuInitialized -> SchedulerReady
SchedulerReady -> OnlineAuthorized
```

Each exact CAS validates epoch, predecessor, active attempt, and non-terminal
state. Stale epoch, terminal, or wrong state returns before any associated side
effect. No AP path directly stores the state.

## Linearizable expiry helper

Remove the isolated final Acquire as an acceptance criterion. Expiry calls a
typed helper resembling:

```rust
fn arbitrate_deadline_expiry(
    control: &ApBootstrapControl,
    expected_epoch: AttemptEpoch,
    target: ApBootState,
) -> DeadlineArbitration;

enum DeadlineArbitration {
    TargetWon { observed: ApBootState },
    TimeoutWon { previous: ApBootState },
    AlreadyTerminal { state: ApBootState },
    StaleEpoch,
    WrongState { observed: ApBootState },
}
```

The helper:

1. Acquire-loads the epoch-state word.
2. Rejects a different epoch.
3. Returns `TargetWon` when target or a legal successor already linearized.
4. Returns `AlreadyTerminal` for terminal state.
5. For a legal active state below target, attempts an exact CAS to the same
   epoch with state `Quarantined` and cause `Timeout`.
6. CAS success means `TimeoutWon`.
7. CAS failure classifies the exact word returned by the CAS.
8. Reclassification is bounded by the finite monotonic transitions to target,
   using an explicit bound rather than an open retry loop.
9. It never creates a deadline, restarts 250 ms, sends INIT/SIPI, or prepares a
   new attempt.

The global CAS order is the decision:

```text
AP target CAS first
 -> BSP terminal CAS fails or observes target
 -> AP wins

BSP terminal CAS first
 -> later AP CAS observes Quarantined and fails
 -> BSP wins; zero Online effects
```

The initial load is only a classifier/optimization. R2 never infers a historic
cross-core store time.

## Terminal CAS policy

R2 selects preferred policy A:

```text
active pre-authorization state -> Quarantined
```

This is one epoch/state/cause AcqRel CAS. There is no intermediate `Failed`
state, second state store, or separately racing cause store. The winning CAS
publishes `Quarantined` and `TerminalCause::Timeout` together; a losing CAS
publishes neither.

Other terminal causes use the same typed mechanism. No terminal helper may
overwrite `OnlineAuthorized`, Online effect states, `OnlineCommitted`, another
epoch, or an existing terminal. `CommitPoisoned` is reserved for a fatal,
proved-impossible post-authorization invariant break; it is not an ordinary
timeout and never authorizes reuse.

## Exact meaning of Online

R2 chooses completion semantics:

```text
Online == OnlineCommitted == all normative Online effects are published
```

`OnlineAuthorized` is a distinct narrow ownership state. It is not Online,
does not satisfy BSP Success or A.1 reconciliation, and does not authorize the
next AP.

The 250 ms Online-stage deadline arbitrates target `OnlineAuthorized`. If the
BSP wins, no Online effects occur. If AP authorization wins, commit becomes
irrevocable and a bounded, wait-free, idempotent AP/BSP helper completes it.
There is no new 250 ms window and no unbounded commit poll.

## Online effect transaction

Before authorization, AP completes local private preparation: PAT, FPU,
syscall, TSS, GDT, IDT, LAPIC, local timer, `scheduler::init_ap_idle`, and local
interrupt enable. None publishes A.1, scheduler, or TLB membership. AP must be
interrupt-capable before `OnlineAuthorized` so BSP-helped TLB admission cannot
admit a CPU unable to take a pending IPI.

Unique transaction order:

1. AP CAS `SchedulerReady -> OnlineAuthorized`.
2. AP or BSP publishes the idempotent A.1 effect set.
3. Helper CAS `OnlineAuthorized -> A1EffectsPublished`.
4. AP or BSP publishes the idempotent TLB effect set.
5. Helper CAS `A1EffectsPublished -> TlbEffectsPublished`.
6. AP or BSP CAS `TlbEffectsPublished -> OnlineCommitted`.
7. BSP Acquire-observes matching `OnlineCommitted`, emits markers, then and
   only then begins the next AP.
8. AP observes `OnlineCommitted` and enters `ap_idle_loop`.

| Effect | Pre-authorization | Commit role | Idempotent | Reversible | Owner/helper |
| --- | --- | --- | --- | --- | --- |
| A.1 ready stage/mask | prohibited | `A1EffectsPublished` | yes | rollback unused | AP or BSP |
| A.1 online stage/mask | prohibited | `A1EffectsPublished` | yes | rollback unused | AP or BSP |
| TLB active CR3/online bit | prohibited | `TlbEffectsPublished` | yes after validation | no policy-safe rollback | AP or BSP |
| Scheduler admission | prohibited | final `OnlineCommitted` permission | CAS is idempotent | no | authority |
| Online marker | prohibited | post-commit evidence | BSP emits once | n/a | BSP |
| Barrier/reconciliation | prohibited | sees committed A.1 state | read-only | n/a | BSP |

Split `r02a1_publish_scheduler_ready` conceptually into a no-I/O idempotent
effect publisher and a post-commit reporter. Its sequence increment and serial
line are diagnostics, not commit effects.

`mm::tlb::register_online_cpu` is helpable because logical ID and PML4 are
validated before authorization and its stores/OR are idempotent. R2 may reorder
this existing call from `smp.rs`; it may not alter TLB policy.

`scheduler::init_ap_idle` is local preparation. The final authority CAS is the
global admission decision; AP transfers into `ap_idle_loop` only after
observing `OnlineCommitted`.

## Partial commit policy

R2 uses bounded helping, not rollback:

- Each effect set is idempotent and has no wait, allocation, I/O, discovery,
  or fallible input after prevalidation.
- AP and BSP may both execute an effect set for the exact current epoch.
- Effect execution precedes its effect-state CAS. Duplicate concurrent
  execution is safe; CAS failure reclassifies the returned word.
- The helper performs at most the finite remaining effect/commit transitions.
  It never creates a deadline or loops openly.
- Once `OnlineAuthorized` linearizes, ordinary timeout terminalization is
  forbidden: AP won, and BSP helping completes the commit.
- A deterministic AP-pause fault after authorization and after every effect
  state must prove BSP completion without duplication or deadline renewal.

If an effect proves non-idempotent, blocking, fallible after validation, or
unsafe for BSP help, implementation must stop for architecture review. It must
not improvise rollback, an unbounded wait, or a terminal store. A valid build
must make `CommitPoisoned` unreachable; R2 cannot close otherwise.

## Slot reuse and next-AP suppression

Only matching `OnlineCommitted` authorizes acknowledgement, final mask evidence,
slot reuse with a greater epoch, and next-AP iteration. `Quarantined`,
`CommitPoisoned`, stale epoch, wrong state, or rejected transition suppress all
four. A late AP may emit one exact rejection marker after its CAS rejection; it
cannot modify A.1 masks, TLB membership, scheduler admission, or slot state.

## Logging and trace policy

The first R2 functional implementation contains no runtime trace feature.
Rejected trace code is not reused. Normative Success runs without trace.

No serial I/O is allowed in polling, deadline arithmetic, arbitration, CAS
reclassification, Online authorization, effect publication, terminal CAS, or
mask publication before final commit.

The BSP keeps a fixed-size stack diagnostic per serial attempt: frequency,
duration, start/deadline/final TSC, last epoch-state word, arbitration result,
and final AP progress. It prints only after `OnlineCommitted` or terminal.
Runner evidence records backend, host, QEMU command, CPU model, `-smp`, load,
and repetition.

Exact post-decision markers:

```text
[R02BI3AR2] AP Online arbitration won logical=<n> epoch=<e>
[R02BI3AR2] BSP terminal arbitration won logical=<n> epoch=<e> previous=<state>
[R02BI3AR2] Online commit completed logical=<n> epoch=<e>
[R02BI3AR2] online mask updated logical=<n> epoch=<e> mask=<hex>
[R02BI3AR2] AP deadline honored logical=<n> epoch=<e> target=OnlineAuthorized
[R02BI3AR2] late AP transition rejected logical=<n> epoch=<e> observed=<state>
[R02BI3AR2] final online mask mask=<hex> expected_aps=<n>
```

A later trace requires an independent phase/commit and cannot prove Success.
It needs atomic fields or a formally safe Release commit flag/Acquire reader,
one writer per reserved slot, no overwrite, sticky overflow, a snapshotted read
limit, and safety with a late AP still active.

## Corrected verifier contract

The R2 verifier must actually validate `--expected-aps` and
`--expected-mask`.

Require exactly one anchored final mask marker. Parse the complete hexadecimal
token and compare numerically; normalize hexadecimal case only. Missing,
wrong, contradictory, duplicate, partial, expectation-only, and substring
matches such as `0x3` inside `0x30` fail.

Success requires, for each unique logical ID/epoch, in order:

```text
AP Online arbitration won
Online commit completed
online mask updated
AP deadline honored
```

The current AP must commit before the next attempt. Also require exact AP count,
exact final mask, calibrated source, HPET restore before first INIT, matching
epoch, and the legacy profile's own success markers.

Reject timeout, terminal, late rejection, authorization without commit, commit
without authorization, effect before authorization, mask before commit,
duplicate logical/epoch, and AP overlap.

After terminal arbitration, permit only exact late rejection. Reject Online
authorization/commit, mask, scheduler admission, TLB online, slot reuse, and
next AP. A commit-pause helping fault is Success recovery, not terminal.

Synthetic verifier tests, minimum:

1. correct Success;
2. wrong expected mask;
3. missing mask;
4. contradictory mask;
5. partial mask token;
6. timeout then accepted Online;
7. timeout then rejection only;
8. authorization without commit;
9. commit without authorization;
10. effect before authorization;
11. premature next AP;
12. stale epoch;
13. terminal overwritten;
14. expectation text mistaken for evidence.

Every negative fixture exits non-zero. No `|| true`, broad token search, or
source text may satisfy evidence.

## Deterministic host models

Without dependencies or lock changes, model:

- AP authorization CAS before BSP terminal CAS;
- BSP terminal CAS before AP authorization CAS;
- BSP old load, AP advance, BSP CAS-failure reclassification;
- AP old load, BSP terminal, AP CAS failure;
- multiple monotonic AP advances while BSP arbitrates;
- stale epoch, invalid state, existing terminal;
- concurrent terminal causes publish only the cause from the winning CAS;
- terminal never overwrites authorization/commit;
- AP never overwrites terminal;
- terminal non-reuse and next-AP suppression;
- normal authorization/commit and every BSP-helped partial point;
- duplicate A.1/TLB effects remain idempotent;
- authorization without commit is not Success;
- duplicate commit/mask and terminal-before-claim.

Models operate on the same packed epoch-state-cause word and pure runtime
classification functions. Separately coordinated booleans are not evidence.

## No-trace timeout diagnosis

Before the broad matrix, run first:

```text
I.3A-F smp=2 without trace ×5
I.3A-F smp=4 without trace ×5
```

Do not increase 250 ms. Preserve BSP-local frequency, duration,
start/deadline/final TSC, last state, arbitration winner, final progress, and
host/backend metadata. Preserve every first failure. Only then classify kernel
bug versus backend not scheduling the AP before valid terminal arbitration.

## Permitted future surface

```text
kernel/src/arch/x86_64/bootstrap_slot.rs
kernel/src/arch/x86_64/smp.rs
kernel/src/arch/x86_64/bootstrap_deadline.rs  # arithmetic/API only
kernel/tests/r01a-host/src/lib.rs
R2-specific runners and verifiers
docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md
docs/ring0/RING0_ROADMAP.md                  # state only
```

Existing scheduler/TLB calls may be reordered in `smp.rs` only according to the
defined transaction.

## Forbidden surface

```text
FrozenCpuTopology
legacy_boot_cpu_count
target list
ICR destination
INIT/SIPI order or values
trampoline
payload/CR3 layout and identity contract
HPET calibration
ACPI PM Timer
PIT
scheduler policy
TLB policy
I.LC
Cargo.lock
.cargo/config.toml
```

Do not implement or authorize I.3B. R2 must not replace the dense compatibility
list or materialize targets from `FrozenCpuTopology`.

## Future matrix

Normative, without trace:

```text
I.3A-F smp=1 ×3 -> APs=0, final mask=0x1
I.3A-F smp=2 ×3 -> APs=1, final mask=0x3
I.3A-F smp=4 ×3 -> APs=3, final mask=0xf
```

Post-INIT:

```text
timeout after SIPI
timeout before RustEntered
timeout before OnlineAuthorized
AP pause during every commit step -> BSP helping completes once
late AP transition after terminal -> rejection only
```

Pre-INIT:

```text
calibration-unstable -> verified restore, BSP-only, zero slot/INIT/SIPI
```

Production:

```text
R0.1C.2 smp=4
R0.1D normal smp=4
R0.1D timeout
R0.1E base boot
```

Compile/static:

```text
complete host harness
synthetic verifier suite
debug/release
I.3A
I.3A-F
I.LC
bringup
VMX
SVM
IOMMU
git diff --check
canonical Cargo.lock hashes
```

Every runtime verifier requires profile-specific markers in addition to R2.
External QEMU timeout status alone is never Success.

## Closure criteria

R2 closes only when:

1. timeout and AP progress arbitrate on one epoch-state CAS authority;
2. no unconditional terminal store overwrites progress;
3. terminal and Online authorization are linearizable;
4. `Online` unambiguously means `OnlineCommitted`;
5. no global Online effect precedes authorization;
6. partial commit is completed by bounded idempotent helping;
7. trace is absent from normative Success;
8. critical paths contain zero serial I/O;
9. verifier validates exact AP count and final mask;
10. no-trace `smp=1/2/4 ×3` passes or has proved external classification;
11. terminal faults produce no late effect, reuse, or next AP;
12. production regressions reach their own exact markers;
13. canonical lock and forbidden surface remain unchanged.

## Exact condition to return implementation to Grok

Implementation may be handed to Grok only after review accepts together:

```text
1. packed epoch-state-cause CAS as sole attempt authority;
2. direct pre-authorization CAS to Quarantined for timeout;
3. Online == OnlineCommitted, preceded by OnlineAuthorized;
4. A.1/TLB effects are idempotent, bounded, and BSP-helpable.
```

Start from `c63927e9c89fafd6459b513454129693ce4eff02` or a later clean,
documentary-only descendant containing this handoff, never from `4cd4569` or
`0e85ec0`. Use a separate clean worktree, preserve the lock, and return first
with host models, verifier tests, and no-trace `smp=2/4 ×5` diagnostics. I.3B
remains blocked and needs separate future authorization even after R2 closes.
