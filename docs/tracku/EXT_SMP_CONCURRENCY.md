# ext-smp-concurrency

Base: c257458651c033ccf06e2718da2f6584093abbb3, branch
feat/ext-smp-concurrency, PR base wave1/integration. The objective grants kernel
implementation scope and forbids new ABI rows. The frozen surface is unchanged;
the current ABI gate passes all 74 amendment-backed history transitions.
The final union includes integration tip 7e11d791444670748d884b6a7b1456d52073d10e;
all intervening lanes and their assertions are retained.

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

`kernel/logs/ext-smp-concurrency/svm-quiescent-carrier.log` is the final verbatim
AMD SVM nested-KVM run; SHA256
`8f12c046a8f77c59f7325caf44a8b9bca227ef0b738a78f802becab7f3b66de0`.
`tools/check-ext-smp-carrier.py` independently derives the census and ordering
from that file. It only joins VMM line fragments interrupted by the known
kernel IPC-timeout diagnostic; the captured file is never rewritten.

| Anchor | Raw line or result |
| --- | --- |
| Checked cpuhp=5, child-ready=1, real AP HLT | 14856; AP RIP 0xffffffff822b56cf (`pv_native_safe_halt`), BSP user RIP 0x40154d |
| Ordinary physical destination 1, shorthand none | 14865; raw 0x1000000000000fd, targets=0x2, other-parked=0x2 |
| AP accepts vector 253 | 14867; after the targeted ICR |
| Shared futex waiter wakes | 14876; count=1, rc-checked=1, before the first handoff |
| Actual port-0x507 handoff exits | 48 alternating source/value pairs; sequences 11742..11889; 47 source switches |
| Checked guest PASS | 15097; door count=48, writes=24/24, CPU IDs=0/1 |
| Actual backend exits | 15099; 12074 total = BSP 6969 + AP 5105; empty polls and failed entries excluded |
| VMM page verification | 15100; lock/count/identity/writes/child status checked before verified=1 |
| Warm startup after ordinary wake | 0 INIT/SIPI; warm attempts/commits/restarts/refusals all zero |

The guest kernel is Linux 7.1.13 with its matching System.map. Guest bzImage
SHA256 is `fff456431d7ac7a4e587808ce9c22271226e8ff3cbef96ae242579946f31bc3f`.
The host exposes AMD SVM and no VMX. Intel VMCS safety has source-executed
evidence only. There is no two-host-CPU runtime claim or unbounded liveness
claim.

The final FEATURED union (`ext-smp-concurrency,w22-virtio-console`) has 135
PT_LOAD pages (110+14+11), plus 16 stack and one DDENV page: demand 152.
The live band 3888..4044 has capacity 156; required edge 4040 fits. The loader
span change arrived through integration; this lane authors no loader span or
historical provenance pin change. ELF SHA256 is
`5b816a2f4865050851fa230c1ee198328a16d9384bc3e52a58ac83f92fe35843`.

The original-base carrier fixture remains verbatim as
`svm-exclusive-carrier.log`, SHA256
`b1de7b2da2ca693a23bac83e805faee54176132869a7ded116870bfe17e7c94d`.
It independently passed 48 handoffs and the strict parked-target gate. Its
paired complete suites are preserved separately: base 10476 passed / 725
failed / 19 ignored; implementation 10460 / 749 / 19, all eight added tests
green. Every one of the 24 newly-red names is classified in
`original-suite-classification.txt`; one scope/history pin observed the
integration ref advancing. The final complete pair uses pinned 7e11d7914.

Commands, gate exits, deterministic rebuild hashes and paired-suite
classification are recorded in
`kernel/logs/solo-integration/ext-smp-concurrency.cmd.txt` and the evidence
directory. Chronic historical lexical/provenance reds remain visible;
their pins are not rewritten to make this change look green.
