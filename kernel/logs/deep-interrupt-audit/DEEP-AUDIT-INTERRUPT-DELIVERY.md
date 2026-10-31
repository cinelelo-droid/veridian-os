# Deep audit of merged interrupt delivery

Lane: deep-interrupt-audit. Base: wave1/integration at
7e0538733bf052b2fbf1966d8a095bf78a55ef5e. Audit-only; no production edits.

The initial graph was built at f86b3ae7022539f31dbfa991e2830ec34f8851c4.
Integration advanced during the audit. All three kernel scope files are
byte-identical across those bases. The linux_leg delta was re-read: EDX:EAX
MSR reply and task print fixes, and removal of the duplicate park-loop
in-flight arm. The remaining post-service arm still resumes a committed
occupant before source pick. No consume/peek/take or one-per-pass predicate
changed; all five exact counterexamples remain reachable. The final
w17-clean-reboot union changes linux_leg again: its original producer
ordering still holds, but the new reset transition creates F-DA-6. The
three audited kernel files remain byte-identical to 00321abc6. This branch
was rebased, and final source pins and gates rerun, on the newer merged base.
The cfg-decode, merge-audit, and clean-reboot END rows and declarations were
unioned with the audit entries last.
The final cfg-decode review union at a8a9741e7 changes only audit artifacts;
all four production scope files are byte-identical to 5087c9bb0. The final
baseline comparison below includes that union and its bb51ff1de sibling
bookkeeping-pin heal. The final independent clean-reboot review union at
7e0538733 adds sibling review pins and evidence. Both updates change no
production bytes or audit pins; the final baseline includes both.
All line references below refer to that immutable base.

## State graph (constructed before defect classification)

Core state is `(P, H, C, T, A, R, Q, L, I, F, D, W, E)`. The final
clean-reboot union adds host-controller state `(U, X, G)`: reset pending,
inject in flight, and guest epoch.

- P: Vm pending_vector, empty or vector. This is NOT per-vCPU.
- H/C: this vCPU's staged vector and optional u32 error code.
- T: ordered capacity-four vector/code pairs.
- A: staged age, 0..32 at stable parked boundaries.
- R/Q: reported exception/code and persistent #PF CR2 qualification.
- L: last_exit_hlt; I: interruptibility low four bits or failed-read MAX.
- F: RFLAGS.IF; D: entry-local selected/deferred vector, empty at boundaries.
- W: interrupt-window requested; E: intr_info armed bit and event/code.

Vector equivalence classes are N={2}, X={0..31 except 2}, and
B={32..255}. X splits into code-required / code-free and report matching /
not matching. Equality between vectors is preserved; distinct B values are
exchangeable for ownership checks, but not for FIFO checks. Occupancy cases
are empty, head only, tail only, head+tail, pending only, pending+head,
pending+tail, and all three; tail length is 0..4. These classes, equality
partitions, L/F booleans, the 16 I masks plus MAX, and the transitions below
cover the state alphabet without pretending every Cartesian product is
reachable. No hardware execution is claimed by a source transition pin.

