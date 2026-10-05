# Private guest APIC transport

The `guest-apic-bus` kernel feature enables a VM-owned ICR bus. It adds no
syscall row or scalar ABI field. Row 56 retains its VM-wide broadcast contract.
The new mailboxes do not use its pending shadow, staged head, or tail queue.

Each populated vCPU table slot is its physical APIC ID. At most sixteen IDs
exist. Every ordinary ICR-low write is a send, including identical writes.
Fixed, lowest-priority and NMI requests resolve physical destinations and all
four shorthand encodings before changing recipient state. Physical xAPIC
destination 255 and x2APIC destination 0xffffffff are broadcast. Flat xAPIC
logical destinations use each recipient's LDR; unsupported clustered xAPIC
destinations remain unresolved. Lowest priority selects the lowest PPR and
breaks a tie by APIC ID. IRR repeats coalesce, distinct vectors remain distinct,
and an EOI clears the highest ISR priority. Reserved delivery modes and illegal
fixed vectors are refused by the pure bus model.

INIT deassert and SIPI are startup dispositions, never ordinary interrupts.
The existing userspace startup controller and row-94 INIT/release transaction
own the two-CPU startup path. INIT reset clears only the target's private APIC
state while its latch remains held. Release removes the target startup fence.
VM reset clears all private APIC mailboxes before publishing its generation.

The lock order is target vCPU latch, then the VMX run gate where applicable,
then the VM's APIC bus mutex. Sending takes the bus mutex and never acquires a
sibling latch or CAP_SPACE. Claiming an event removes its IRR bit before entry;
a concurrent same-vector send may set that bit again. Instruction failure,
guest-state failure and interrupted delivery return the claim to the same
target. A successful entry accepts it into that target's ISR. Every claim's
drop path returns an uncommitted event. INIT cannot commit against an in-flight
target, including a target with a claim; the BSP can continue during AP INIT.

HLT is an actual sleep fence. Its intercepted instruction retires, but another
run request executes no following instruction while the target has no
deliverable event. IF=0 or STI/MOV-SS blocking preserves a masked fixed IPI in
IRR. An event arriving before or after the HLT exit is reconsidered on the next
run. Empty polling returns the existing Halt result and preserves the fence;
it does not create a backend-exit census entry.

Long-mode xAPIC ordinary ICR and EOI stores are decoded from guest RAM through
the guest's four-level page tables. Supported stores finish in the kernel and
report the hardware EPT/NPF reason through the existing Unknown exit variant.
Configuration and startup stores retain their userspace trap and update only
an idempotent kernel shadow. x2APIC writes use the existing intercepted MSR
operand. Unsupported instructions, paging modes and destination modes retain
the prior trap. No speculative instruction length or data operand is used.

The kernel shadows each target's LVT timer and TSC deadline so timer events
also stay private. Deadline mode compares the guest's unoffset TSC. Count mode
uses the existing model's named virtual service clock: 2,500,000 timer ticks
per target run service, divided by DCR. This clock is not wall-clock APIC bus
timing. Periodic expiry preserves reload residue; masked expiry asserts no IRR
bit. A pending vector is the vector at expiry, not a later LVT value.

VMX NMI blocking comes from the target's evolved VMCS interruptibility image.
SVM currently refuses private NMI entry because its virtual NMI mask lifecycle
is unimplemented; its pending request remains queued. Fixed IPI entry on SVM
uses EVENTINJ after checking IF and interrupt shadow. Its ordinary instruction
intercepts retire using validated NRIP (IOIO uses EXITINFO2). Invalid entries,
nested faults and asynchronous interrupts retire no instruction.

Under this opt-in feature, SVM initially traps all guest port I/O and the
APIC-base, TSC-deadline, EFER, FS/GS-base and x2APIC MSRs owned by the Linux
model. Explicit intercept doors may still edit those bitmaps. STAR, LSTAR,
CSTAR, SFMASK and KERNEL_GS_BASE retain native VMLOAD/VMSAVE ownership; the
userspace device model must not swallow those syscall state writes.

Both hardware backends remain bound to host CPU zero. VMX serializes the entire
current-VMCS selection, re-author, entry and capture span. The carrier's
concurrency consists of two guest instruction streams interleaved at exits;
it makes no claim of simultaneous host execution on two physical CPUs.

Architecture references: [Intel SDM](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html),
[AMD APM volume 2](https://docs.amd.com/v/u/en-US/24593_3.44_APM_Vol2).
