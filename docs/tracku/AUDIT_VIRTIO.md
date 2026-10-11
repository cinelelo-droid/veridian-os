# AUDIT_VIRTIO -- w25-audit-virtio

Deep hostile static audit of `kernel/src/virtio/` (15,354 loc), the
virtio device/queue surface: split + packed virtqueue walkers, ring
runtime, status/feature machines, PCI transport, and the broker->CSpace
handoff registry. Audited at `wave1-integration` fork `f36095297`
(short `f36095297`).

Threat model: descriptor rings and queue state live in driver-shared
memory -- an adversarial or buggy guest driver / device peer can rewrite
descriptors, indices, used/avail rings at any time. Every read of
peer-writable memory is untrusted input.

Verdict: **0c / 1M / 3m / 2n** -- findings F-VIO-1..6.

## Coverage

Every .rs file under `kernel/src/virtio/` was walked: the chain walkers
(`queue/chain.rs` 1,606; `queue/packed/chain.rs` 2,011; `queue/ring.rs`
1,106; `queue/packed/state.rs` 996), the status machine
(`core/status.rs` 934), feature negotiation (`core/features.rs` 781),
the handoff registry (`handoff.rs` 693), PCI transport
(`transport.rs` 481), queue set (`device/queue_set.rs` 268), and all
layout/position/event/scratch/descriptor/flags/notify/endian/memory/
address/access modules plus `boot_selftest.rs`.

## Findings

### F-VIO-1 (M) -- VIRTIO_DEVICES tombstones are permanent: revoked entries never free their slot or BDF

`handoff::register_device` (handoff.rs:201-208) allocates only into
`slot.is_none()` cells and refuses `DuplicateBdf` for ANY entry matched
by `table.iter().flatten().any(|e| e.bdf == bdf)` -- the scan does not
filter `e.active`. `teardown_device` (handoff.rs:675-677) retires the
entry in place (`entry.active = false; queue_armed = false;
queue_notify_offset = None; armed_queue_idx = 0`) but never writes the
slot back to `None`.

Reachable trace: `register_device` -> `revoke_device` ->
`teardown_device` leaves a `Some` tombstone. (a) The same BDF can never
be re-registered -- a PCI hotplug re-detect or claim-teardown/re-claim
of the same function hits `DuplicateBdf` forever. (b) After
MAX_VIRTIO_DEVICES (=4) cumulative registrations the table is
permanently `TableFull` -- no virtio device can ever be handed off
again, regardless of revocation order. Liveness loss on a normal
lifecycle path -> M.

### F-VIO-2 (m) -- mint-once latch is check/set across two lock acquisitions

`mint_device_capability` (handoff.rs:304-329) reads `entry.handed_off`
under the table lock and returns the cap; the latch is only set by
`mark_handed_off` (handoff.rs:331-338) in a *separate* lock acquisition
after the caller installs the cap (`cap/space.rs:4132` mint, `:4165`
mark). Two concurrent SYS_VIRTIO_BIND paths can both observe
`handed_off == false` and mint duplicate `VirtioDevice` caps for one
device handle. Contained today by the `ownership::claim_state` gate in
the bind syscall (the "second mechanism"), but the latch itself is
non-atomic -> m.

### F-VIO-3 (m) -- `parse_capabilities` rejects legal non-virtio vendor caps

`VirtioPciDevice::parse_capabilities` (transport.rs:166-172) errors
`InvalidCapList` on any `PCI_CAP_ID_VNDR` cap with `cap_len < 16`
*before* consulting `cfg_type` -- but a 3..15-byte vendor cap is legal
PCI and is simply not virtio (cfg_type would disambiguate). A
conforming device carrying an extra vendor cap fails enumeration
entirely -> spec deviation on a reachable path -> m.

### F-VIO-4 (m) -- packed `walk_indirect` lacks the split walker's table guards

`ActivePackedQueue::walk_indirect` (queue/packed/chain.rs:832-854):
(a) no entry-count cap -- `entries = table_len / 16` with `table_len`
u32 can declare ~268M entries; the split walker refuses
`IndirectEntryCountTooLarge` beyond `MAX_INDIRECT_ENTRIES = 65_536`
(queue/chain.rs:26,:1533). The WorkLimit bounds descriptor reads, but
`validate_range(table_addr, table_len_u64, Read)` covers the *whole
declared span* on every acquire attempt -- up to ~4GiB of validation
work per doorbell. (b) no table-address alignment check -- the split
walker requires `IndirectAddressMisaligned` (:1529); packed accepts a
misaligned table, contra the spec's 16-byte alignment rule -> m.

### F-VIO-5 (n) -- `compute_notify_offset` bounds the doorbell by BAR grant, not by the notify cap length