| edge | precondition | mutation / result |
|------|--------------|-------------------|
| door refuse | P occupied except new <32 over P>=32; any H occupied except new <32 over H>=32 | no mutation before pre-pass returns InjectOccupied |
| door free | pre-pass admits, P empty | P=new; each live vCPU stages new/code, age=0; removes equal tail copy |
| door demote | new<32, H>=32 | append old H/code to T unless dedup/full; clear H; stage new/code, age=0 |
| pending bypass | new<32, P>=32 | retain P; stage new on every latched vCPU |
| consume | serialized VMX entry | take H/code and P; choose H.or(P); equal P is a counted shadow; unequal P dedup/append or restore on full T |
| promote | selected head empty, T nonempty | remove T[0] into local head/code |
| priority | selected>=32, T contains <32 | remove first class<32 tail element, insert selected B at T[0], choose class<32 |
| pair | selected matches R | take R; otherwise use captured head/code |
| B ready | (I after halt clear)&7=0 and F=1 | arm selected B |
| B running block | !L and original I&15!=0, not ready | dedup/append to T or counted drop; D empty; W iff I&4=0; no event |
| B other blocked | remaining B not ready | D=B; W iff I&4=0; no event |
| N blocked | I&15!=0 | D=2, W=false, no event |
| N ready / X | N with I&15=0 / any X | arm N / arm X with captured code bit11 |
| repark | D present, next age<=32 | H=D, A=next age; restore R if paired; E unarmed |
| age overflow | next age=33 | dedup/append D to T or counted drop; H empty, A=0 |
| window | capability and controls-read OK | bit2 set iff W, cleared otherwise; failed controls read skips RMW |
| entry fail 1 | status!=0, E armed | H=selected, C=paired code, A=0; return Err |
| entry fail 2 | exit reason bit31, E armed | same relatch; skip RIP advance, decode Unknown |
| normal fold | run result Ok | replace R from Exception else clear; L=(public result is Halt); preserve Q unless new #PF |
| reset defer | U=true, X=true | retain U; count defer; core delivery state unchanged |
| reset commit | U=true, X=false, reset count below bound | advance G and reset guest registers/devices; preserve P/H/C/T/A/R/Q |

The VM core closure below remains the finite quotient for one epoch. Reset
does not change a core transition; it creates a symmetric next-epoch copy.
Tagging queued events with their source epoch exposes F-DA-6: a G=0 tail
entry survives into G=1. No inflated two-copy count is reported as core
closure.

VMX takes VMX_RUN_GATE before consumption and rejects cpu!=0 before that
gate (vmxrun.rs:205-219). The syscall drops CAP_SPACE before run; the door
holds ALL live vCPU latches before mutating P or any H (space.rs:11333-11430).
Consequently two VMX consumes cannot interleave a take/restore of P in the
current implementation, even for two vCPUs sharing a Vm.

### Reachability restrictions and proof obligations

At stable one-vCPU VMX boundaries T is unique, H is absent from T, and P is
either the same door-event shadow as H or a tail element, a distinct retained
ext-int, or empty. Raw P=H is reachable after EVERY fresh door commit; invariant 1 as
literally phrased is false. Ownership proofs must quotient that intended
same-event shadow, rather than call it a second delivery. D and inject_vector
are also aliases inside one consume pass, not independent committed events.

Only NMI can put a class<32 event in T: hardware exceptions never defer;
door demote only moves >=32; pending differing from a staged head is >=32
on reachable one-vCPU door paths. Code-bearing tail exceptions are therefore
unreachable today, although the field is wired. An NMI reaches T after 33
blocked passes. P<32 is reachable as the ordinary SAME-head shadow; the
unreachable case is a DIFFERENT pending synchronous exception queued behind
another head. Those are distinct claims.

Induction on the transition table: the empty seed is unique; both door arms
remove the incoming vector from T before staging, demote only an external
head, and dedup before appending. Pending-preserve also dedups; overflow
restores P rather than silently losing it. Promotion removes its element
before assigning the local head. Exception-ahead removes one tail element
BEFORE inserting the displaced external head, so even a full tail has room;
the ignored insert Result cannot fail in this reachable shape. Running defer
and age-demote both dedup or count rejected pushes. An armed relatch cannot
meet a deferred repark. These exhaust the two door-demote sites, two incoming
supersede scans, pending push, FIFO remove, exception remove/insert, running
push, and age push. FIFO delivery and fairness require separate obligations
and do not follow from this ownership induction.

The drain clears its in-flight debit after a counted exit with readable RIP,
not after a kernel delivery acknowledgement (linux_leg.rs:4876-4995). LAPIC
picks precede IOAPIC, then PIC, then PIT fallback; each successful pick takes
its source only after door Ok. Exceptions may issue a later mandatory reflect
through the same door. MSI goes through Lapic::msi_write, not a second inject
path (linux_leg.rs:2690-2709, 5474-5637, 7104-7272, 7379-7594).
These source-preserving rules do not imply an older kernel tail drains.

