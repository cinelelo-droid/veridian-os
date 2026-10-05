# EXT-VIRTIO-QUEUE-CORRECTNESS

The lane fixes four production queue defects and proves the six requested
invariants in the explicit finite products below. An inherited d55 VMM
syntax defect was also found and repaired; the publication base has since
incorporated that repair upstream, and its source/product pin is retained. The implementation is on
`feat/ext-virtq-correctness`, rebased onto `origin/wave1/integration` at
`db5a98f4e4e0eebebacc23b308a2529ae3f2c7e3`; PR #497 targets that integration
branch. No `kernel/src`, `shared`, or `libveridian` bytes change.

Final publication gates:16 own pins green, all seven products green,
paired diff0 healed/40 newly-red/0 own newly-red with all817 baseline reds
retained and every new red classified; ABI PASS; FEATURED demand153 within
capacity165. Carrier unavailable: no /dev/kvm; guest-mark coverage not-run.

The corrected invariant 3 uses driver-written `used_event`: a completion
requests an interrupt iff its used-index advance crosses that event. The
original [specification stop](EXT_VIRTQ_CORRECTNESS_STOP.md) and literal
[event-direction witness](virtq-event-direction.rs) remain unchanged. The
two originally reported violations demonstrate the corrected negative case.
`avail_event` governs the opposite, driver-to-device direction. Execution of
the driver's conditional notification algorithm is bounded out; the VMM
continuously polls independently of notifications.

## Part A

| Item | Implementation or honest refusal | Production-executed evidence |
| --- | --- | --- |
| Indirect descriptors | INDIRECT_DESC is offered and negotiated. Direct and guest-memory indirect walks validate the whole chain. The metadata shell no longer consumes the qsize payload budget. Without negotiation the walk refuses indirect descriptors without advancing avail/used cursors. | Composition includes full two-entry indirect tables; blk/net/rng endpoints include full four-entry tables. All four adapters complete indirect work. |
| EVENT_IDX | Offered and negotiated. Completion decisions use `used_event` and the wrapping split-ring predicate. Every successful evaluation advances its baseline, including suppressed decisions; an empty reevaluation stays quiet. Legacy NO_INTERRUPT is also exercised. | 72480 fired and 115968 suppressed composition edges; endpoint sequences suppress completion 0 then fire completion 1; all 65536 event residues tested. Driver `avail_event` conditional kicks are bounded out as above. |
| Queue reset | RING_RESET bit40 is never offered; eight actual attempted negotiations across all four devices refuse RING_RESET and PACKED. Existing status-zero device reset discards queue engines, features, vector bindings and ISR. Driver reinit initializes fresh ring RAM. | Reset is chosen with published, uncompleted work; 18 reset edges. New queues start at zero and return fresh RX bytes without old-epoch completions. |
| Per-queue notify | Shared `notify_decode` selects the queue's own notify_index. The four Linux-leg first-NPF notify arms validate with that decoder; net/console dispatch using its returned qid. A notify services only that queue. | Both vCPU labels, early/repeated notifies and sibling-state equality in the composition; 12293 decoder addresses. Notify pages become ordinary mapped RAM after their first NPF, so subsequent guest stores are not all exits. Independent periodic polling is a separate service action. |
| Malformed descriptors | Cycles, unknown flags, bad addresses, nested indirect tables and bad next indices reject without changing the used ring. Rejection latches NEEDS_RESET. All four adapters and the shared service refuse repaired work until status-zero reset. | Five rejection products plus malformed endpoint products; after reset valid work completes and repeated empty service stays quiet. |
| MSI-X routing | Actual queue bindings select the correct table entry. Valid shared bindings, NONE, PCI MEM/MSI-X enable and function/entry masks retain their legal dispositions. Sticky ISR reads are not MSI acknowledgments; the Linux-leg park helper no longer reposts an accepted MSI. | Swapped q0->entry2/q1->entry1 in composition; 1024 routing roots; actual LAPIC acceptance/consumption in the two-message vCPU product. |

The carrier is host execution of production transition bodies, with modeled
block/network/entropy/console inputs. Guest marks for every row are **not-run**.
No persona was changed, and no emit-after-check mark is invented.

## Products and extraction

