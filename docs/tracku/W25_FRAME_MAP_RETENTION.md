# Frame data retention after refused host maps

Branch `corr/w25-frame-map-retention`, based on clean
`7e2abfe2438b087140c0f5d8e108ab82e2894aef`. Both integration aliases
still point to `a31977f0344d0eab0a687b5c53754b4ee9815fcc`; the base
includes that tip and the earlier 4 KiB/large/MMIO table-retention
corrections, which remain pending integration. They are dependencies:
the safe OOM/journal strings are preserved only after rollback ACK.

F-FRAME-RET-1 (P1): SYS_FRAME_MAP, SYS_VSPACE_MAP_FRAME and
sharedframe_map propagate a VMM error before adding FrameMapping.
A failed install can have exposed the data frame before both the
initial invalidation and rollback retry time out. Software tables
are restored, but absence of a PTE proves no remote invalidation.
With no success record, free_frame_object accepts reclamation:
a direct frame returns to the PMM and a carved child's object clears,
allowing its parent Untyped to reclaim the range later.

The checked-in driver executes live VMM installers, journal rollback,
translate/unmap, all seven map/record tails, FrameObject methods,
free_frame_object, unmap_frame_translations and the frame pin arm.
Host adapters provide aligned/zeroed table allocations, exact bounded
vector capacities, scripted invalidation results, registry states and
generation-checked object lookup. Data identities are PMM metadata,
never dereferenced; GuestMemory and scheduler fixtures are empty.
The SharedFrame post-map admission adapter records one frame mapping;
the syscall post-map admission tails are extracted verbatim. Authority
prechecks and complete SharedFrame transactions are outside this drive.
The host harness separately mounts real kernel CapabilitySpace source
and exercises its classifier and carved-parent orphan sweep.

The same twenty scenarios give baseline 5 green / 15 failed and
corrected 20 green. The baseline witnesses explicitly observe missing
objects and data returned to PMM after unproven invalidation. Controls
cover normal success/reclaim, no-publication OOM, partial-walk OOM with
ACK, and existing large-leaf collision preserving its neighbor. Faults
cover every served leaf size, IoMem, partial-walk timeout, root tombstone
or no registration, stale handles, repeated refusals, and a later
successful map/unmap that must not erase an older pin.

Each FrameObject carries one monotonic map_failure_quarantined bit.
The existing CAP_SPACE hold pins the backing object while the error
hook records it. Both direct free and reclaim_pins honor the bit;
carved children remain live, so existing generation-exact parent scans
keep their Untyped alive. No mapping slot is consumed on failure and
repeated refusals add no retention records. All seven constructors
initialize the bit false. No new lock edge is introduced.

Eleven exact VMM refusal strings are proven safe: the six existing
anonymous-map safe errors, four large-page alignment errors, and the
gigantic-leaf collision. Unknown strings retain by default. The legacy
"map shootdown failed; mapping rolled back" string retains even when
the internal rollback ACK actually succeeded: it has no typed proof
for the caller, matching the conservative anonymous-map precedent.
This policy costs availability after such failures. There is no recovery queue,
no clearing operation, and no reclaim guarantee for pinned data;
retention is bounded by occupied frame slots and their finite backing
ranges, including carved parents. Existing orphan sweep budgets apply.

The two syscall map-error return strings and all wire fields stay
unchanged. The section-13 record names exactly body SYS_FRAME_MAP and
body SYS_VSPACE_MAP_FRAME; their body hashes and the record are rebaked
through the scoped ABI guard. No syscall number, flags, register map,
success/refusal word, wire type, or authority rule changes.

There is no hardware TLB claim: these finite host cases establish
software ownership and refusal ordering. QEMU/KVM and multi-CPU
invalidation hardware are unavailable. Final gate and paired-suite
receipts are appended after execution; inherited failures are compared,
never represented as a green global suite.

## Validation before the paired full-suite comparison

Twenty live-body cases pass. Six own host checks, ABI semantic guards,
previous table-retention checks, VMM atomicity checks and real orphan
sweep regressions pass together: 41 passed / 0 failed. Default kernel
check, eleven-package featured check, and featured kernel release pass.
The scoped manifest rebake accepts only the two named dispatch bodies
and their naming record. A committed provenance replay follows below.

Four generated-source negative controls are rejected without mutating
production files: missing map-error hooks 5/15, direct free bypass 5/15,
unproven errors whitelisted 6/14, later safe refusal clears the pin 19/1
(pass/fail). Their source hashes and raw witnesses are recorded.
The baseline full suite has 13,023 pass / 875 fail / 19 ignored;
its clean source tree is isolated at the declared base SHA. The
corrected full-suite delta is pending, never inferred from targeted green.