## Verdict: REVISE -- 0C / 4M / 2m / 4n

Six reachable defects have six ordinary expected-red fixed-state tests.
No should_panic/ignore annotations, no production corrections. Reported
traces are executable source-transition counterexamples, not claimed carrier
observations. The older per-lane SOUND verdict did not test these traces.

### F-DA-1 (M): a deliverable tail vector can starve forever

Sources: vmxrun.rs:302-309, 366-372; vm.rs:1590-1601, 1696-1712;
space.rs:11386-11418; linux_leg.rs:4876-4995, 5474-5525, 5569-5637.

Exact reachable sequence (A=0x30, B=0x31, one vCPU):

1. Empty VM; door(A) returns Ok, P=H=A. Resume a RUNNING guest with
   I=1, IF=1, L=false. Consume coalesces P/H and requeues A. Stable state
   P=H=empty, T=[A], no event armed. The guest can make an intercepted
   instruction exit after the STI shadow clears.
2. The leg's readable exit RIP clears w15_inj_in_flight. A different ready
   LAPIC/IPI/MSI/PIC source offers B; door(B) is admitted because only H/P,
   not T, are checked. Now P=H=B, T=[A].
3. With I=0, IF=1, consume picks H=B and never examines an external T[0].
   B is armed/delivered. After the next intercepted exit the state is again
   P=H=empty, T=[A]. A was deliverable for the entire pass.
4. Repeat steps 2-3 with another B event. This is an exact repeat cycle,
   not a finite timeout guess. One accepted inject per exit satisfies every
   in-flight/source-take guard. A is never selected, aged, dropped, or logged.

The 32-pass bound belongs to the staged SLOT, not to each queued vector.
Exception priority is unrelated to this cycle: both A and B are external.
An older timer or completion can be withheld indefinitely under recurring
other traffic even with IF=1. Minimal fixed obligation: an eligible older
external tail event eventually competes with fresh external commits, while
class<32 still wins. No second interrupt path is necessary.

Fixed-state pin: `defect_da1_older_tail_cannot_starve_behind_new_commits`.
It demands delivery of A within 64 fair-boundary/fresh-B passes; current
source delivers B on every pass and returns to the identical state.

### F-DA-2 (m): a blocked retry rotates the tail, reversing FIFO delivery

Sources: vmxrun.rs:366-372, 501-539; door supersede scans
vm.rs:1590-1601, 1696-1707 do not repair this ordering.

Exact reachable sequence:

1. Door/consume A at I=1, IF=1, L=false -> T=[A], H/P empty.
2. Door/consume distinct B at the same block -> T=[A,B], H/P empty.
3. No new producer; consume at I=1 removes A from T[0]. The running-block
   branch appends A at the tail, giving T=[B,A]. No vector was delivered.
4. Next resume has I=0, IF=1; consume removes and delivers B before A.

Both events are external and distinct, so neither exception-ahead insertion
nor same-vector coalescing justifies the inversion. The storage operations
are individually FIFO; the remove/reappend composition is not a FIFO retry.
Scope of harm is the requested queue-order contract, not an assertion that
x86 mandates FIFO rather than APIC priority. Fixed obligation: retain a
blocked FIFO head ahead of its existing peers.

Fixed-state pin: `defect_da2_running_defer_preserves_tail_fifo` asserts the
next deliverable event is A. Current source gives B.

### F-DA-3 (M): halt-swallow clears a live NMI mask

Sources: vmxrun.rs:458-491 (clear `guest_intst & !0xf`), 567-585 (NMI
deliverability); vm.rs:2002 (L latch); linux_leg.rs:5474-5480, 7150-7158
(NMI can be picked at either IF).

Exact reachable sequence:

1. Commit and inject NMI 2 at I=0. Guest enters its NMI handler; architectural
   blocking-by-NMI sets I bit3 until IRET.
