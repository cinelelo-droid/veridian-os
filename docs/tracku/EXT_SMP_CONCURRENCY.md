# ext-smp-concurrency

Base: c257458651c033ccf06e2718da2f6584093abbb3, branch
feat/ext-smp-concurrency, PR base wave1/integration. The objective grants kernel
implementation scope and forbids new ABI rows. The frozen surface is unchanged;
the current ABI gate passes all 74 amendment-backed history transitions.
The carrier and complete pair use integration snapshot
744e8ff1414d41863633cc25f8073be3aad43a53. The final union also includes
ce49b875d594df5042b995a67f7e7cf708ab1685. This later carry changes other
personas, host tests and documentation; all concurrency ELF/carrier inputs
are byte-identical, certified in `late-integration-inputs.log`. Intervening
lanes and assertions are retained, including upstream corrective fixes.

## Implementation and bounds

`guest-apic-bus` adds VM-owned, destination-resolved private APIC mailboxes.
An ordinary guest ICR store queues only its recipients. It never uses row 56's
VM-wide pending shadow, a staged head or a tail. The target latch protects
claim through entry/capture and INIT. Claim rollback, EOI, IF and interrupt
shadow are target-local. HLT polling preserves the actual sleep fence and
creates no backend census event. Row 94 clears the target's private bus state
inside the existing INIT transaction. No scalar syscall argument changes.

The normative contract is `docs/ring0/GUEST_APIC_BUS_CONTRACT.md`. Physical and
flat logical xAPIC, x2APIC destinations and four shorthands are modeled;
clustered xAPIC is a named unresolved bound. SVM private NMI entry is refused
until a virtual NMI mask lifecycle exists. The decoder accepts bounded 32-bit
long-mode stores through four-level paging. Unsupported instructions keep the
previous trap. SVM intercept bitmaps opt in to port I/O and the MSRs owned by
the Linux model; syscall MSRs remain native VMCB VMLOAD/VMSAVE state.

Both backend run arms remain on host CPU zero. Two independent guest streams
interleave at VM exits; no simultaneous physical-host execution is claimed.
Kernel `concurrency exit` sequences count actual successful hardware exits,
exclude empty HLT polls and failed entries, and attribute the source table
slot. Legacy VMM counters count run-door returns and dispatches; they are not
substitutes for the kernel census. Deferred AP global-device exits are handled
by the common models with AP-cap replies and no second backend entry.

The Linux persona pins a parent to CPU 0 and a forked child to CPU 1, verifies
`getcpu`, uses a shared reserved page at 0x06000000, and parks the child on a
separate shared anonymous futex page. Linux cannot derive a shared futex key
from the PFN-mapped `/dev/mem` door. The child masks its local timer before
parking; the parent masks its own local timer during idle polling and the
explicit ICR write, then restores it immediately. This removes scheduler
timer IPIs from the checked wake window while the BSP continues executing.
Four consecutive checked idle replies allow a timer IRR occupant queued before
the mask to finish; masking itself does not discard that event.
After a checked AP-idle reply, the parent writes xAPIC ICR-high dest=1
and ICR-low fixed RESCHEDULE_VECTOR 0xfd, shorthand=none. The wake uses no
warm INIT/SIPI. The two processes then alternate 24 spinlock acquisitions
each. Every port-0x507 handoff is checked against the captured exit source,
CPU identity, lock, turn, page count and per-CPU writes before the census mark.
The final mark requires checked wait status and exact page/census agreement.
The feature's guest command line disables unused PCI probing and legacy UART
enumeration; earlycon and the persona's raw UART remain active. The carrier
therefore makes no PCI workload claim.

## Source-executed products

The new products execute the live pure bus and the existing production
delivery/INIT and VMCS capture/re-author projections. Scheduling boundaries
are explicit abstract instructions; these are finite safety proofs, not
hardware stress tests or eventual-progress proofs. Intel VMCS routines are
source-executed locally; this AMD-only host supplies no Intel runtime evidence.