[`run-virtq-products.py`](run-virtq-products.py) snapshots the complete
production virtio and boot modules, and records 26 SHA256 input hashes before
adding scaffolding. Snapshot-only Clone/Debug derives, private-state
accessors and explicit cursor seeding permit BFS forks and wrap roots;
production transition bodies are unchanged. The Linux-leg projection extracts
literal `w14_msix`, `w14_deliver`, and `w24_reirq`, and uses the actual production
LAPIC, including `take_ipi()`. Only printing functions are silent.

[`virtq-products.rs`](virtq-products.rs) uses the shared graph engine mounted
at `kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs`. Its keys retain
all production state, losslessly sparse guest RAM, backend state and protocol
phases. BFS retains shortest parents, prints the first violating witness per
root, and terminates violating edges without merging unsafe prefixes into
safe states. Counts include self-loops and both CPU action labels. The
500000-state resource assertion was not reached. Reverse reachability checks
that every safe state can reach a terminal; it does not assert liveness under
an unfair scheduler that forever chooses empty notifications.

The same final harness is executed against the fetched base and head:

| Product | Base states / transitions / violations | Head states / transitions / violations |
| --- | --- | --- |
| Composition, 12 roots | 212199 / 2223072 / 33840 | 294216 / 3085632 / 0 |
| Reset, two roots | 139 / 690 / 36 | 214 / 1072 / 0 |
| Malformed rejection, five roots | 20 / 40 / 10 | 45 / 80 / 0 |
| vCPU MSI delivery, park and LAPIC consumption | 957 / 3172 / 28 | 957 / 3172 / 0 |
| MSI-X routing, 1024 roots | 4096 / 16384 / 0 | 4096 / 16384 / 0 |
| blk/net/rng endpoints, 12 roots | 63 / 114 / 12 | 84 / 144 / 0 |
| Complete used-index wrap certificate | 65536 / 65536 / 0 | 65536 / 65536 / 0 |

All head graph states can reach a terminal by safe edges. The wrap certificate
executes every u16 index, checks 393216 event decisions and closes on identical
full queue/RAM state. Independent integer-distance arithmetic checks
1572864 cases: four old indices, six deltas and all 65536 event residues.
Notify decoding checks 12293 addresses. Feature refusal executes eight actual
negotiations. These are additional exhaustive finite certificates, not invented
graph states.

| Part B invariant | Product counts and verdict |
| --- | --- |
| 1. Used-index monotonicity | Proven in composition 294216/3085632/0 and full wrap 65536/65536/0. Logical progress is monotonic within an epoch; numeric u16 wrap and reset-to-zero are legal. Driver reads do not lose or repeat a completion. |
| 2. Descriptor conservation | Violated and fixed for full indirect tables. Composition 294216/3085632/0, endpoints 84/144/0 and rejection 45/80/0 prove unique FIFO completion for valid owned descriptors. Malformed work is refused pending reset, and reset explicitly cancels outstanding old-epoch work. All safe states have a path to termination. |
| 3. Corrected used_event iff/exactly-once | Violated and fixed: stale suppression cursor and sticky-ISR MSI replay. Composition 294216/3085632/0 checks both positive and negative cases; MSI leg 957/3172/0 checks accepted and consumed vectors without duplicates. Arithmetic 1572864/0 independently checks the crossing predicate. |
| 4. Two-vCPU doorbell atomicity | Proven in composition 294216/3085632/0 with both notification labels and split driver writes. The current VMM serializes BSP/AP exit processing; each service is synchronous. No shared queue mutation occurs simultaneously in native VMM threads. |
| 5. MSI-X isolation | Proven in composition 294216/3085632/0 and routing 4096/16384/0. Queue N uses only its own binding, including deliberately swapped and legally shared entries. Masked/disabled/unmapped routes do not masquerade as an injected MSI. |
| 6. Queue-reset epochs | Proven in reset 214/1072/0 with 18 resets during published work. All engines/cursors/bindings are dropped; reinit has idx=0; no old payload or used completion leaks. No asynchronous AvailChain survives the actual synchronous service transaction. |

