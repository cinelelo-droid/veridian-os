# Extended reset epoch proof

## Verdict

**DECISION REQUIRED -- F-DA-6 remains OPEN.** The merged kernel has no VM reset
operation. Its parked-vCPU doors can pause, kick, run, and write register or
segment images. The VMM reset commit calls those ordinary image writers. It
cannot atomically clear delivery state owned by the VM and all of its vCPUs.

No production correction is claimed in this lane. That is the required B.4
stop rather than assigning reset semantics to an unrelated register write.

## Source-bound current transition

The final tree is based on integration `ab4bb929c`. The kernel delivery and
shared ABI sources are unchanged from the requested `11f4f700c` snapshot;
the producer/ACPI additions and corr-clean-reboot's bounded drain were
incorporated before the final carrier and paired host gates.

The deep-audit engine closes 3,518 canonical delivery states over 844,212
transitions. Add `(G, R, X)` to each state, where `G` is the boot epoch, `R` is
the VMM reset latch, and `X` is the producer's injection-in-flight flag. The
reset cut, after the bounded producer drain, is:

```text
(S, G, R=1, X=0) -> (S, G+1, R=0, X=0)
```

`S` is the delivery tuple left by that drain. The subsequent model rebuild and
`author_vcpu_entry` contain no kernel-side clear of `pending_vector`, `staged_inject`,
`staged_inject_tail`, `staged_inject_age`, `reported_exception`,
`reported_pf_qual`, or `last_exit_hlt`. Therefore the extended graph projects
onto the original closed graph without adding a structural state, while the
ghost origin of every occupant can remain `G`. Any original path that consumes
that occupant after the edge is an old-epoch delivery in `G+1`.

The original pre-drain F-DA-6 witness at `29173d78c` was:

```text
door(48) -> blocked consume -> tail=[48@G]
reset request -> X clears -> reset commit -> tail=[48@G], epoch=G+1
unblocked consume -> inject 48@G into guest epoch G+1
```

Integration `2971f6f29` adds IF=1 seeding and at most
`W17R_DRAIN_EXITS=8` ordinary `vcpu_run` entries before the cut. This can
consume the original external-vector witness in the discarded boot. It has
no occupancy check, atomic clear, or epoch rejection. The whole transaction
is therefore a bounded sequence of existing entry transitions followed by
the identity cut; it is not itself an identity transition.

The refreshed source-bound witness uses NMI blocking, which IF=1 cannot clear:

```text
door(2) -> consume arms NMI -> active NMI handler, intst=8, no HLT
door(2) -> second NMI head=2@G
reset request -> X clears -> seed IF=1
eight CPUID-style exits without IRET: consume intst=8 -> head=2@G, age=8
model rebuild + register/segment authoring -> head=2@G, epoch=G+1
later new-boot IRET clears NMI blocking -> consume intst=0 -> inject 2@G
```

The pin reads the actual drain budget from producer source. It executes
every blocked consume and the post-cut consume through the extracted VMX
body. The eight non-HLT exits neither clear NMI blocking nor reach the
park-age limit of 32. No post-cut door supplies a replacement event.
This is a source-model counterexample, not an observed carrier reset.

## Why the committed defect pin cannot turn green

The immutable `reset_epoch` scenario first proves its local model contains
`tail=[48]`. It then computes a scalar epoch from the source detector. No
operation mutates that model before it asserts the tail is empty.

If the source detector is true, `epoch == 1` passes and the nonempty-tail
assertion fails. If it is false, `epoch == 1` fails. Changing earlier delivery
code so the first tail assertion fails creates a third failure; it cannot close
the pin. This is a harness defect, independent of the production correction.
The pin was not edited.

## Executed graph extension

The new pin compiles the existing audit generator without modifying the
committed audit file. It retains its balanced production-source extraction,
canonical renaming, BFS, admission, consume, defer, and both relatch bodies.
At every reachable state it adds the current identity cut and a
candidate full-clear edge. The epoch is a ghost coordinate: translation of
every epoch by the same amount leaves this structural quotient unchanged.