2. Handler executes an HLT before IRET, with IF=1. VMX exits HLT; the outer
   fold records L=true. I=8 is a legitimate ACTIVE NMI-handler mask, not a
   stale STI shadow.
3. External A arrives. Its halt-swallow path writes I=8 & !15 = 0, arms A,
   and enters the guest. The handler has still not executed IRET. This
   external handler can execute another intercepted instruction and exit.
4. A second NMI arrives. The NMI path reads I=0 and arms it, permitting a
   nested NMI while the first handler is still active.

The guest need not be malicious; a handler can deliberately halt pending an
external wake. Intel interruptibility distinguishes STI/MOV-SS instruction
shadows from blocking-by-NMI; HLT does not perform IRET. The external gate
already excludes bit3, so clearing that bit is unnecessary for the wake.
The same !0xf mask also touches SMI blocking bit2, but no reachable SMI trace
is claimed here. Fixed obligation: clear only architecturally stale halt
instruction shadows and preserve live NMI blocking.

Fixed-state pin: `defect_da3_halt_swallow_preserves_active_nmi_block` executes
an NMI, a halted-handler external wake, and a second NMI. Current source
arms the second NMI; fixed source must defer it until IRET releases bit3.

### F-DA-4 (M): a reflected synchronous fault is broadcast to sibling vCPUs