The composition uses two queues of size2 with two owned heads each; roots
cover origins 0, 65534 and 65535, direct/indirect and EVENT_IDX/legacy modes.
Driver actions split descriptor payload/address/flags, ring-slot publication,
avail-index publication and used reads. Publication follows the driver memory
ordering/ownership contract: a published descriptor is not rewritten until
its completion is read. Endpoints use size4 and full four-descriptor payloads.
This is an explicit finite capacity/ownership domain, not an unbounded proof
for arbitrary malicious guest rewrites or every supported queue size. The
vCPU leg has two distinct accepted messages, ISR reads, LAPIC consumption
and up to 32 park polls; the extracted fixed park helper is a no-op, so
further park polls stutter without reposting an MSI.

The corrected invariant's physical MSI-X kick uses the precondition that
the route is enabled, unmasked and mapped. Other dispositions are checked
separately in the routing matrix. That matrix does not prove the dynamic
masked-PBA-to-unmask delivery lifecycle, nor Linux's conditional driver kick
implementation. Already accepted LAPIC messages are not revoked by queue
reset; the reset invariant concerns post-reset queue completions.

## Findings and fixed-state pins

| Finding | Class | Base witness and production fix | Fixed-state pin |
| --- | --- | --- | --- |
| F-VIRTQ-1 | M | Full indirect payload table hits ChainTooLong because the shell is counted. Allow qsize payload descriptors plus its retained metadata shell; live QMAX128 scratch136 holds129 entries. | `defect_indirect_shell_does_not_consume_payload_budget` |
| F-VIRTQ-2 | m | Suppress slot0, rewrite used_event=0, complete slot1: stale decision baseline fires again. Advance baseline for suppressed decisions and keep empty evaluation quiet. | `defect_suppressed_completion_advances_decision_cursor` |
| F-VIRTQ-3 | M | Reject, repair, notify without reset: NEEDS_RESET-latched device still completes. Guard shared service and all four adapter pop paths. | `defect_needs_reset_latch_refuses_repaired_chain_until_reset` |
| F-VIRTQ-4 | m | One accepted MSI and 16 park polls cause a sticky-ISR repost. Retain the historical helper as a no-op; LAPIC owns accepted messages. | `defect_sticky_isr_does_not_repost_msi` |
| F-VIRTQ-5 | M | Earlier d55 integration omitted 26 fanotify census guard terminators and failed production-leg parsing/build. Independent guard boundaries were restored, and the publication base now includes them upstream. Supplemental union build finding; no guest marks fabricated. | `defect_union_fanotify_census_blocks_close_before_relay` |

The pins derive green products from the current production sources. They do
not assert edited-down violation counts. The module has 16 tests, including
the six invariant pins, five defect pins, extraction/snapshot binding,
auxiliary oracle correction, carrier history and bookkeeping. Admission is
`pub mod r_ext_virtq_correctness;` at lib.rs END, sorted MODS, pair-adjacent
ROWS, one TRACK-U END row and two log ignore negations. The current root
declaration census is 870; the ledger needle table has 877 entries.

## Auxiliary oracle corrections and historical records

The [second stop record](EXT_VIRTQ_CORRECTNESS_CONTINUATION_STOP.md) and its
76/132/4 endpoint result remain historical. The user's clarification makes
clear that a bug in this lane's auxiliary oracle does not require stop (b).
Production correctly performs two valid sector0 reads for the two 256-byte
fragments of a 512-byte block payload. The corrected oracle counts a per-request
`BTreeMap<sector,count>`, requires exactly the expected sector set and full
512-byte backend reads, and checks all 512 output bytes, status and used length.
Repeated valid reads are allowed. Each request poisons the output first, so
stale payload cannot satisfy the oracle. No production change satisfies the
old false backend-byte-count assertion. The historical witness script can
still replay the erroneous assertion from revision `eafaf727d4b070b786b9460c73b9cffa286b764e`.
Its default is the reachable rebased checkpoint ancestor
`590a52914236da65f29df8cf03d4ee367a245432`, whose harness SHA256 is identical
(`3e3d53a9c165d9d22cc9a4c953b140fa82544fdd0181ba6cceecdec2fd3a31c5`).
The optional revision argument retains access to the original checkpoint.

Two other harness corrections leave the six safety invariants unchanged:
the routing fixture binds vectors before queue enable (production correctly
rejects later writes), and progress recognizes the legal terminal path where
both requests finish before the optional reset. Neither is a production
defect. The latter changes terminal classification, not graph safety edges,
state counts, transition counts or violation predicates.

## Historical requested ad493 gates and environment