| Product | Closure or cases | Result |
| --- | --- | --- |
| Destination isolation | 104448 cases, both senders, every vector, four shorthands, physical xAPIC/x2APIC and flat logical | 0 recipient mismatches |
| HLT race | 20 states / 46 edges, including post-HLT claim and IF=0 masked edges | 0 lost-wakeup edges |
| Concurrent delivery/INIT | 2784 states / 30536 edges; 2784 active-target refusals, 48 INIT edges with BSP head+tail, 732 failed claims | 0 sibling contamination |
| Concurrent VMCS switching | 520 states / 1038 edges, 194 displaced-actor waits, 9 live capture/re-author fields | 0 sibling image writes |
| SVM prerequisite fixes | 5126 source-executed cases | all fixed-state assertions pass |

The original products retain their assertions and pass: delivery 4178/289896,
locks 244/710, IPI 7/4032, reflection 256 cases, capacity 2040 cases;
lifecycle 354/1408, extended state 1394/10261, evolved registers 72 cases.
The previous INIT extension also passes: delivery 10268/726876, merged locks
513/1373, target protocol 105/170, lifecycle 613/3404, extended state
2278/19532, guards 24576 cases and warm ownership 512 cases.

## Real SVM findings

`tools/check-ext-smp-defects.py` extracts production functions and run
epilogues from the current source or an exact git revision. It executes the
same fixed-state assertions against c25745865 and the corrected source.
`defects-base-expected-red.log` records four semantic assertion failures;
`defects-current.log` records four passes. A compile failure is not accepted
as an expected-red witness.

| Finding | Base witness | Correction |
| --- | --- | --- |
| F-SMPC-1 | guest EFER write 0x901 leaves 0x901, required state is 0x1901 | setter preserves required SVME; sreg door delegates to it |
| F-SMPC-2 | INTR/NMI absent at VMCB MISC1 0x0c, erroneously authored at MISC2 0x10 | correct word, preserve unrelated bits |
| F-SMPC-3 | intercepted IO at RIP 0x1000 resumes at 0x1000 instead of EXITINFO2 0x1002 | validated instruction-only retirement; async and nested faults do not advance |
| F-SMPC-4 | shared shadow already drained, but sibling's armed V_IRQ is cleared | preserve that vCPU's armed control/vector until acceptance |

The concurrent closures find no additional reachable violation. These four
prerequisite defects are distinct from the already closed F-SMP-1/2/3 findings.
The carrier additionally preserves read-only EFER.LMA in its MSR shim and uses
captured EFER on reads, rather than an earlier userspace copy.

## Native carrier evidence

`kernel/logs/ext-smp-concurrency/svm-review-tip-confirmation.log` is the final verbatim
AMD SVM nested-KVM run; SHA256
`73278e88b362d86e9b03eeffb889113867f56c471abd2099c6d69d0f66e5a54d`.
`tools/check-ext-smp-carrier.py` independently derives the census and ordering
from that file. It only joins VMM line fragments interrupted by the known
kernel IPC-timeout diagnostic; the captured file is never rewritten.

| Anchor | Raw line or result |
| --- | --- |
| Checked cpuhp=5, child-ready=1, real AP HLT | 16284; AP RIP 0xffffffff822b56cf (`pv_native_safe_halt`), BSP user RIP 0x40154d |
| Ordinary physical destination 1, shorthand none | 16288; raw 0x1000000000000fd, targets=0x2, other-parked=0x2 |
| AP accepts vector 253 | 16290; after the targeted ICR |
| Shared futex waiter wakes | 16299; count=1, rc-checked=1, before the first handoff |
| Actual port-0x507 handoff exits | 48 alternating source/value pairs; sequences 13611..13752; 47 source switches |
| Checked guest PASS | 16515; door count=48, writes=24/24, CPU IDs=0/1 |
| Actual backend exits | 16517; 13932 total = BSP 7962 + AP 5970; empty polls and failed entries excluded |
| VMM page verification | 16518; lock/count/identity/writes/child status checked before verified=1 |
| Warm startup after ordinary wake | 0 INIT/SIPI; warm attempts/commits/restarts/refusals all zero |

The guest kernel is Linux 7.1.13 with its matching System.map. Guest bzImage
SHA256 is `fff456431d7ac7a4e587808ce9c22271226e8ff3cbef96ae242579946f31bc3f`.
The host exposes AMD SVM and no VMX. Intel VMCS safety has source-executed
evidence only. There is no two-host-CPU runtime claim or unbounded liveness
claim.