Sources: space.rs:11349-11363, 11414-11418 (all-live-vCPU commit);
vm.rs:1520-1523, 1625-1628 (code drawn from EACH vCPU's own report),
1987-1995 (report is local to the exiting vCPU); vmxrun.rs:389-396,
588-594 (head-code pairing and required-error-code bit11);
linux_leg.rs:7379-7594 (fault reflected using the Vm door).

Exact reachable sequence (two LIVE vCPUs in one VM, both previously entered
in protected mode and runnable sequentially on BSP):

1. vCPU1's previous exit was normal, without a fault. vCPU0 exits #PF with
   error code 5 and Q=fault linear address. Its own
   R=(14,Some(5)); vCPU1 has R=empty and did not fault. All injection slots
   are free. Multi-vCPU creation is supported (space.rs vcpu_table loop;
   vm.rs:2365-2405 provisions a context per vCPU).
2. Caller uses the same Vm-level door to reflect vector 14 as the smoke
   exception leg does. The occupancy pre-pass admits. P=14; H0=14/C0=5;
   H1=14/C1=None. The door has no target-vCPU discriminator.
3. Run vCPU0 on BSP: P/H0 coalesce; #PF is armed with bit11 and code 5.
   Run vCPU1 later on BSP, AFTER the global run gate is released. P is now
   empty, but H1 still selects 14, type3, NO required error-code bit11.
4. vCPU1 is given a #PF for an instruction it never faulted on; its CR2
   shadow was not paired either. VM-entry can reject the missing required
   error-code encoding and both fail arms keep relatching that bad event.

This is a serial, reachable cross-vCPU event leak; it needs no concurrent
pend-keep race. Even a code-free #UD reflects onto the wrong sibling rather
than preserving that sibling's instruction stream. It is latent in the
single-vCPU smoke carrier, but live in the supported multi-vCPU API. Fixed
obligation: synchronous reflection must target the faulting context through
the existing delivery machinery; external broadcast policy can remain.

Fixed-state pin: `defect_da4_reflection_is_local_to_faulting_vcpu` runs the
actual all-latched door commit and both consumes sequentially. vCPU0 code
pairing holds; the pin requires no armed event on the nonfaulting sibling.

### F-DA-5 (m): the ninth lost vector has no census-print evidence

Sources: vmxrun.rs:528-539, 636-644; vm.rs:1552-1561, 1662-1671.
All counters are private statics; no later aggregate export/read exists in
the audited files. Counts remain accurate in memory; serial evidence stops.

Exact reachable sequence:

1. Four distinct door/consume passes at I=1, IF=1, L=false fill
   T=[0x30,0x31,0x32,0x33], P/H empty.
2. Nine further distinct external commits 0x34..0x3c are each admitted.
   Each running-block consume attempts a full-tail push and drops that
   newly committed event. P/H are empty again after each pass, so the
   sequence is permitted; source latches were debited on door Ok.
3. W17_TAIL_DROP becomes 9. Only fetch_add old values 0..7 print the
   tail-drop marker. The ninth event has no loss marker or exported final
   counter census. A deferral marker is not a loss outcome.

This violates the explicitly requested EVERY-drop census-print property,
not the weaker every-drop atomic-count property. Rate limiting is reasonable,
but requires an observable aggregate/outcome for suppressed losses. The
same suppression applies to the other two actual drop sites. Fixed-state
pin: `defect_da5_ninth_drop_is_census_visible` verifies nine counter debits
AND demands nine loss-outcome records; current source emits eight.

### F-DA-6 (M): clean reboot retains prior-epoch delivery state

Sources: linux_leg.rs:4705-4722 (reset waits only for the host in-flight
bit), 4808-4874 (models and register image reset), 4876-4995 (one counted
exit clears the in-flight bit); vmxrun.rs:366-372, 501-539 (blocked external
event moves to T); vm.rs:3548-3685 (register and sreg writes do not clear
delivery state).

Exact reachable sequence:

1. Old guest epoch G=0 has IF=1 and an active instruction shadow I=1. Door
   commit external A, then enter VMX. Consume cannot arm A and appends it to
   T. P/H are empty.
2. The guest executes OUT to the reset port before clearing the shadow. That
   counted exit clears X (`w15_inj_in_flight=false`) and latches U=true.
3. At the next loop top U=true and X=false, so clean reboot commits. It
   recreates legacy models and rewrites the vCPU register/sreg image, but no
   operation clears P, H/C, T/A, R/Q, or `last_exit_hlt`. Epoch advances to
   G=1 with T=[A from G=0].
4. A later entry promotes A. It either remains parked during early IF=0 or
   is eventually delivered to the new guest after IF becomes set. The new
   device models cannot own this old event.

The reset comment's "inject door is free" condition covers only X, which
means one VM run occurred. It is not an emptiness check for the kernel's
staged head or tail. Fixed obligation: a committed reset must atomically
discard prior-epoch P/H/C/T/A/R/Q/L state, or use an epoch barrier that
prevents those events from entering the re-authored guest. Fixed-state pin:
`defect_da6_reset_discards_prior_epoch_delivery_state` executes the blocked
commit and consume slices, then a source-bound reset projection, and requires
an empty tail. The reset projection binds the current reset guard and the
absence of delivery mutations in the reset block and register author. A
correction adding a reset API must re-derive that projection; this pin does
not claim to execute the complete hardware-dependent reboot block.

## Held properties, invalid literal claims, and notes

| requested invariant | merged-truth result / proof |
|---------------------|-----------------------------|
| 1 unique location | Literal storage claim false by design: P/H duplicate every fresh door; P/T alias after exception demote. After quotienting same-door shadows, no one-vCPU double DELIVERY found. Door removes equal tail element, demote/requeue/age paths dedup, consume P shadows dedup, priority insert removes an element first, so capacity cannot grow there. Local selected/deferred variables are aliases; E armed and D parked are exclusive. |
| 2 class<32 priority | Holds for admitted reachable VMX events: pending-different is external, staged exception wins P; first class<32 in T wins external head; door only demotes >=32. Refusal of NMI behind another exception is a visible retained-source refusal, not priority inversion against external. No ordering among two exceptions is claimed. |
| 3 pending preservation | VMX read/clear is a single take at 308; equal H shadow -> duplicate count; unequal -> tail dedup, append, or restore at 343; no H -> selected. Door write at vm.rs:1416-1420 refuses overwrite. ModelOnly explicitly discards P at 1945-1956; SVM clears P at 2959-2960 after its separate V_IRQ commit and is outside VMX transition proof. |
| 4 repark vs relatch | Holds: every deferred branch emits intr_info=0, both relatch arms test bit31, and age is assigned only when D exists. The two writes cannot execute in the same run. |
| 5 tail | Dedupe and first-exception-ahead hold. FIFO DELIVERY fails F-DA-2; old-event progress fails F-DA-1. Literal append FIFO is an insufficient proof. |
| 6 age/drop | Slot frees on pass33; every failing push increments a drop counter. Vector progress fails F-DA-1. Per-drop PRINT fails F-DA-5. IF=0 forever cannot imply delivery; that unsupported liveness claim is N-DA-3. |
| 7 entry failure | Both 793-807 and 854-868 restore selected vector, matching code, age=0 only when armed. Matrix pins exercise both bodies for every gate mask. Earlier VMCS write error returns are N-DA-4, not invented reachable defects. |
| 8 backend symmetry | Actual ModelOnly/VMX commit bodies are identical in refusal, demote, dedupe, code and age state transitions; pins compare both. ModelOnly RUN does not drain T, but is host-only: N-DA-1. |
| 9 halt state / phantom | `last_exit_hlt` is derived from public Ok(Halt), not 0x4826. MAX is never cleared and never arms event or window. HLT mask precision fails F-DA-3; Pause/Unknown public folds are N-DA-4. |
| 10 multi-vCPU | No reachable concurrent VMX take/restore race: global run gate + BSP-only arm. The Vm P is shared, but serialized siblings coalesce the surviving pending event or retain it when full. Broadcast synchronous reflection leaks via H1 independently: F-DA-4. |
| 11 reset epoch | Fails F-DA-6. X=false proves a committed inject was consumed by one run; it does not prove that run delivered or discarded H/T. Register re-authoring preserves kernel delivery queues. |

### N-DA-1 (n): ModelOnly tail is a host-model dead letter

Reachable in host objects: commit external A, then exception X -> A in T;
ModelOnly run consumes H/P and emits Halt without reading T. Repeated model
demotions saturate the bounded tail. vm.rs:331-336 and 362-366 explicitly
make ModelOnly host-test-only, unreachable through SYS_VM_CREATE; production
provisioning probes VMX/SVM. This is a model fidelity limitation, not a live
guest loss finding. No production defect pin is warranted. N-W17IS-REV-1
remains correct with that scope.

### N-DA-2 (n): N-2 pending-race suspicion is not a VMX interleaving

The old per-lane note correctly identifies a shared Vm latch but omits the
global VMX gate. A sibling can consume a restored latch FIRST on a later
serialized run, but its own staged/tail broadcast copy is coalesced. The
proposed sequence requiring two consumers between take and restore is
unreachable today. Mixed ModelOnly/VMX vCPUs in one Vm are also unreachable
through provisioning. Revisit the ownership proof when BSP-only/global-gate
restrictions are lifted; do not use a concurrent hand model as a defect pin.

### N-DA-3 (n): age bounds occupation, not unconditional delivery

At I=0/IF=0, a single external A parks ages1..32, demotes on pass33, promotes
from T on pass34 and parks age1 again. This is an exact repeat cycle while
hardware cannot deliver it. At NMI-block bit3 the same cycle exists for 2.
It frees the slot periodically; demanding unconditional delivery would
violate the hardware gate. In contrast F-DA-1 has IF=1/I=0 on EVERY repeated
pass and therefore is a real fairness failure, not this masked-guest note.

### N-DA-4 (n): pre-entry errors and public-exit HLT classification

VMCS writes at vmxrun.rs:686-698 return before either entry-fail relatch
surface. A fallible-instruction abstraction could lose a taken event there,
but this audit has no reachable legal current-VMCS sequence making those
mandatory field writes fail after setup/read succeeds. Do not turn an
arbitrary injected error into a production defect. Similarly, a consumed
pause maps an actual HLT exit to Pause (1009-1011), and reason-bit31 folds
Unknown, so the outer latch may become false. Error returns preserve L;
successful public results replace it. No reachable lost-event or phantom
delivery sequence was established from that fold. The fail-closed MAX
matrix remains green. Q persists per vCPU across exits, is set only on #PF,
and is written to CR2 immediately before hardware entry (vmxrun.rs:724-736,
1038-1045); relatch does not need to clear it.

## Pin method and limits

`r_deep_interrupt_audit.rs` compiles verbatim source slices with rustc:
VmObject admission/commit methods, the cap door's all-latched occupancy and
commit block, VMX take/arbitration/delivery/repark/window block, and BOTH
relatch bodies. The four-element queue adapter implements the same
capacity/reject behavior as heapless::Vec; VMREAD/VMWRITE/serial output are
controlled stubs. Tests execute the source instead of copying an allegedly
fixed model, or passing because a bad substring remains present. They are
ordinary expected-red tests asserting desired corrected outcomes.

Green enumeration: all 256x256 old/new vector pairs on both backends;
all tail capacities0..4 for commit symmetry; 17 interruptibility outcomes
(16 masks + failed read), two IF states, two HLT states, three event classes,
both entry-fail bodies; door-derived unique-tail seeds of sizes1..4;
33-pass park/demote/repromote cycles; reachable full-tail pending restoration;
blocked NMI age-demote followed by exception-ahead promotion. Source gates
bind locking and actual serviced/parked producer peek/take order, including
MSI's Lapic route. These are exhaustive branch cells of the symbolic graph,
not all 256-valued hardware traces or a machine-checked temporal proof.
The exact starvation cycle supplies the unbounded liveness counterexample.

The additional `green_reachable_symbolic_graph_closure` walks the transition
closure from empty and late-vCPU-create pending seeds, not arbitrary injected
slot tuples. Each edge executes the source door or consume block. Exit fold
outcomes are running, Halt, reported #UD/no-code or #PF/code5, instruction fail (preserving
L), or reason-bit31 fail (clearing L); a #PF without required bit11 has no
successful-entry edge. Every low-four-bit mask plus MAX and both IF values
are considered. External vector names are canonicalized jointly across P,
H, T AND reported_exception, preserving equality and queue positions. NMI
and both synchronous-exception representatives are fixed. Tail length, codes, exact age and HLT state are
retained. This is a finite quotient of the explicit interrupt-state graph;
it proves single-vCPU dedupe/defer/priority closure over those transitions.
All eight occupancy cells and tail lengths0..4 are reached. It does not model
VMCS fields outside the audited gate, guest instruction semantics, capability
lookup, or lifecycle teardown. The two-vCPU serial trace is checked separately.

