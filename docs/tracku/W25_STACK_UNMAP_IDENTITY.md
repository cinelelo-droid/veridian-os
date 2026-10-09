# Stack identity and acknowledged cleanup

Branch corr/w25-stack-unmap-identity, clean combined base
2eb110681cd4765711a60bfd6f427a8c5b95fbf0. It includes integration snapshot
2addd454 and published table/huge/MMIO/Frame/stack retention and stack
zeroing head 72ab898b. Integration conflicts are metadata-only unions;
both parent admissions and historical row comments are preserved. Active
cap/loader/component/total line cells are re-derived at the merged tree.
Incoming CRLF source and whitespace in upstream logs remain unchanged;
the new lane's diff is checked against the clean combined base.

F-STACK-UNMAP-1 (P2): release_provisioned_user_stack and delete_thread's
post-erase stack tail unconditionally unmap the recorded VA, then free
the recorded physical frame. A replacement can already occupy that VA.
SYS_TCB_CONFIGURE maps its fresh automatic stack at the deterministic
per-index VA before releasing the previous record. The scheduler also
erases the slot and drops both scheduler locks before its old stack
cleanup; another occupant may use that index and VA in the gap. Cleanup
must preserve the replacement leaf. The production-body replay maps old
and fresh pages through the real installer, then executes each old
consumer verbatim. Both baseline consumers remove the fresh leaf.

F-STACK-UNMAP-2 (P2, fault-conditioned hardening): an absent leaf is not
proof that old translations were invalidated. In a replay of a stale
cleanup record after an unmap timeout, the baseline NotMapped leg frees
the frame without a new invalidation. The head requires a fresh ACK or
retains it. This is a consumer-contract fault scenario, not two successful
delete syscalls, a proven public retry route, or a hardware exploit claim.

The private unmap_stack_page_expect method checks aligned geometry,
holds PAGE_TABLE_EDIT_LOCK across translate, conditional 4 KiB PTE clear,
and invalidation. A different leaf is preserved. Every Ok outcome includes
an acknowledged invalidation, including absent and replaced leaves. The
two consumers free the recorded private stack page only after that Ok.
Normal reconfiguration therefore reclaims the old page while retaining
the new mapping, without accumulating an old page on every success.
Timeout retains the old page, preserves any replacement, and propagates
the existing error. A matching huge leaf cannot be cleared as a 4 KiB
stack by unmap_page_no_flush; refusal retains the recorded page. Both
consumers retain their generation-exact CAP_SPACE consult, lifecycle
refusals, raw unpublished-page branches, and free-error diagnostics.
No scheduler lock is held across the VMM cleanup. No unsafe site, lock,
queue, syscall argument, status value or stack address is added.

The driver uses the actual VMM installer/journal/translation/unmap bodies,
the complete syscall helper, the scheduler's exact post-erase stack block,
and the earlier zeroing/retention replay. Aligned heap backing, PMM free
accounting, registry answers and TLB outcomes are explicit host adapters.
Registry queries assert CAP_SPACE is held; unmap flushes assert the edit
hold; recorded frees remain inside the lifecycle hold. Lifecycle answers
exercise control flow rather than the registry/tombstone implementation.
Thread erasure and authority checks are outside the replay: no scheduler
race, full syscall execution, user-mode execution or hardware ACK is run.
Private stack pages retain the existing single-binding ownership contract.

The same 44 common cases give baseline 36 passed / 8 failed and corrected
44 passed / 0 failed. Twenty-two earlier stack lifetime/zeroing cases
remain unchanged. Twenty-two cleanup cases cover both consumers: matching
ACK, replacement ACK/timeout, absent retry ACK/timeout, lifecycle refusals,
raw unpublished pages and refused PMM frees. The head adds two geometry
refusals, total 46 passed / 0 failed. They leave the original mapping and
data intact. There is no hardware TLB or boot claim. Timeout-retained
pages have no recovery queue; their RAM remains reserved conservatively.
For the cleanup contract, absence is not an ACK.

The selected merged-baseline host run gives 54 passed / 1 failed. The
failure is a composition conflict in the loader census: the pending lane
reads original a98ea254 bytes while upstream has re-derived its 23
numeric/token assertions for the healed integration. The source selector
now reads frozen 2addd454 for that one census; original BASE, original
report and every assertion remain unchanged. The stack-release audit's
one allocation-independent unmap reference now names the new method and
its expected-frame argument; its other assertions remain unchanged.

Frozen syscall bodies, declarations, wires, registers and naming rows are
byte-identical to the combined base: manifest unchanged. Existing generic
unmap_page and unmap_page_expect bodies also remain unchanged. Only VMM,
syscall/helpers and scheduler production files change. Active mm/sched/
syscall and total LoC cells are re-derived; historical comments stay.
Validation receipts live in kernel/logs/w25-stack-unmap-identity/. The
corrected selected host run passes all 60 tests, including five new pins
and the healed loader census. The same 49 related tests give 42 passed /
7 failed in both clean baseline and head. Six failure witnesses match
after thread/source-position normalization. The seventh is an inherited
historical recount assertion: its observed total moves from 167510 to
167532, the actual +22 production lines, while its old expected tuple
stays unchanged. All seven are recorded in related-comparison.txt;
unrelated historical defect assertions are preserved.

Four generated-source negative controls all compile and fail with exit
101 at the intended assertions: removing the identity comparison fails
four replacement cases; skipping absent/replaced invalidation fails eight
cases; discarding the invalidation error fails eight cases; disabling
geometry checks fails the two geometry refusals. The byte adapter samples
the owning whole page, so the unaligned negative control remains within
its heap backing. Production sources are never mutated by these controls.

Default kernel check, the eleven-package featured check, and featured
kernel release all pass on nightly-2026-09-02 for x86_64-unknown-none.
The featured set includes component-manifest, bringup-self-tests,
vspace-map-anon, both hypervisors and the topology/PCI/IOMMU flags. Compiler
warnings remain in the logs. source-verification.txt matches every replay
production-source hash and records the active cluster/total line counts.
The full ambient host suite is not rerun or claimed green; this lane uses
a clean baseline selection and focused behavior replay rather than
inferring a global failure count. The committed content ABI gate passes
at d47be1a3: frozen surface identical, provenance verified, no
manifest-touching transition or rebake needed. Receipt-only updates keep
all tested production bytes unchanged. Integration remains pending and
no QEMU/KVM run is made.
