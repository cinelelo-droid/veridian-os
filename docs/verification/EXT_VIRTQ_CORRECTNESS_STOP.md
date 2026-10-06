# EXT-VIRTIO-QUEUE-CORRECTNESS: stop (b)

The requested Part B invariant 3 is refuted by a valid completion whose
interrupt is correctly suppressed. This is a specification/modeling issue
in the requested product, not a demonstrated defect in this device-model
path. Implementation stopped under the brief's explicit condition (b):
"a violation whose witness shows the model is correct-but-the-graph-product-is-wrong".
The invariant was not silently corrected or weakened. No production fix,
fixed-defect pin, or completed-lane claim is published.

The branch starts at the fetched `origin/wave1/integration` commit
`2733b891f9de4c1a59ba1033dc6b4b9dc192847b`. The remote name contains a slash;
`origin/wave1-integration` does not exist.

## The field-direction conflict

The requested invariant says every **completion** crossing **avail_event**
must raise exactly one kick/interrupt. In a split queue, these fields govern
opposite directions:

| Field | Written by | Counter whose advancement requires notification | Notification direction |
| --- | --- | --- | --- |
| `used_event` in the available ring | driver | device's used-ring publication | device interrupt to driver |
| `avail_event` in the used ring | device | driver's available-ring publication | driver kick to device |

