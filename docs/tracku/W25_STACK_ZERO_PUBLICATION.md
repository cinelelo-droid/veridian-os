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
If address conversion fails, the unpublished page remains reserved, a PMM
diagnostic records it, and None is returned. Reinserting it into the intrusive
free list also requires a valid direct-map address, so this refusal performs
no free attempt. There is no recovery queue. This path never returns uncleared
data or creates a user mapping. PMM already uses the serial diagnostic edge.
Clearing adds bounded work under the existing lock: 4 KiB per allocation,
16 KiB for the four-page component stack. General/color allocations and
FrameAllocator traits keep their previous behavior.

The driver executes actual VMM/map/journal/unwind bodies plus the new PMM
zeroing method and both caller allocation tails. Host allocation is an
explicit adapter: real aligned backing begins filled with 0xa5, with
budgeted allocation and recorded live/free identities. Kernel buddy-list
mechanics are not reimplemented as a claim of allocator coverage. Address
conversion and a free-attempt counter are fault adapters. The flush adapter reads
all 4096 bytes through the actual live translation while the user leaf is
present. Only privileged invalidation, allocator backing, teardown and
address faults are adapted; no hardware TLB or user-mode execution
claim is made. ELF load, authority checks and full bind commit are outside
this replay. Root/table/data backing is freed only between isolated cases.

The 19 common cases give baseline 17 passed / 2 failed, head 19 passed /
0 failed. Seventeen prior lifetime/classifier controls remain intact. The
head also runs three private-allocation/automatic/component conversion cases, total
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

## Clean paired host execution

Both source trees, docs and HEADs stayed unchanged throughout these full
serial-test runs. Host cargo ran from neutral /tmp with CARGO_INCREMENTAL=0
and RUST_MIN_STACK=16777216; the two heavy compilations were serialized.

| Exact revision | Passed | Failed | Ignored | Test time |
| --- | ---: | ---: | ---: | ---: |
| 8f2f5163 (clean published base) | 13,093 | 930 | 19 | 1844.24 s |
| e94765b8 (clean initial zeroing content) | 13,092 | 935 | 19 | 1838.85 s |

There are five head-only failures and no base-only failures. One is the
component audit's literal pmm.allocate(0) reference. It now names the
zeroed-page acquisition; every ordering, rollback and residual assertion
is preserved. The other four existing memory audits correctly reject the
new helper's silent free-result discard. The post-suite guard repair
retains and diagnoses the unpublished page instead of attempting a refund.
The allocator's intrusive push_free writes through phys_to_ptr, so a
failed checked direct-map conversion cannot justify that write either.
This is a guard-path repair, not an exception added to those four audits.
They remain verbatim and are replayed explicitly on the final source.

Of 930 common failures, 668 normalized witnesses are identical and 262
change in 30 distinct delta groups. Every group was inspected. Groups
1/2/5/6/7/9/12/13/18/20/21/22/24 are inherited numeric/row censuses;
3/4/8/10/11/14/15/16/17/25/26/27/28/30 are already-red historical scope
windows admitting the new PMM file (group 14 also sees the two callers).
All long path-array differences were checked: only PMM is added, nothing
removed. Group 19's historical unsafe-marker coverage uses old file/line
coordinates; moving the zeroing site shifts its count. Group 23 counts
stale source citations; group 29 is an already-red fixed-index syscall
anchor. No additional behavior failure was identified in these common
witness changes. Normalization changes only repository/target paths and
panic thread IDs; raw witnesses and complete grouped deltas are archived.
The inherited non-UTF8 kernel/src/test.rs remains byte-identical; newline
and Rust lines() censuses still differ by one in the mega2 witness.

The full pair above predates the guard repair and the single component
audit re-aim. The complete suite is not rerun after those changes; final
live-body replay, the five newly failing audits, earlier lifetime controls,
kernel builds and ABI provenance are validated below. The global suite is
not claimed green, nor is a post-repair global failure count inferred.

## Final guard and negative-control scope

Final replay keeps the 19 common scenarios and runs three private-page
controls, 22 in total. Conversion refusal is checked independently through
the automatic and component callers: both retain the unpublished frame,
never map it, and perform zero free attempts. Component teardown still
runs. The 17 earlier retention scenarios remain unchanged and pass.

The final portable mutant builder is
kernel/tests/r01a-host/fixtures/mutate-stack-zero-publication.py. It accepts
the live-body generated Rust source and an output directory. Each caller's
raw-allocation regression, a 4095-byte clear, and a conversion guard bypass
must produce failing assertions. The bypass keeps its backing live.
The initial e947 conversion mutant returned a frame after freeing its host
backing; that receipt is superseded and is not used as valid evidence.
Original receipts remain archived, with final-* files recording the safe
rerun and exact source hashes. No production mutation is used for controls.

The guard adds three production lines over e947, only in PMM. Active mm/
LoC is 6,883 and kernel/src newline LoC 167,392; file/unsafe/asm totals are
unchanged. SYS_TCB_CONFIGURE's frozen body and its existing naming record
are byte-identical to e947, so this guard needs no extra manifest amendment.
Build, scoped host and committed-provenance receipts follow after execution.

## Final validation receipts

Final kernel check passes in 1.39 s; the eleven-package featured check
including component-manifest passes in 2.64 s; the featured kernel release
build passes in 24.50 s. The flags are r02b-i1-logical-topology, pci-program,
iommu-program-confirm, hypervisor-svm, hypervisor-vmx, vspace-map-anon,
bringup-self-tests and component-manifest.

The final host selection gives 55 passed / 0 failed in 3.87 s. It includes
all four new wrapper tests, earlier stack/Frame/huge/MMIO/table lifetime
lanes, ABI/VMM/reclaim controls, the exact loader historical-census test,
and all five head-only failures named in head-only.txt. The four inherited
memory audit assertions are unchanged. The component audit changes only
the allocation-method name and adds its re-aim comment. No unrelated
expected-red assertion or numeric threshold is weakened.

The generated-source controls produce these deliberate failures:

| Regression | Passed | Failed |
| --- | ---: | ---: |
| Automatic caller uses raw allocation | 19 | 3 |
| Component caller uses raw allocation | 20 | 2 |
| Allocator clears only 4095 bytes | 18 | 4 |
| Conversion refusal returns uncleared live backing | 20 | 2 |

Every mutant compiles and exits 101 through failing assertions. Final
driver and mutant hashes are in final-source-hashes.json and
final-negative-controls.log. The original baseline drive used cba195f5;
its four production inputs are byte-identical to clean base 8f2f5163,
as recorded in base-drive-source-equivalence.log. All raw originals stay
in /workspace/scratch/stack-zero-*. Checked-in copies remove only trailing
line whitespace and terminal empty lines; other characters are retained.
Paired-witness normalization is separately disclosed above. Sources are
also preserved in the scratch drive directories. No hardware boot,
TLB acknowledgement, user-mode execution or integration merge is claimed.

Committed ABI provenance at guard head
1c462495d6904d806995a78a809f9099bb03c95b is PASS: one manifest-touching
transition since 8f2f5163, e947's two drifted rows covered by its single
naming marker, and current derived surface identical to the manifest.
All earlier table/huge/Frame/stack-retention heads and integration snapshot
5d2b61e4 are ancestors. Publication is to corr/w25-stack-zero-publication;
integration remains pending. This final receipt commit changes only docs
and logs; the validated kernel and host-source bodies stay unchanged.
