# R0.1D - TLB shootdown acknowledged and page-table lifecycle

**State:** complete for the bounded four-CPU acknowledged-leaf-lifecycle
contract. The host model, three isolated normal `-smp 4` fixtures, one
terminal no-ACK fixture, and `tools/verify-r01d-log.ps1` have passed.

## Previous contract

`PageTableManager::{map_page,unmap_page}` changed a PTE and called
`flush_vspace_invalidations_batched`. The initiator did local `invlpg`, chose
remote CPUs from `VSpaceRecord.affinity`, sent vector 251, marked inactive TCBs
stale, and returned. Vector 251 reloaded CR3 but had no request payload, ID,
ACK, completion wait, or timeout. Affinity used `try_lock`, so updates could be
lost. `ACTIVE_VSPACES` was written before a scheduler CR3 switch and was not
used by selection. The provisioned-stack path used `unmap_page_no_flush` then
freed its frame immediately.

| Step | Symbol | Synchronization | Published state | Prior failure |
| --- | --- | --- | --- | --- |
| PTE change | `map_page` / `unmap_page` | caller/VMM locking | none | stale translation could survive |
| local flush | old `flush_*` | none | none | no request identity |
| remote IPI | vector 251 | LAPIC delivery | none | handler knew no VA/range |
| return/reclaim | caller | none | `tlb_stale` only | no completion proof |

## New protocol and ordering

One `spin::Mutex` serializes initiators. Atomics hold `ShootdownId`, PML4
(`AddressSpaceId`), generation (currently the monotonic ID), first VA/page
count, initiator, operation, target and ACK masks. The host model formalizes
`Idle -> Preparing -> Published -> IpisSent -> WaitingForAcks -> Completed`;
failure transitions to `TimedOut` or `Faulted`, neither permitting reclaim.

The coordinator writes fields, Release-publishes `Published`, and only then
sends IPIs. The handler Acquire-loads state/payload, reloads CR3, then ORs one
CPU bit with AcqRel. The initiator Acquire-loads the mask and completes only on
exact equality. Duplicate, stale and non-target ACKs cannot complete another
request. The handler takes no coordinator/VMM/logger lock. Timeout is bounded;
the VMM panics rather than freeing or reusing memory after it. The separate
`r01d-tlb-ack-timeout` feature withholds AP3's ACK and halts terminally.

## Targets and lifecycle

The fixed scheduler topology is four CPUs although `ACTIVE_VSPACES` has eight
slots. AP bring-up publishes only IDs 0--3 to `ONLINE_TLB_CPUS`; higher bits
are masked. The old affinity and active-CR3 records are not sufficient during
the assembly CR3 transition, so R0.1D intentionally broadcasts to every online
scheduler CPU, including the initiator. A CPU leaving or entering a VSpace
during selection is still invalidated; this is documented conservative
over-targeting, not a topology expansion.

`map_page`, `unmap_page`, frame unmap/protect (through those methods), loader
mapping, and provisioned-stack release use the acknowledged path. The stack
destroy path no longer bypasses it. `unmap_page` returns the physical frame only
after completion. There is no general address-space/page-table-level destructor,
so no claim is made about future table-level reclaim.

## Evidence and limits

The host harness has 42 deterministic tests, including local/remote masks,
invalid masks, pre-publish ACK, duplicate/non-target/stale ACK, incomplete
completion, timeout, serial requests and ID wrap. A disposable `-smp 4` boot
observed online remotes cache frame A, remap to B, reload on vector 251, observe
B, contain duplicate and completed-request IPIs, then unmap/free after ACK.

The concurrent fixture wakes AP3 through the existing PULL_TASK IPI; AP3 and
BSP issue different `unmap_page` requests against two disposable VAs, and the
shared page-table-edit lock makes the competing request observable before
either frame is freed. Each request still waits for a real all-online-CPU ACK
set. Three isolated normal boots emitted every required success marker with no
`#PF`, `#UD`, panic, timeout, or `TLB.*failed` event. The dedicated
`r01d-tlb-ack-runtime` profile halts cleanly after those markers, so unrelated
later userland self-tests cannot contaminate this focused test log; the base
`r01d-tlb-ack` feature continues normal boot. The terminal timeout fixture
withheld AP3, emitted its required marker and then panicked by contract without
reclaim. `tools/verify-r01d-log.ps1 -LogPath <normal> -TimeoutLog <timeout>`
requires the paired evidence.

PCID, INVPCID, ASID abstraction, NUMA, CPU hotplug, page-table COW, table-level
destruction/reclaim, and new huge pages remain out of scope.

## F-20-4 update (Phase 20.6d): wedged-CPU semantics for retained records

`unmap_page` clears the PTE BEFORE the acknowledged shootdown, so a timed-out
unmap leaves a mapping record whose `translate` can never prove the stale remote
TLB entry is gone. The record is now marked `shootdown_pending` (in the reclaim
pass and in the `SYS_FRAME_UNMAP`/`SYS_FRAME_PROTECT` failure arms) and the next
reclaim pass RE-DRIVES `retry_vspace_shootdown` for the recorded vaddr instead
of dropping the record on `translate → None`:

- **ACK on re-drive** — the stale entry is proven gone; the record drops and the
  frame may be reclaimed.
- **Timeout on re-drive** — the frame stays retained; each reclaim pass retries
  (bounded work per pass, unbounded across passes). A permanently wedged CPU
  keeps the frame retained forever: a bounded leak, never an unsafe free.
- **Owner destroyed meanwhile** — the `Destroyed` arm drops the record without a
  flush: the tables were already reclaimed, so no live TLB can translate through
  them (the wedged CPU's stale entry names a dead address space).

`map_page` no longer panics on a timed-out install-ack (F-20-9): the just-
installed PTE is rolled back (`unmap_page_no_flush` + local `invlpg`) and the
call returns `Err`. A remote CPU may hold a stale entry naming the still-owned
frame; the failed map neither commits a PTE nor frees the frame, so the residual
is the same bounded timeout contract, not a new hazard.