This direction is specified in the
[OASIS split-ring source, pinned at bb1dd2e1fe89b862f38f15873d835a698b196f89](https://github.com/oasis-tcs/virtio-spec/blob/bb1dd2e1fe89b862f38f15873d835a698b196f89/split-ring.tex#L324),
under Used Buffer Notification Suppression and
[Available Buffer Notification Suppression](https://github.com/oasis-tcs/virtio-spec/blob/bb1dd2e1fe89b862f38f15873d835a698b196f89/split-ring.tex#L506).
For a single completion, the interrupt threshold is reached when the slot
being written equals `used_event`; publishing advances `used.idx` to that
slot plus one, modulo 65536. `avail_event` has no role in that decision.

The unchanged production implementation follows that direction:
`SplitQueue::needs_irq` reads `used_event` at
`vmm_smoke/src/virtio/queue.rs:992`; `set_avail_event` writes the opposite
field at line 605. `VirtioPciDevice::raise_queue_irq` calls `needs_irq` at
`vmm_smoke/src/virtio/pci.rs:1378` and returns `None` when suppressed.

## Production-executed BFS witness

[`virtq-event-direction.rs`](virtq-event-direction.rs) imports the production
`guestmem.rs`, `queue.rs`, and `pci.rs` verbatim via `#[path]`. No rewritten
queue/PCI transition, mocked interrupt decision, or edited production body
is used. Each BFS edge replays the shortest parent path into fresh production
objects, then executes the selected public operation.

The finite domain contains one legal, writable chain on queue 0; an enabled,
unmasked MSI-X entry 1; EVENT_IDX accepted through actual PCI feature/status
writes; event values 0/1; descriptor write before available publication;
and both vCPU notify labels, including early and repeated empty notifies.
Deduplication retains the full production device Debug representation,
every RAM byte, the driver/device protocol flags, and the observed IRQ count.
There is no state quotient or omitted production-state field in this product.
The queue and notify service transaction executes synchronously on the VMM
strand. This domain is sufficient to refute the requested universal claim;
it does not establish all-interleaving concurrency, wrapping, reset, indirect,
malformed-input, or MSI-X isolation guarantees.

The closure and shortest witness are verbatim in
`kernel/logs/ext-virtq-correctness/event-direction-bfs.log`:

```text
event-direction BFS: 18 states; 61 transitions; 8 completion edges; 2 requested-invariant violations; 0 spec-direction violations
shortest witness (4 transitions after legal negotiation/queue enable):
  1: DriverSetsUsedEvent1
  2: DriverWritesDescriptor
  3: DriverPublishesAvail
  4: NotifyCpu0
  completion observation: Observation { old_used: 0, new_used: 1, used_event: 1, avail_event: 0, irq: None }
STOP (b): completion IRQ reads used_event; avail_event controls driver kicks. No production fix or replacement invariant applied.
```

The two violating edges are the same legal completion reached from the two
vCPU notify labels. `old_used=0` crosses the requested `avail_event=0`
threshold, but the actual completion threshold is `used_event=1`; the first
completion must be allowed to remain suppressed. Used entry `{id: 0, len: 16}`
and `used.idx=1` are verified in guest RAM, with `NEEDS_RESET` clear.
The separate specification-direction oracle uses the previous slot equality
and does not call production `vring_need_event`. It demonstrates correctness
of this witness, not a substitute green verdict for the requested invariant.

Log SHA256:
`22cc78713cc6b767c131f948c863abfaace6592317b95b97e3afe9cffeacc13b`.

Production-input SHA256s:

| Input | SHA256 |
| --- | --- |
| `queue.rs` | `cd1f7b45f5643b5456ed7cb0c90aba126cdf51b4d39f71f0f33ff89fa4d40b7c` |
| `pci.rs` | `88ceb7590b08802520ef889caf13c9199ace837fe8363227ae98eadee144356a` |
| `guestmem.rs` | `9367514524808154642138e66b381e45b3c5ac362d5eeb65ba66e9dc6bd3f2bd` |

## Task and gate status at the stop

| Requested work | Status |
| --- | --- |
| Part A 1: indirect descriptors | Existing feature offer and walk observed; no new fix or live completion verdict |
| Part A 2: EVENT_IDX | Existing offer and suppression executed in the witness; complete contract not verified |
| Part A 3: queue reset | Not proved or modified after the stop |
| Part A 4: per-queue notify | Not proved or modified after the stop |
| Part A 5: malformed descriptors | Not proved or modified after the stop |
| Part A 6: per-queue MSI-X | Entry 1 used in this witness; no isolation-product or carrier verdict |
| Part B 1: monotonicity | Full product not built |
| Part B 2: conservation | Full product not built |
| Part B 3: suppression as written | Refuted: 18 states / 61 transitions / 2 violations; stop (b) |
| Part B 4: doorbell atomicity | Full product not built |
| Part B 5: MSI-X isolation | Full product not built |
| Part B 6: reset epochs | Full product not built |

No `defect_*` pins were written: nothing was fixed, and the original failing
requirement remains refuted. The completed-lane pin module, MODS/ROWS/END
admission, and TRACK-U completion row were not added after the stop.

The ABI freeze command passes once this new branch tracks the fetched
integration base. The initial run had no recognized upstream and replayed
from the manifest baseline, reporting five historical uncovered transitions;
its output remains in `abi-freeze.log`. Configuring the actual fetched
upstream lets the unchanged gate independently verify its existing bound
`3553a7e24ba7`. `abi-freeze-tracked-base.log` records exit 0 and identical
frozen surfaces. No frozen bytes or gate assertions were changed.

The initial unfiltered base-suite attempt used the requested 16 MiB stack
setting, from `/tmp`, with a detached worktree and isolated target directory.
The harness compiler was killed by SIGKILL before a test binary ran; cargo
returned 101. The raw output is `suite-base-build-sigkill.log`. No red sets
exist from this attempt. The paired base/head suite gate is incomplete; no
zero-healed, newly-red classification, or whole-suite green claim is made.

The pinned nightly `2026-09-02` is unavailable from static.rust-lang.org
(HTTP 404, recorded in `toolchain-probe.log`). The standalone witness and
the failed suite-build attempt used explicitly selected
`nightly-2025-09-02`, rustc `1.91.0-nightly (7aef4bec4 2025-09-01)`.
The repository toolchain file is unchanged.

The native carrier cannot run in this workspace: `/dev/kvm` is absent,
neither VMX nor SVM is exposed, and QEMU is absent. Observed preflight facts
are in `carrier-environment.log`. The canonical
`carrier-release.host-smp1-m768.log` was not created; no guest marks, live
exercise SHA, or carrier PASS is fabricated. A KVM-capable runner is still
needed for any resumed live work.

No ELF input or stage-span byte changed, so the conditional FEATURED union
remeasure is not triggered by this stop-report delta. No new measurement is
claimed. Production VMM, kernel, shared, libveridian, loader, existing host
pins, and personas remain byte-identical to the fetched base.

The commands and checks are recorded in
`kernel/logs/solo-integration/ext-virtq-correctness.cmd.txt`. A resumed task
needs an explicit resolution of the event-field invariant before further
implementation or green product claims.