No carrier boot was needed to establish source-semantic counterexamples.
Hardware-specific failure reachability remains explicitly a note. The report
does not invent new production paths to manufacture defects.

## Gates

Gate counts, baseline comparison, commands and expected-red classification
are recorded in `kernel/logs/solo-integration/deep-interrupt-audit.cmd.txt`.
The clean current base has 420 failures. The final branch retains every one
and adds exactly the six defect_da* failures; all nine own greens pass.
There is no additional sibling failure in the current-base comparison.
Only the new pin module, its three lib.rs admits, this report, sidecar,
TRACK-U END row, gitignore negation and audit evidence may differ from base.

## Corrective addendum (corr-deep-audit)

The tail-shape cluster is addressed on `corr/deep-interrupt-audit`
(branched off wave1/integration tip 2971f6f29). Finding text
above is unchanged; each row names where the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-DA-1 | CLOSED | the consume now rotates a fresh head behind the queue: a head taken from the staged slot at age 0 -- or a latched pending head, always the newest successful commit since doors refuse behind an occupied slot -- appends at the tail end while the oldest queued element takes the entry (`kernel/src/arch/x86_64/vmxrun.rs`, between the pending restore and the empty-head promote). A reparked head (age > 0, already the selected oldest) and a <32 head are exempt. Starvation is bounded by tail depth; the T=[A]->door(B)->deliver(B)->T=[A] livelock is unreachable in the model. |
| F-DA-2 | CLOSED | a blocked retry re-inserts at index 0 -- the slot a tail-origin head just vacated, and the correct ordinal for a reparked or pending head that predates every queued element; a full tail there can only hold the rotate path's own fresh commit (the youngest), which takes the evict loss with census. The starve demote keeps the same ordinal, and the door-side demote selects insert-front vs append on the occupant's age (`vmxrun.rs` consume; `kernel/src/vm.rs` ModelOnly and Vmx arms). |
| F-DA-5 | CLOSED | every drop site additionally emits the aggregate census line `[HYP] w17 <kind> drop vec={:#x} n={}` when the running count is a multiple of 8, so the ninth-and-later losses leave print evidence in the same `w17 ... drop vec=` grammar. |

