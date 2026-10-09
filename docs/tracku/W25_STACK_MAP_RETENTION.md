# Unrecorded stack frames after refused maps

Branch `corr/w25-stack-map-retention`. Integration snapshot
`5d2b61e440eeac18e75a289ef8b21f3baab82f79` is incorporated in the clean
combined baseline `c6f9a1867b3f4451c4c96de26ad241ef0f55a899`.
The earlier map-table, huge/MMIO and FrameObject-retention lanes remain
necessary dependencies, still pending integration: table OOM/journal errors
are safe only when no publication occurred or rollback ACK succeeded.
Incoming capability/driver fixes and audit records are preserved. Merge
conflicts affected only append-only admissions; sorted module entries were
united in byte order, incoming END blocks precede prior local END blocks.

F-STACK-RET-1 (P1, demonstrated error-path ownership defect):
SYS_TCB_CONFIGURE with stack_top=0 allocates raw PMM data and maps it into
a live target VSpace. Any map error previously freed the data immediately,
before any provisioned-stack record existed. A map may briefly publish the
leaf and then fail both invalidations: software restores the prior tree,
but stale translations are unproven. Returning the physical page to PMM
permits reuse by another owner. A currently used target VSpace can have
other CPUs running it; the automatic-stack path does not require a fresh
root. The live-body timeout and overwritten-leaf tests observe this reuse.

F-STACK-RET-2 (P2, conservative component-unwind hardening):
the component stack loop used an absent PTE as a direct-free proof. Its
failed frame joined the never-attempted suffix passed to unwind_spawn;
that function frees the slice BEFORE attempting destroy_vspace. Now only
a failed frame whose invalidation is uncertain is excluded; the remaining
suffix is reclaimed, while the mapped prefix remains teardown's duty.
The exact production unwind runs in the host drive with a pre-tombstone
teardown refusal adapter, so no later ACK is manufactured. A fresh component
normally has no remote CPU using its new root: the TLB protocol targets the
initiator plus CPUs active/pending on that CR3. These tests establish the
conditional error-path invariant, not a demonstrated fresh-root remote-TLB
exploit or a hardware-reachable timeout on that normal spawn sequence.

One kernel-internal map_page_error_allows_frame_reclaim helper serves both
raw-stack paths. Its six exact safe strings match the existing MAP_ANON
policy. Unknown strings, the unproven-rollback string, and the legacy
"map shootdown failed; mapping rolled back" string retain the data.
The legacy error retains even after an actual rollback ACK; partial table
OOM with no published data leaf also retains on an uncertain result. These
are conservative availability costs, not additional stale-data exploits.
No registry state or capability is fabricated for the failed frame; no
VSpace is falsely labelled destroyed. There is no recovery queue and no
later direct-free sweep for these frames. Retention consumes finite PMM
capacity, one data page per uncertain failed stack attempt, in addition
to any detached table frames retained by the prerequisite VMM fix.

The driver extracts actual PageFlags, PageTable, journal, VMM install,
map/restore/reclaim/translate/allocation methods, the automatic allocation,
map and zeroing tail, the component stack allocation/map/failure block,
the entire unwind_spawn function and both classifiers. Host backing is
real aligned memory. Data begins with 0xa5 so the successful zeroing control
executes a meaningful production write. Bounded-vector capacities and
journal ordering are preserved; only privileged invalidation is adapted.
Scripted TLB responses, a refused destroy and a successful CSpace destroy
are explicit adapters. Authority checks, bind/configure commit, complete
ELF load/spawn and the physical PMM allocator are outside this replay.
The wrapper's success marker is not a full syscall result assertion.

Sixteen identical lifetime cases give baseline 6 passed / 10 failed and
corrected 16 passed / 0 failed. A seventeenth head-only policy case executes
the new shared classifier against the extracted MAP_ANON reference and
checks safe, legacy, unproven and future-error strings. The baseline's ten
reds include policy witnesses; only the publish-and-timeout cases claim
potentially stale data reuse. Controls include allocation refusal,
no-publication table OOM, partial OOM plus ACK, normal success and zeroing,
old-leaf restoration, all four component failure positions, tail bounds,
and exact root generation passed to unwind. Four generated-source negative
controls remove each protection, whitelist uncertain errors or retain all
safe refusals; none modifies production source.

SYS_TCB_CONFIGURE remains row 17, with the same arguments, automatic
stack-top success, manual-stack 0 and MAX refusal, authority checks, stack VA/top, user/writable/NX flags and W^X.
The section-13 naming record and scoped rebake cover exactly its body hash
and that record. No syscall constant, register map or wire type changes.
No new locks or unsafe sites are introduced. Active R0_14 LoC cells for
mm/syscall/component/cap and the total are re-derived at the combined
snapshot; historical markers and existing assertions remain unchanged.
The tracked non-UTF8 kernel/src/test.rs stub is inherited byte-identical;
the total newline census counts it by bytes without editing it.

No QEMU/KVM or hardware TLB claim. The clean base/head full-host comparison,
source-witness classification, kernel checks, feature build and scoped ABI
provenance receipts are appended after execution. A global suite with
inherited failures is never reported as globally green.

## Final comparison and dispositions

Clean full base c6f9a186: 13077 passed / 942 failed / 19 ignored,
1783.31s. Clean full production head cba195f5: 13092 passed /
931 failed / 19 ignored, 1770.27s. Four own tests pass. Twelve
base-only failures heal because the active R0_14 count cells are accurate.
The one head-only failure is r_audit_loader's historical lexical census:
live component source grows by eight lines while its report explicitly
names immutable audited BASE a98ea2543. That single test now reads all
62 files at the named BASE; every line/token/count assertion is preserved.
Its other live defect checks are untouched. Full suite is not rerun after
this source-pin and record-only repair; targeted checks are recorded below.

All 930 common failure witnesses were inspected: 672 identical after
path/thread-ID normalization; 258 changed in 32 groups. Changes are numeric
censuses, broadened old lane diff windows, stale UTF-8 slicing/line anchors,
new classifier copies of existing refusal strings and assertions progressing
to later stale counters after R0_14 correction. r_comp_corr's already-red
old slice assertion names frames_mapped instead of reclaim_from; the four
boundary fault cases execute the new slice's behavior. No changed behavioral
failure was found. Common reds are retained on record, not called green.

The original section-13 record's "0 success" shorthand is clarified by a
new append-only naming record: automatic stack top, manual 0, refusal MAX.
Production success/bind/release tails are byte-identical to c6f9a186. Only
this clarification record's manifest entry is additionally baked; the
original marker stays verbatim. Kernel default check, eleven-package feature
check including component-manifest, featured release and committed ABI
provenance pass. Four generated-source mutants fail with 13/4, 11/6, 6/11
and 14/3, respectively. Raw suite/source/build logs remain in scratch;
checked-in copies strip only trailing whitespace and terminal blank lines.

A separate worktree is preparing stack zeroing before publication after
two byte-level probes found recycled contents. This retention branch does
not claim to solve that separate confidentiality defect.

Final targeted validation: 48 passed / 0 failed, selecting the exact loader
census name plus four own checks and prior Frame/table/VMM/reclaim/ABI
regressions. An earlier broad census filter additionally picked two known
inherited capspace/mega2 reds; that command remains in scratch. No test
assertion or historical audit total was weakened.