An earlier run of this same final source, `svm-review-tip-carrier.log`, was
rejected by the strict gate before the child-ready HLT: the AP's early EFER
WRMSR operand was 0xffff888000098000 and its next entry was invalid. Its
verbatim SHA256 is
`9e95ecc69834f31e82e67acd73b62fa2a978ac4a062f449b62b51aec171d9201`.
The runner's teardown marker alone was insufficient; this run supplies no
concurrency verdict. The confirmation run above passed with unchanged source.
The startup discrepancy is not isolated to a production transition and is not
claimed as a fifth fixed finding. Repeatable startup under arbitrary host
schedules remains outside the single successful carrier claim.

The final FEATURED union (`ext-smp-concurrency,w22-virtio-console`) has 138
PT_LOAD pages (113+14+11), plus 16 stack and one DDENV page: demand 155.
The live band 3888..4047 has capacity 159; required edge 4043 fits. The loader
span change arrived through integration; this lane authors no loader span or
historical provenance pin change. ELF SHA256 is
`18f2ccdca00afa446ff2d611e6d7d4fd0a1cbf6d171028b7df3e36b23f51dd02`.
The actual carrier ELF has 134 PT_LOAD pages (110+14+10), demand 151,
SHA256 `6f147bba99b70b905b3597968b4ebee3bee7dc67c0ce5964684d60d3347a497e`.

The original-base carrier fixture remains verbatim as
`svm-exclusive-carrier.log`, SHA256
`b1de7b2da2ca693a23bac83e805faee54176132869a7ded116870bfe17e7c94d`.
It independently passed 48 handoffs and the strict parked-target gate. Its
paired complete suites are preserved separately: base 10476 passed / 725
failed / 19 ignored; implementation 10460 / 749 / 19, all eight added tests
green. Every one of the 24 newly-red names is classified in
`original-suite-classification.txt`; one scope/history pin observed the
integration ref advancing. A second complete pair uses pinned 7e11d7914:
base 10548 passed / 763 failed / 19 ignored; current 10533 / 786 / 19,
all eight added tests green, 23 newly-red names classified, no healed tests.

The final complete pair pins 744e8ff14, with no filters: base 10656 passed /
819 failed / 19 ignored (11494 tests); current 10644 / 839 / 19 (11502 tests).
All eight added tests pass; 819 reds are inherited, 20 are newly red, and none
are healed. `review-tip-suite-classification.txt` retains every actual new
assertion and its reason. Five newly encountered scope pins explicitly demand
zero changed kernel paths; the objective grants those implementation changes.
The remaining new reds are historical lexical needles displaced by the real
fixes or opt-in dispatch. No original assertion is changed. The global suite
is red; the complete-diff classification gate and all named semantic products
pass. The final selected regression run passes 32 tests, including the eight
new tests and the original product regressions.

After the ce49b875d carry, the six changed host modules were compared against
a clean ce49b875d worktree: 74 unique names, base and current both 67 passed /
7 failed, zero new reds or heals. Rust substring filters repeated eight corr
memfd cases; every repeat agreed, and the checker validates each of the six
harness summaries before counting unique names. `late-selected-gate.log`
explicitly identifies this as a selected comparison. The complete-suite
numbers above remain pinned to 744e8ff14. The 32 semantic regressions also
pass on the merged tree (`regression-products-late-merge.log`).

The publication carry to 80d0f35ac (merge394ae55fb) adds audit-merge-37 and
record repairs, with zero concurrency compiled/carrier input changes
(`audit37-integration-inputs.log`). Its separate 16-test selected pair is
base 16 passed / 0 failed and current 13 / 3: the three new reds are exact
historical censuses, declaration1120 versus1118 (guest_apic plus the new
test module), defect text sites782 versus780 (two new semantic test functions),
and ledger rows901 versus900 (the singleton new lane). Every assertion is
retained and classified in `audit37-suite-classification.txt`. Audit-37's
restored junctions, admissions, sorted positions and bookkeeping pass.
These selected results do not replace the complete pair at 744e8ff14.
The FEATURED union is rebuilt and measured at the publication tree;
`stage-span-union-publication.log` confirms the same SHA256 above and demand155
within capacity159, byte-identical to the fully paired snapshot ELF.

Commands, gate exits, deterministic rebuild hashes and paired-suite
classification are recorded in
`kernel/logs/solo-integration/ext-smp-concurrency.cmd.txt` and the evidence
directory. Chronic historical lexical/provenance reds remain visible;
their pins are not rewritten to make this change look green.
