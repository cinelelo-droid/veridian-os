# Private stack clearing before user mappings

Branch corr/w25-stack-zero-publication, based on published retention head
8f2f5163c7fcaaa9ec05d540ad5b8c160e8ea138. Integration snapshot remains
5d2b61e4; earlier table/Frame/stack-retention fixes are dependencies.

F-STACK-ZERO-1 (P1): SYS_TCB_CONFIGURE's automatic stack used recycled
PMM data, published its user/writable/NX PTE, then cleared the page. A
concurrent CPU using that VSpace could observe previous contents before
the clear; on a failed map, the after-map clear never ran. PMM allocation
pops an intrusive free-list node and marks allocation bits, without
clearing its recycled payload. The host byte probe observes 0xa5 at the
first map flush while the real installer has a present user leaf.

F-STACK-ZERO-2 (P1): component stack pages were never cleared, including
after successful mapping. All four pages retain their pre-allocation
pattern in the baseline drive. Pinned component hashes do not imply that
another allocation's data belongs in the component's stack. This is a
byte-initialization/ownership finding; no malicious component or hardware
exfiltration session was executed.

BuddyAllocator::allocate_zeroed_page reserves exactly one 4 KiB page,
checks its direct-map address, clears all bytes, then returns the physical
address. The callers already hold PMM.lock during their allocation blocks;
there is no nested self-lock or added lock edge. Both automatic-stack and
component allocation now use it. The later syscall zeroing block is removed.
The page remains private until its user PTE is installed. The existing RAM
allocator and initialized direct map supply its bounds/ownership preconditions.
If address conversion fails, a best-effort refund occurs and None is returned;
if refund refuses, the unpublished page remains reserved, with no recovery
queue. This path never returns uncleared data or creates a user mapping.
Clearing adds bounded work under the existing lock: 4 KiB per allocation,
16 KiB for the four-page component stack. General/color allocations and
FrameAllocator traits keep their previous behavior.

The driver executes actual VMM/map/journal/unwind bodies plus the new PMM
zeroing method and both caller allocation tails. Host allocation is an
explicit adapter: real aligned backing begins filled with 0xa5, with
budgeted allocation and recorded live/free identities. Kernel buddy-list
mechanics are not reimplemented as a claim of allocator coverage. Address
conversion and refund refusal are fault adapters. The flush adapter reads
all 4096 bytes through the actual live translation while the user leaf is
present. Only privileged invalidation, allocator backing, teardown and
address/refund faults are adapted; no hardware TLB or user-mode execution
claim is made. ELF load, authority checks and full bind commit are outside
this replay. Root/table/data backing is freed only between isolated cases.

The 19 common cases give baseline 17 passed / 2 failed, head 19 passed /
0 failed. Seventeen prior lifetime/classifier controls remain intact. The
head also runs three new private-allocation/conversion/refund cases, total
22 passed / 0 failed. All four component page payloads are checked, before
publication and after success. Four generated-source mutants test each
caller's raw-allocation regression, a partial clear and a conversion guard
bypass; production source is never mutated for these controls.

The prior retention fixture is mechanically re-aimed: extract the automatic
allocation at its stable let-stack_phys anchor, include the actual PMM zeroed
method when present, and adapt checked direct-map conversion to real host
backing. Its 17 existing assertions and lifetime scenarios stay unchanged
and pass on the corrected source. No inherited defect assertion is weakened.

The section-13 record names only body SYS_TCB_CONFIGURE. The automatic stack top
/ manual 0 / MAX refusal, register arguments, authority, stack addresses,
flags and W^X remain unchanged. A single zeroing unsafe write moves from
the syscall module to the allocator; total unsafe-site count is unchanged,
and the component module continues to forbid unsafe code. Active R0_14
mm/syscall LoC and unsafe composition cells plus total LoC are re-derived;
historical markers stay verbatim. Scoped body/record rebake, kernel builds,
negative controls, host regressions and comparison receipts are recorded
below after execution. There is no hardware boot/TLB claim and inherited
host failures are reported honestly.
