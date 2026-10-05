# EXT-VIRTIO-QUEUE-CORRECTNESS continuation: stop (b)

The corrected completion invariant uses driver-written `used_event`.
The original [stop report](EXT_VIRTQ_CORRECTNESS_STOP.md) and
[event-direction witness](virtq-event-direction.rs) remain unchanged as
history. Their two originally reported violations are correct suppression
under the corrected specification, not device defects.

This continuation rebased onto fetched `origin/wave1/integration` at
`42e2c5aadfa57260f366e205526bfea01904d85e`. Four VMM defects were found and
patched, and the composition was re-derived green. A later auxiliary blk
oracle produced a false violation. The retained instruction requires
stopping for "a violation whose witness shows the model is
correct-but-the-graph-product-is-wrong". That assertion is preserved;
this is an incomplete draft checkpoint, not a completed-lane verdict.

## The new modeling error

The added endpoint product prepares a legal read request: header, two
256-byte data descriptors splitting one sector, and status. The production
blk model reads a full 512-byte backend sector for each data fragment and
copies the correct fragment into guest memory. Both reads are permitted.
The auxiliary oracle incorrectly requires backend bytes read to equal
payload bytes completed. It observes 1024 backend bytes and expects 512.
That additional assertion is not any of the six requested virtqueue
invariants; it incorrectly couples an implementation detail to conservation.

The shortest BFS witness has three transitions: prepare/publish the legal
request, service it, then check the completion. It occurs for direct and
indirect requests, with both vCPU service labels: four violating edges.
The endpoint product reports **76 states / 132 transitions / 4 violations**.
No failing assertion or count was edited down.

[`virtq-blk-oracle-witness.py`](virtq-blk-oracle-witness.py) replays the actual
product prefix and checks both correct production behavior and the retained
wrong assertion. Verbatim output in `blk-oracle-stop.log`:

```text
blk witness: used.idx=1 used.entry=(0, 513); payload_bytes=512 payload_correct=true; status=0
blk witness: backend.read bytes=1024 (two 512-byte sector reads); auxiliary oracle expects 512
STOP (b): production completion is correct; auxiliary backend-read accounting oracle is wrong; failing assertion retained
```

Classification: **n, modeling error**, not a fifth production defect. No
production change is made to satisfy that false assertion. Correcting the
auxiliary oracle requires resolving the retained stop instruction; it would
leave all six requested queue invariants unchanged.

## Production findings and patches

| Finding | Class | Base witness | Patch |
| --- | --- | --- | --- |
| F-VIRTQ-1 | M | A qsize indirect payload table is rejected with `ChainTooLong`: the metadata shell consumes a payload slot | Retain shell metadata in scratch, exclude it from the qsize payload budget |
| F-VIRTQ-2 | m | Suppress completion 0, write `used_event=0`, complete slot 1: stale decision cursor incorrectly fires | Advance the decision cursor after every successful evaluation, including suppression; empty evaluations remain quiet |
| F-VIRTQ-3 | M | Reject malformed descriptor, repair it, notify again without reset: completion proceeds with `NEEDS_RESET` latched | All four adapter pop paths and the shared transport service refuse work until status-zero reset |
| F-VIRTQ-4 | m | One MSI followed by 16 park polls reposts a message solely because ISR_QUEUE remains sticky | Remove the sticky-ISR replay; the LAPIC owns accepted messages; retain the historical no-op census slot |

The first-NPF notify arms also call the production per-queue decoder and
dispatch net/console using its returned qid. Invalid element offsets reach
an explicit decode bound. Guest notify pages remain RAM mapped after their
first fault; subsequent stores do not all cause exits. Queue polls are
independent of notifications. No new live NPF/carrier claim is made.

## Production-executed products

[`run-virtq-products.py`](run-virtq-products.py) copies whole production
virtio/boot modules. Only snapshot Clone/Debug derives, private-state
accessors, and explicit wrap-root seeding are added. Transition bodies are
not replaced. The vCPU projection extracts literal `w14_msix`, `w14_deliver`,
and `w24_reirq` bodies and runs the production LAPIC. Logging-only functions
are silent in this projection. Input hashes accompany the run logs.

BFS keeps full production state, losslessly sparse RAM, protocol flags, and
shortest parents. Violating edges terminate; unsafe prefixes are not merged
with safe states. State counts describe the reachable safe-prefix closure,
including self-loops in transition counts. Every listed closure finished;
the 500000-state resource assertion was not reached in these runs.

| Product | Base states / transitions / violations | Patched states / transitions / violations |
| --- | --- | --- |
| Composition, 12 roots | 212199 / 2223072 / 33840 | 294216 / 3085632 / 0 |
| Reset, direct and indirect roots | 139 / 690 / 36 | 214 / 1072 / 0 |
| Rejection, five malformed inputs | 20 / 40 / 10 | 45 / 80 / 0 |
| vCPU MSI delivery/park leg | 297 / 783 / 8 | 297 / 783 / 0 |
| Auxiliary device endpoints | Not run before stop | 76 / 132 / 4; wrong blk oracle retained |

The composition runs actual console RX/TX service over two queues, two heads
per queue, direct/full indirect chains, split descriptor and ring writes,
ordered publication and driver reads, event updates, and early/repeated
notifies from either vCPU. Roots use indices 0, 65534, and 65535. Its patched
closure has 188448 completion edges, **72480 fired** and **115968 suppressed**
edges. MSI-X bindings are deliberately swapped: q0 entry2, q1 entry1.