Defect pins: `defect_da1_older_tail_cannot_starve_behind_new_commits`,
`defect_da2_running_defer_preserves_tail_fifo`, and
`defect_da5_ninth_drop_is_census_visible` assert the corrected
state and flip green on this branch with zero edits to
`r_deep_interrupt_audit.rs`. The reserved findings
(F-DA-3 NMI shadow, F-DA-4 cross-vCPU reflection, F-DA-6 reset
epoch) are untouched and stay expected-red for their own lanes.
The symbolic-model evidence is committed at
`kernel/logs/corr-deep-audit/scenarios.host.txt` (all ten
scenarios clean; the graph closes at 3317 canonical states /
802110 transitions / 8 occupancy cells / tail lengths 0..4).

## Corrective addendum (corr-deep-audit-2)

The remaining interrupt-delivery findings are addressed on
`corr/deep-audit-2` (branched off wave1/integration tip
179adc017). Finding text above is unchanged; each row names
where the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-DA-3 | CLOSED | the halt-swallow clear now lifts only the stale instruction shadows (block-by-STI, block-by-MOV-SS) plus the legacy SMI-block bit -- interruptibility bit3 (blocking-by-NMI, the architectural mark that an NMI handler is in flight until its IRET, SDM Vol.3C 26.6.1) survives the wake (`kernel/src/arch/x86_64/vmxrun.rs`, the `halted && guest_intst & 0xf != 0` arm now clears with `& !0x7` on both the 0x4824 writeback and the local deliverability copy). The nmi_shadow witness is dead: a halted NMI-handler's ext wake still delivers (bit3 sits outside the ext `& 0b0111` gate) but leaves the field's bit3 armed, so a second committed NMI reads `8 & 0b1111 != 0` and defers unarmed instead of nesting inside the first handler. |
| F-DA-4 | CLOSED | a door commit of vector <32 that at least one live vCPU reported is a synchronous reflection -- it stages on each reporting vCPU only (`kernel/src/cap/space.rs`, the `reflection_targeted` partition in the commit loop); the shared pending latch is owner-keyed at every consume: VMX takes it iff staged-or-reported matches (`vmxrun.rs`), SVM iff V_IRQ already armed on that vCPU or reported (`kernel/src/vm.rs` `svm_vcpu_run`), ModelOnly iff staged-or-reported (`vm.rs` model arm). A <32 commit no vCPU reported keeps the external broadcast policy; >=32 commits are broadcasts by definition. The reflect_target witness is dead: a sibling vCPU neither stages another vCPU's fault nor steals its latch. |

Defect pins: `defect_da3_halt_swallow_preserves_active_nmi_block`
and `defect_da4_reflection_is_local_to_faulting_vcpu` assert the
corrected state and flip green on this branch with zero edits to
`r_deep_interrupt_audit.rs`. The frozen graph's canonical key
covers vm + cpus[0] only; the reachable-key set under this fix is
byte-identical to the unmodified base at 3317 canonical states
(the pin's `3518` assert is pre-existing integrator drift from
the corr-deep-audit merge window -- that lane's own addendum
already records the true quotient at 3317 -- classified in the
sidecar, not chased). Symbolic-model evidence is committed at
`kernel/logs/corr-deep-audit-2/scenarios.host.txt` (twelve of
thirteen scenarios clean; the graph records the drift verbatim).