`compute_notify_offset` (transport.rs:239-257) returns
`notify.offset + queue_notify_off * mult` with checked arithmetic; the
only downstream bound is `checked_mmio_addr` vs `bar_len` -- the
declared `notify.length` is never consulted. A device-supplied
`queue_notify_off` can steer the doorbell anywhere in the granted BAR
(including over the common/isr/device config regions). Contained to the
device's own grant; also feeds the revoke fault-probe doorbell -> n.

### F-VIO-6 (n) -- `teardown_device` leaves stale stamps on the tombstone

Alongside F-VIO-1: `teardown_device` leaves `iommu_domain`, `window`,
and `handed_off` untouched on the never-freed entry (handoff.rs:675-677).
All current readers gate on `active` so they are dormant -- but the
stamps compound the tombstone problem and invite future-edit hazards
-> n (records-level).

## Honest negatives (dispatch questions answered)

* Descriptor-chain termination: split walks use `visited_test_set`
  cycle detection + `st.count` work bound + `table_entries` bound per
  `read_desc`; packed direct walks are bounded by
  `st.count >= qsz -> ChainLongerThanQueue` (positions advance mod q,
  cannot cycle silently); packed indirect loops are linear in `entries`
  and bounded by `st.count >= limits.max_descriptors -> WorkLimit`.
* Index math: all avail/used/desc addresses via `checked_add`;
  `avail.ring[last % q]` / `used.ring[used_idx % q]` shadow-indexed
  (kernel never trusts guest `used.idx`); `avail_idx` fresh-read per
  acquire with `pending > q -> AvailOverrun`.
* Double-consume: `in_flight` markers reject second acquires
  (`InFlightBusy`); abort drops release without advancing the cursor;
  `complete()` requires `inf.head == head` (`CompletionMismatch`).
* Used-length forging: `used_len <= writable_bytes` (split) /
  `bytes_written <= writable_bytes` (packed); used element validated
  `validate_range(elem, 8, Write)` fresh at publish.
* Ordering: split publishes used element then release-stores used.idx;
  packed marks secondary positions first (each with its own wrap bits)
  then the head last (`publish_head_used`, release fence), so the
  driver never sees a used head before the chain's tail marks.
* Flag probes: packed acquire/poll read ONLY the flags first,
  classify availability, then `parse_packed_chain` re-reads and
  re-validates (`PublicationMismatch` on flips) -- the probe cannot be
  tricked into a stale body read.
* Status machine: `driver_write` is fully transactional --
  `BitClearForbidden` (append-only), `DeviceOwnedBitSetByDriver` on
  DEVICE_NEEDS_RESET, `FailedCombinedWithProgression`, step-skip
  checks, DRIVER_OK gated on prior FEATURES_OK + stored negotiation;
  `may_process_queues` requires !FAILED && !NEEDS_RESET &&
  accepted_features.
* Feature negotiation: `set_acknowledged`/`accept_features_ok` reject
  after finalize (`RenegotiationForbidden`); `validate_acknowledged`
  enforces offered-superset + policy dependencies; `operational()`
  demands exact device_id + epoch + negotiation_id + bits.
* Resets: `device_reset`/`try_reset` clear owner and bump generation/
  epoch so stale bindings die; Rust's borrow rules make an in-flight
  lease and `queue_reset` mutually exclusive (`queue_reset_bound`
  requires VIRTIO_F_RING_RESET + exact binding + split format).
* DMA aliasing: `activate` commits the memory domain after validating
  desc/avail/used (split) or desc-rw/driver-event-r/device-event-w
  (packed) permission sets; buffer I/O re-checks offset/len vs the
  declared descriptor length and `require_memory_domain` is enforced
  per acquire/complete/notify.
* Transport: cap walk is bounded (`cap_ptr + 2 <= len`, `cap_ptr + 16`
  for virtio, `hops < 48`, `offset + length` checked, self-loop break);
  every MMIO access goes through `checked_mmio_addr` vs `bar_len`;
  notify multiplier gated on `cap_len >= 20`.
* Handoff revoke order: unmap+flush -> deterministic fault probe
  (requester-id matched, bounded spin) -> reset + retire -- and
  teardown retires live surface even when the reset write fails
  (A-VIRT-1-4).

## Prior ledger context

V-01..V-03 already minted on this surface (F-DMA-6 dup window --
MERGED; V-02 iommu-domain conditional -- CONDITIONAL-BENIGN; V-03
enable-before-notify_off read -- MERGED @266f8231a). None re-minted.
Sibling `r_audit_virtio_dev` covers the vmm_smoke guest-side device
emulation -- disjoint surface.

## Records

* host pin `kernel/tests/r01a-host/src/r_audit_virtio.rs` (defect_*
  armed-RED at the fork base; census cells re-derived live at pin).
* TRACK-U +1 END row `| w25-audit-virtio |`; lib.rs x3 admits;
  `.gitignore` negations for `kernel/logs/w25-audit-virtio/` + sidecar
  `kernel/logs/solo-integration/audit-virtio.cmd.txt`.