The full gate against the user-named ad4937635 completed with the results
below, archived under `ad493-*`. The integration branch then advanced to
d55eb9a6b; the lane rebased again. Latest-tip products, own pins, paired suites
and FEATURED remeasurement also completed, with the zero-healed gate conflict
described below. All previous evidence remains byte-for-byte in the archive.

Toolchain override: `nightly-2025-09-02`, rustc
`1.91.0-nightly (7aef4bec4 2025-09-01)`. The repository toolchain file is
unchanged. Commands and raw logs are in `kernel/logs/ext-virtq-correctness/`
and the appended integration sidecar.

The full paired baseline at ad4937635 completed with CARGO_BUILD_JOBS=2:
10864 passed / 807 failed / 19 ignored, exit101 after 936.86s. No SIGKILL.
Own pins completed: **15 passed / 0 failed**, exit0 after 185.70s. Full head
suite: **10838 passed / 848 failed / 19 ignored**, exit101 after 859.16s.
The exact paired diff is **0 healed / 41 newly-red / 0 own newly-red**;
all 807 pre-existing reds remain red. All 15 own pins also pass inside the
full suite. Both full runs finished without SIGKILL; no suite fallback is used.

Every newly-red name, diagnostic site and reason is recorded in
`kernel/logs/ext-virtq-correctness/ad493-final-suite-diff.txt`, with verbatim
failure blocks in `ad493-final-suite-newly-red-diagnostics.log`. Classification:
three old empty-IRQ expectations, one retroactive EVENT_IDX replay
expectation, one NEEDS_RESET service expectation, one sticky-ISR repost
needle, four old page-comparison notify needles, one provenance-END needle,
and 30 sibling records/review-only scope pins. Old tests and defect assertions
are unchanged. The corrected behavior is established by the green production
products; sibling scope/needle re-aim belongs to integration. This is the archived ad493
classified failed full suite, not a claim of whole-suite green.

`bash tools/check-abi-freeze.sh`: PASS, independent bound3553a7e24ba7 and
frozen surface identical. The requested FEATURED union release build at the
rebased integration inputs passes with `--features w22-virtio-console` and
the exact requested static RUSTFLAGS. The archived ad493 `readelf -lW` gives PT_LOAD spans
108+15+11=134 pages, +16 stack +1 DDENV = **demand151**. Live stage_span
3888..4051 has capacity163, slack12. ELF SHA256:
`81026a1fb2db2ba0c74dadcdf993c0802beffbf688a8c5f778f37f9744fe8c1b`.
The compiler-specific measurement does not replace the integrator's
inherited demand163 evidence. The loader mega-line receives only a provenance
suffix; base/limit and its existing prefix remain unchanged.

Authored Rust files and fragments are rustfmt checked with the pinned
toolchain. Authored sources and new records are US-ASCII. Captured raw logs
and inherited source prefixes retain their original bytes; they are not
silently normalized to pass formatting or ASCII checks.

## Historical d55 integration repair and gates

The prior checked rebase was onto d55eb9a6b. Its inherited fanotify merge omitted
26 closing braces: 13 independent marker guards at each of the two UART
relay sites. Both the untouched base and the pre-fix head fail whole-file
parsing with the same unclosed-delimiter error. This is **F-VIRTQ-5, M,
upstream integration build failure**, separate from the four queue semantic
findings. The fix adds only the 26 missing terminators; marker conditions,
counters, relay calls and guest persona bytes are unchanged.

`defect_union_fanotify_census_blocks_close_before_relay` pins whole production
file parsing and both copies of every guarded counter, alongside the
rederived 957/3172/0 MSI leg and current-source snapshot hashes. Extracted
helper products alone could not detect a syntax error elsewhere in run();
this source pin supplies that missing binding. The compiler/parser witness
is in `final-upstream-unclosed-build.log` and
`final-upstream-linux-leg-parse.log`. No queue-graph violation is invented
for this compile-time finding. Guest fanotify mark coverage is not-run.