The wrap certificate executes **65536 states / 65536 completion transitions /
0 violations**, checks 393216 event decisions, and closes on identical full
queue/RAM state. Arithmetic coverage checks all 65536 event residues for
four old indices and six deltas: **1572864 cases, 0 mismatches**. Notify decode
checks **12293 addresses, 0 queue/address mismatches**.

An extended routing matrix has no verdict: its fixture attempts vector
configuration after queue enable, which production correctly refuses with
`QueueWriteWhileEnabled`. That setup error is retained for continuation;
no routing-product count or device defect is claimed from a compile/panic.

| Part B invariant | Available evidence | Status at stop |
| --- | --- | --- |
| 1. Used-index monotonicity | Composition 294216/3085632/0; full wrap cycle 65536/65536/0 | Green within the explicit domain: logical progress, u16 wrap, and fresh reset epochs |
| 2. Descriptor conservation | Composition 294216/3085632/0; rejection 45/80/0 | Green safety for valid driver ownership; malformed work is refused until reset; no unconditional eventual-progress claim |
| 3. Corrected used_event iff/exactly-once | Composition 294216/3085632/0 plus MSI leg 297/783/0 | Violated and patched; positive and negative completion cases green |
| 4. Two-vCPU doorbell atomicity | Composition 294216/3085632/0 | Green for two serial exit streams and synchronous VMM service transactions |
| 5. MSI-X isolation | Composition 294216/3085632/0 with q0->entry2, q1->entry1 | Green in that binding domain; broader disposition matrix incomplete |
| 6. Queue-reset epochs | Reset 214/1072/0 with 18 reset edges | Green for status-zero reset of published, uncompleted work; no asynchronous chain survives a service transaction |

Driver `avail_event` notification suppression is explicitly **bounded out**.
The device continuously polls its queues; Linux-side conditional kick
execution is not claimed. Numeric u16 order is not used as a monotonicity
oracle: 65535->0 is a legal wrap and status-zero starts a new epoch. Queue
sizes 2/4 and the finite ownership domains above are named bounds, not an
unbounded proof for every queue capacity or hostile concurrent rewrite.

## Part A and gates at the stop

| Part A item | Available implementation / absence evidence |
| --- | --- |
| Indirect descriptors | Negotiated and implemented; payload budget fixed; successful production console/net/rng indirect completions; blk completion correct but auxiliary endpoint oracle red |
| EVENT_IDX | Negotiated completion suppression implemented; stale cursor fixed; positive/negative graph edges; driver avail_event direction bounded above |
| Queue reset | RING_RESET bit40 absent from common/per-device feature masks; existing status-zero reset executed; no completed absence pin yet |
| Per-queue notify | Production decode executed and pinned by run hashes; two-vCPU queue isolation green; first-NPF decode/dispatch patched, hardware exercise not-run |
| Malformed descriptors | Cycle, unknown flags, bad buffer bounds, nested indirect, and bad next rejected; latched-reset guard patched across all four devices |
| MSI-X routing | Actual per-queue table routes exercised in composition; broader matrix and hardware carrier incomplete |

No `defect_*`/own-pin module, MODS/ROWS/END admission, or TRACK-U completion
row is fabricated after the modeling stop. The production patches are draft
work; the full lane and own-pin gate remain incomplete.

The retried baseline suite completed with `CARGO_BUILD_JOBS=2`:
**10793 passed / 825 failed / 19 ignored**, exit101 after 1140.26s. Its exact
825-name red set is retained. This run did not SIGKILL. The paired head suite
was not run after the modeling stop, so no healed/newly-red diff verdict is
claimed. Historical original SIGKILL evidence remains unchanged. This is a
stop-bound incomplete suite gate, not the accepted SIGKILL fallback.

ABI freeze **PASS**, including independent bound `3553a7e24ba7`; frozen
`kernel/src`, `shared`, and `libveridian` have zero changed bytes. Toolchain:
**nightly-2025-09-02**, rustc `1.91.0-nightly (7aef4bec4 2025-09-01)`.
The repository toolchain file is untouched. New proof sources are rustfmt
formatted and US-ASCII. Whole production-file rustfmt reports inherited
format differences; that final authoring gate remains incomplete at stop.

The exact requested FEATURED release build succeeds on the rebased union
inputs. PT_LOAD spans are **108 + 15 + 11 = 134** pages; +16 stack +1 DDENV
gives **demand151**, within live `3888..4051` capacity163 (slack12). ELF SHA256
`81026a1fb2db2ba0c74dadcdf993c0802beffbf688a8c5f778f37f9744fe8c1b`.
No stage expansion or loader provenance append was made at the stop.

## Carrier bound and records

**carrier unavailable: no /dev/kvm**. **guest-mark coverage: not-run**.
`carrier-release.host-smp1-m768.log` explicitly aggregates selected verbatim
host product lines and the bound; it is not a guest run. SHA256:
`fe4ef447ec837a67bb2a43a8bca222516d492623b43a4ec7a36bacb8cca5617d`.
The accompanying `.cmd.txt` identifies each underlying executed command.
No persona marks or guest feature exercises are fabricated.

All continuation logs, input hashes, the base red set, and the ELF measurement
are in `kernel/logs/ext-virtq-correctness/`; `continuation-sha256.txt` inventories
them without changing the original historical inventory. The integration
sidecar appends this continuation to the original record. PR #497 remains
draft while the explicit modeling stop and unfinished gates are unresolved.