The closure remains **3,518 canonical states**, now with **851,248 transitions**
including **7,036 extra reset edges**. All eight occupancy cells and tail
lengths 0..4 remain covered. The seven original behavioral scenarios remain
green; the new bounded-drain scenario is also green. In the generated copy,
full-line comments are excluded from the reset-source detector because the
new drain comments name kernel fields without clearing them. The original
F-DA-6 body is unchanged and still fails at its old-vector assertion in this
copy. The committed audit module is byte-identical; its legacy detector now
sees those comment tokens and fails earlier at the epoch assertion.
The source graph projects PF qualification and backend entry-event
metadata away; the supplementary candidate test covers those surfaces,
error codes, a second vCPU, entered-vCPU refusal, and generation exhaustion.

The reset cuts over all structural states are an overapproximation of cuts
reachable after the bounded drain. The explicit NMI trace supplies a reachable
surviving occupant; the universal candidate-clear check holds on the larger set.
This validates the decision plan and the surviving-occupant counterexample. It
does not substitute a modeled candidate transition for a production fix.

## Decision fork

### A. VM-wide reset transaction -- recommended

Add an explicit VM reset operation with the following contract:

This needs an architecture-approved frozen-ABI amendment before implementation.

1. Require `WRITE` on the VM capability and a valid CDT.
2. Require every attached vCPU to be `Parked`; return `Busy` without mutation
   if any vCPU is entered, dying, kicked into entry, or has an armed entry-fail
   relatch local.
3. Hold the capability-space/VM gate and every vCPU latch in documented order.
4. Increment a nonwrapping VM boot generation.
5. Clear VM `pending_vector` and every vCPU head, code, tail, age, reflected
   exception, PF qualification, HLT shadow, and backend entry-event/window
   state. The transaction is all-or-nothing across all vCPUs.
6. Census the discarded occupants by surface and return the new generation.
   The VMM commits its model rebuild and calls
   `author_vcpu_entry` only after this operation succeeds.

This changes the frozen kernel ABI. It needs a new boundary row, kernel and
libveridian dispatch, capability and refusal tests, ModelOnly/SVM/VMX backend
tests, and the ABI manifest update approved together.

### B. Destroy and recreate the VM/vCPUs

The existing lifecycle can provide a fresh delivery object without an ABI row,
but the VMM must recreate the VM, vCPUs, guest-memory mappings, intercepts,
capabilities, and device bindings. This is a larger lifecycle change and has a
different failure/rollback boundary.

### C. Tag every event with an epoch

Tag pending, staged, tail, reflected, deferred-local, producer, and backend
entry events, then reject stale tags at every consume and relatch path. This
touches every producer and consumer and still requires an atomic generation
bump. It is more invasive than A.

## Corrected graph obligation for A

The approved reset transition must be extracted from production source and
modeled as:

```text
(S, G, R=1, X=0, all_parked=1) -> (empty, G+1, R=0, X=0)
```

Doors after the edge tag events with `G+1`. Normal transitions preserve an
event's origin. A relatch transition carries the armed event's origin, but an
atomic reset cannot interleave with an entered vCPU, so no pre-reset armed
local crosses the edge. Induction on the post-reset trace then leaves no event
tagged `<=G` in any delivery surface. Old-epoch delivery is unreachable.

The candidate pin enumerates all 64 presence combinations for the named VM and
vCPU surfaces, plus a second vCPU and a parked backend entry event. It shows
the proposed full-clear transition leaves every surface empty and bumps the
epoch. An entered sibling or an exhausted generation refuses without any
partial mutation. This is plan validation, not a production implementation.

## Other invariants under reset

| Invariant | Current identity reset | Candidate full-clear reset |
|---|---|---|
| never-twice ownership | Original verdict; no new structural state | Empty cut preserves it |
| exception priority | Original verdict | Empty cut; fresh arbitration unchanged |
| pending preservation | Preserved across reset, which causes F-DA-6 | Explicit reset discard is the boundary contract |
| defer versus relatch | No new state, provided commit is between runs | all-parked guard excludes an armed local |
| FIFO and dedupe | Original verdict | Empty FIFO; fresh order unchanged |
| age and drop census | Original verdict | Reset discard is separately accounted by reset result |
| both entry-fail relatches | Original verdict | all-parked guard prevents straddling reset |
| ModelOnly/VMX symmetry | Original verdict | backend-specific reset required in the new row |
| multi-vCPU isolation | Original verdict | transaction clears each attached vCPU, no sibling broadcast |

The candidate reset edge adds no new structural counterexample in this bounded
quotient. The original F-DA-1 through F-DA-5 verdicts remain unchanged; this
lane does not claim to correct them. A production correction still needs the
new operation extracted into the graph, the missing metadata attached, and
the discard census checked before closure can be claimed.