Own pins at d55: **16 passed / 0 failed**, exit0 after 332.73s under concurrent
gate load. ABI freeze PASS. All source-bound products are unchanged and
rederived green. FEATURED on the final rebased inputs passes: PT_LOAD
**109+15+11=135**, +16 stack +1 DDENV = **demand152** within capacity163,
slack11. ELF SHA256:
`21249061b2719153a7df83a3dae89b8658b866cf5e10c69e1bf50b9518a4af67`.
Only the lane's loader provenance suffix is refreshed; the latest inherited
prefix and base3888/limit4051 remain byte-identical. The pinned toolchain
remains nightly-2025-09-02. The d55 full paired suites both completed, with no SIGKILL: base10888 passed /
812 failed /19 ignored (1183.86s), head10857 passed /859 failed /19 ignored
(942.74s). Raw diff: **2 healed /49 newly-red /0 own newly-red**. Every new
red is classified in `d55-final-suite-diff.txt`; eight working-tree scope checks
observed implementation staging during the run. All eight pass in the
targeted rerun after committing every VMM source change, using the same
compiled head binary and unchanged production/pin inputs. Its raw log is
`d55-final-clean-scope-targeted.log`. This does not rewrite the full-suite result.
The two healed pins are `r_corr_w25_posix_timer::tests::corr_rev6_merge_heal_integrity_verified`
and `r_rev_w25_posix_timer::tests::healed_union_complete`: both check brace
balance, and the actual repair changes delta27 to1. No old assertion is
edited. The latest-base zero-healed gate is unmet; the user-requested ad493
zero-healed gate passed separately. The pending clarification at that revision
is superseded by the upstream-fixed publication base; no zero-healed
exception is requested or presumed for the new gate.

## Carrier

**carrier unavailable: no /dev/kvm**. **guest-mark coverage: not-run**.
The canonical `carrier-release.host-smp1-m768.log` explicitly identifies the
replacement production-executed BFS and modeled backends. Its filename
does not claim a guest launch or a host-SMP1/m768 run. The command file
identifies both base and head executions; SHA256:
`d51a1f7b1869ce7b7b17c42c224066bc9a0b48be7e92bf777f3e394ce1608ec2`.
Verbatim key lines are recorded in the integration sidecar and final SHA
inventory. The canonical header and every aggregate explicitly name the
no-KVM bound and actual host derivation.

The prior checkpoint's canonical carrier is archived byte-for-byte as
`carrier-checkpoint-stop.log` with its command file. Historical SHA inventories
refer to the original revisions, and remain unchanged. The final inventory
is separate. The d55 carrier is retained under its d55-* archive prefix;
its historical SHA256 and gate records are not substituted for the new base. No guest indirect/EVENT_IDX/reset/rejection/MSI-X mark is fabricated.

## Publication union db5a98f4e

The PR target advanced again to db5a98f4e after the d55 records were pushed.
That upstream tip already closes all26 fanotify guards and parses correctly.
The lane rebased onto it; its earlier26-brace patch has no remaining VMM
byte delta. F-VIRTQ-5 and its source/product pin remain the honest record of
the earlier d55 finding and now verify the upstream-corrected state.
The d55 gate conflict and pending-choice narration above are historical;
those current-byte records are preserved under d55-* and in
EXT_VIRTQ_CORRECTNESS_D55_GATES.md. Own pins at the publication union: **16 passed/0 failed**, exit0,181.38s.
All seven production products rederived green with the table counts above;
every safe state reaches a terminal. Both full paired suites completed:
base10941 passed/817 failed/19 ignored, exit101,1160.00s; head10917 passed/857
failed/19 ignored, exit101,1212.35s. **0 healed /40 newly-red /0 own
newly-red /817 retained-red**. All16 own pins pass in the full head suite.
No SIGKILL and no suite fallback. The original zero-healed gate is satisfied;
the earlier delivery question is superseded, with no exception required.
Every new red is classified in final-suite-diff.txt with verbatim failure
blocks:3 old empty-IRQ expectations,1 retroactive IRQ replay,1 latched-reset
service expectation,1 old MSI repost needle,4 notify-source needles and30
sibling scope pins. No existing test or defect assertion changed. This is
a classified failed full suite, not a claim of whole-suite green.
ABI freeze PASS; FEATURED build PASS, PT_LOAD110+15+11=136
+16 stack +1 DDENV=demand153 within3888..4053/capacity165, slack12. ELF
SHA256 fdef32efef79075f82249f88fc62e4a7a365a5c4a5c277131d8bdd976be29e19.
The loader receives only a provenance suffix, with the db5 prefix and band
unchanged. No exception to zero-healed is used.
