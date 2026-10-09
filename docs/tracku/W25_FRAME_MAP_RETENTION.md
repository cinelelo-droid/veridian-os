# Frame data retention after refused host maps

Branch `corr/w25-frame-map-retention`. Current integration snapshot:
`4e2ff5df`, incorporated after the first paired suite. The clean combined
baseline is `38888a429b07a65ebf7a9132d6b513c58649b3df`; tested production
head is `52296a4fa4a70bed2bcecf02626d60df1a4c4451`. Both include the
latest integration and earlier 4 KiB/large/MMIO table-retention fixes.
Those fixes remain dependencies, pending integration: safe OOM/journal
strings survive only after rollback ACK. The initial pair used clean
`7e2abfe2` and content `a06c02cb`; its receipts remain historical.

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

## Updated integration and final receipts

The merge with integration `4e2ff5df` brought its allocator reachability
refusal and safety/review records. Production merged without conflicts;
three append-only admission conflicts kept incoming records before this
lane's chronological END records. Every incoming evidence byte, including
its whitespace findings, is preserved. The feature delta against the
combined baseline changes only cap/space.rs and syscall/mod.rs in kernel
source. No feature code changed after the clean full-suite head.

Both updated twenty-case drives were repeated: baseline 5 pass / 15 fail,
head 20 pass / 0 fail. The four generated negative controls were rerun
against the updated bodies and rejected at 5/15, 5/15, 6/14 and 19/1.
Default kernel check (4.42s), eleven-package featured check (6.35s),
featured kernel release (33.63s) and committed ABI provenance all pass.
Only one manifest-changing commit exists in this lane; its two body
hashes are named by its companion section-13 record. The later merge
preserves that exact frozen manifest without another rebake.

Updated full pair, one test thread, clean source trees:

| tree | passed | failed | ignored | duration |
|---|---:|---:|---:|---:|
| baseline 38888a42 | 13,057 | 885 | 19 | 880.22s |
| production head 52296a4f | 13,060 | 888 | 19 | 906.04s |

All six new tests pass. There are zero base-only failures and exactly
three head-only failures, all checking the same cap/ cluster LoC cell:
r_corr_w5_sharedframe_nested::f1_r014_cluster_cells_reaimed,
r_rev_w5_sharedframe_nested::defect_n_w5sn_rev1_r014_cluster_census, and
r_w5_sharedframe_rights_narrowing::r0_14_cap_cluster_cell_tracks_space_rs.
The final metadata correction updates only the active R0_14 cap/ LoC
cell 19,119 -> 19,195 (+76) and syscall/ cell 11,860 -> 11,872 (+12),
with both derived from the live directories. Historical values and all
three assertions remain intact. A final combined run gives 44 passed /
0 failed, including all three repaired checks, six own checks, ABI
semantic guards, prior table-retention drives and orphan/VMM regressions.
The full suite was not rerun after this documentation-only correction;
its raw counts above describe the exact production-head run. The 885
baseline failures remain inherited, not represented as globally green.

Every common failure witness was compared. Repository/target paths and
panic thread IDs are the only normalization. Of 885 common failures,
614 witnesses are identical; 271 changed in 31 inspected groups. Deltas
are kernel/cap/module/row censuses, historical diff windows now including
the two declared production files, an already-stale syscall line anchor,
and the first undeclared file selected in an already-red scope check.
No behavioral witness changed in those groups. The initial pair had no
head-only/base-only failures: 13,023/875/19 versus 13,029/875/19; 585
identical and 290 changed common witnesses in 35 inspected groups.
The initial pair's two earlier-assert changes are census failures: no
assertion was removed or weakened.

The first concurrent updated-base compile was SIGKILLed by the memory
limit (cgroup oom_kill=1). Its failed receipt is retained. Once the head
compiler finished, the same clean baseline was rerun with the heavy
compiler alone and completed the full suite above. No source change or
assertion relaxation was used to resolve the resource interruption.

The final production-body driver source equals the updated full-suite
injection byte-for-byte, SHA256
`ed767c1b278f3b9a1e83a9d31cfe6e8ec9a8d121a18d106eb8390ab9609c0d57`.
Raw full-suite logs, complete witnesses and generated sources remain in
/workspace/scratch/frame-retention-*; committed summaries, failure sets,
normalized delta groups and gate receipts are in the lane evidence tree.
Copies strip only line-end whitespace and terminal empty lines. There is
no recovery queue and no hardware TLB claim.

Final whitespace check found one terminal empty line in the authored
Rust template; it was removed. Recompiled live-body drive: 20/20.
Generated source differs from the full-suite injection only at terminal
whitespace; every extracted body and assertion is byte-identical.
Final generated-source SHA256 `fc2fd820424e0778f6ddff692dedf985b9a8f701c542d971fc38acfb640b8a14`.
