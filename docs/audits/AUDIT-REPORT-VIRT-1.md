# AUDIT-REPORT-VIRT-1 — the eleventh external adversarial audit cycle

**Lane:** `audit/virt-1` (audit-virt-1). Audited tree `84352a37` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`
— this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_virt_audit1.rs`, the README tally row,
the `| audit-virt-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/SCHED/MEM
cycles.

**Verdict:** `findings-filed` — **0c/3M/5m/8n** — F-VIRT-1-1..8 plus
notes A-VIRT-1-1..8. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| split queue ring mechanics | `kernel/src/virtio/queue/{chain,ring,state,config,layout,size,desc,format,error,mod}.rs` | `findings-filed` — F-VIRT-1-4 |
| packed queue ring mechanics | `kernel/src/virtio/queue/packed/{chain,position,state,event,notify,descriptor,flags,layout,scratch,mod}.rs` | `findings-filed` — F-VIRT-1-3, F-VIRT-1-5; A-VIRT-1-1/3/6 |
| core contract (status/features/memory/notify/endian/address/access) | `kernel/src/virtio/core/*.rs` | `conformant` |
| PCI transport + capability parse | `kernel/src/virtio/transport.rs` | `findings-filed` — F-VIRT-1-8 (feeds F-VIRT-1-2) |
| device queue set | `kernel/src/virtio/device/{mod,queue_set}.rs` | `clean` |
| handoff table + revoke/teardown | `kernel/src/virtio/handoff.rs` | `findings-filed` — F-VIRT-1-2 (probe/reset doors); A-VIRT-1-4 |
| boot provisioning / selftest | `kernel/src/virtio/boot_selftest.rs` | `findings-filed` — F-VIRT-1-8 context; A-VIRT-1-7 |
| LDD syscall doors | `kernel/src/syscall/mod.rs` (`SYS_VIRTIO_*`, `virtio_roundtrip_result`, `validate_dma_window`, `dma_map_and_record`, `setup_queue_epilogue`) | `findings-filed` — F-VIRT-1-1, F-VIRT-1-2, F-VIRT-1-6, F-VIRT-1-7; A-VIRT-1-5 |
| cap-space / broker glue | `kernel/src/cap/space.rs` (`bind_virtio_to_cnode_slot`, `dma_{retain,release}_phys_range`), `kernel/src/platform/broker/authority.rs` | `conformant` |
| IOMMU adjacency (drain hold, fault probe, IRTE band) | `kernel/src/iommu/{mod,intel_ir}.rs` | `conformant` |
| userland blk request construction (adjacent glue) | `crates/virtio-blk-driver/src/main.rs` | `clean` with note A-VIRT-1-8 |

## B. Surface dispositions

- **Split ring** — chain parser carries the full `ChainError` alphabet,
  `ChainLimits` bound descriptor count to `queue_size` and total bytes
  to `SPEC_MAX_TOTAL_BYTES`, cycle detection runs over `visited_words`,
  `heapsort_events` gives O(n log n) overlap sweeps, and `check_metadata`
  rejects any payload overlapping descriptor/avail/used regions.
  One metadata-check gap in the indirect-table path — F-VIRT-1-4.
  `ring.rs` acquire/complete ordering is sound: `pending_avail` wraps
  into `AvailOverrun`, `used_len` is bounded by `writable_bytes`,
  used-elem addresses index `index % queue_size`, release ordering
  precedes used publication, and `used_notification_intent_fail_open`
  fails open through EVENT_IDX/need_event and the NO_INTERRUPT flag.
- **Packed ring** — six ordered parse gates, availability-first
  classification (`classify_raw_descriptor_state`), flags-first reads
  with the acquire barrier before body reads, reserved-flag rejection
  (never normalized), indirect entries refuse NEXT/INDIRECT/AVAIL/USED,
  `walk_indirect` DOES `check_metadata` the table range. Filed: the
  used-mark wrap bug (F-VIRT-1-3) and the quadratic overlap sort
  (F-VIRT-1-5).
- **Core contract** — `core/status.rs` is fully transactional: bit-clear
  forbidden, unknown bits rejected, FAILED blocks progression,
  NEEDS_RESET is device-owned, FEATURES_OK requires a finalized
  negotiation bound to device+epoch, DRIVER_OK requires FEATURES_OK and
  stored features; `may_process_queues` is `driver_ok && !failed &&
  !needs_reset && accepted`; `operational()` demands exact
  negotiation+device+epoch+bits. `core/features.rs` enforces
  acked⊆offered and binds the negotiation non-Clone to the owner. No
  findings.
- **IOMMU adjacency** — `drain_held_binding` runs the gate prefix, a
  one-hold armed-notify read, the `UnsafeToEnable` provability gate,
  disarm, `revoke_domain_mappings`, a requester-id-filtered fault
  probe, and always lands the detach tail in the blocked domain.
  `intel_ir.rs` parks attach-time IRTEs at a fixed vector above the
  IPI band and below APIC spurious, and the kernel-owned band
  allocates top-down out of a 64-bit free map. No findings.
- **cap/broker glue** — `bind_virtio_to_cnode_slot` gates on the
  SystemManager profile + `ownership::claim_state` exclusivity +
  capacity + fail-safe unwind. `dma_retain_phys_range` /
  `dma_release_phys_range` are symmetric per-object dedup walks —
  the F-39-2-A retention fix is intact. `authority.authorize` is a
  proper containment check (subset of pre-authorized ranges, zero
  permissions never authorizable), which is what confines
  `SYS_VIRTIO_DMA_MAP` `vaddr` to the G3 window.
- **Userland blk driver** — `check_range` fail-closed (1..=D3_MAX_SECTORS
  and `buf_len == count*512`), drain-before-submit (`reconcile_used`)
  fixes the expected used entry before notify, IRQ unmask precedes the
  doorbell, used-element geometry accepts exactly the two legal WRITE
  shapes, unknown `status` bytes reject through `BlockStatus`. One
  note: device `capacity` is never read — A-VIRT-1-8.

## Findings

#### F-VIRT-1-1 (M) — SETUP_QUEUE commits device state before the translation check, and TRANSLATION_LOGGED makes that check run at most once

**surface:** `kernel/src/syscall/mod.rs` — `SYS_VIRTIO_SETUP_QUEUE` arm +
`setup_queue_epilogue`; `kernel/src/virtio/transport.rs` `mmio::setup_queue`

**stream:** LDD syscall doors (`SYS_VIRTIO_SETUP_QUEUE`)

**reach:** any process holding a `VirtioDevice` cap with `WRITE` — the
minted driver domain — on any `active` handoff entry.

**bound analysis:** the arm calls `transport::mmio::setup_queue` first
(`kernel/src/syscall/mod.rs:4691`), which writes the driver-supplied
`queue_idx`, `queue_size`, and all three ring IOVAs into the common-cfg
registers and finishes with `write_bar16(bar_base, common_offset + 28, 1)`
— `queue_enable = 1` (`kernel/src/virtio/transport.rs:349`). Only
*after* the BAR is programmed does the epilogue run
(`kernel/src/syscall/mod.rs:6029`), and inside it
`mark_queue_armed_indexed` stamps `queue_armed`/`queue_notify_offset`/
`armed_queue_idx` at line 6031 — again *before* any check. The actual
translation verification is gated behind
`if crate::virtio::boot_selftest::TRANSLATION_LOGGED.load(Ordering::Acquire)
{ return notify_off; }` at line 6035: a process-wide `static AtomicBool`
in `boot_selftest.rs:24`, latched by the first successful verification.
So the `iommu_domain` consult at line 6039 executes only on the very
first `SETUP_QUEUE` call in the boot — every subsequent queue on every
device returns `notify_off` success without ever looking at a domain
stamp. Worse, when the first call fails (`no-domain-bound`, line 6053),
the BAR writes and the armed record are already committed: the
`SYS_VIRTIO_NOTIFY` doorbell path (`entry.queue_notify_offset` →
`notify_queue`) remains fully usable on an untranslated queue, and the
failure return gives the driver no reason not to ring it.

**severity + trigger sketch:** **major.** Driver with a device cap calls
`SYS_VIRTIO_SETUP_QUEUE` on a device whose `iommu_domain` is `None`
(e.g. a claim-facing entry registered by `register_claim_facing_virtio`
before `SYS_DMA_ATTACH_DEVICE` stamps it): the queue goes live with
driver-chosen physical ring addresses and stays armed, and every later
`SETUP_QUEUE` — on ANY device — skips the check once the first latch
fires. The escape depends on VT-d denying DMA for devices without a
programmed context (the code never asserts that policy here); on a
non-deny policy or a `!iommu-program` build it is a straight
untranslated-DMA-by-driver outcome, and on deny policy the queue still
stands armed+enabled against untranslated IOVAs.

**owner suggestion:** run the domain stamp check before `setup_queue`
touches the BAR (a stamped `iommu_domain` is a precondition for
programming ring addresses, not an epilogue); make the hardware-readback
verify per-queue/per-device (a `TRANSLATION_LOGGED` per entry, or delete
the latch and verify on every call); on failure unwind the armed record
(`disarm_queue_for_bdf`) and rewrite `queue_enable = 0`. Audit lane does not fix.

#### F-VIRT-1-2 (M) — capability-declared MMIO offsets are used as physical offsets into the granted BAR with no bound vs the recorded extent — and the notify cap's BAR selector is discarded

**surface:** `kernel/src/virtio/transport.rs` (`checked_mmio_addr`, the
`mmio` accessors), `kernel/src/syscall/mod.rs` (`SYS_VIRTIO_NOTIFY`,
`SYS_VIRTIO_READ_ISR`, `SYS_VIRTIO_GET_STATUS`, `SYS_VIRTIO_SET_STATUS`),
`kernel/src/virtio/handoff.rs` (`revoke_device` fault probe,
`teardown_device` reset)

**stream:** LDD syscall doors + internal revoke/drain probes

**reach:** every MMIO door — the driver supplies nothing but a `u16`
value for NOTIFY and a status byte for SET_STATUS; all offsets come from
the device's own capability records and registers. A hostile
device/EMULATED personality (or a misconfigured inventory entry)
controls `common.offset`, `isr.offset`, `notify.offset`,
`queue_notify_off`, and `notify_off_multiplier`; `entry.bar_len`
(`kernel/src/virtio/handoff.rs:48`, populated from `mmio.length()` at
line 86) is recorded and never consulted anywhere in the tree.

**bound analysis:** every accessor funnels through
`checked_mmio_addr` (`kernel/src/virtio/transport.rs:68`), which checks
`bar_base_phys + offset + DIRECT_MAP_OFFSET` for arithmetic overflow and
nothing else — no upper bound against the granted BAR extent, and the
underlying map is a fixed `map_mmio_region(bar_phys, 0x1_0000)`
(`boot_selftest.rs:114`) regardless of the recorded grant length. The
exposed doors:

- `SYS_VIRTIO_NOTIFY` (`syscall/mod.rs:4714`): `off` comes from
  `compute_notify_offset` — `notify.offset + queue_notify_off *
  notify_off_multiplier` (`transport.rs:206-219`), all device-supplied —
  and the returned `Ok((_bar, off))` at `syscall/mod.rs:4703` shows the
  cap's BAR index is computed and then **dropped**. The write at
  `notify_queue(entry.bar_phys, off, frame.rsi as u16)` (line 4734)
  lands a driver-chosen `u16` at an arbitrary physical address. The same
  unchecked write is re-used by the revoke fault probe
  (`handoff.rs:493`) and by `drain_held_binding`'s armed-notify read.
- `SYS_VIRTIO_READ_ISR` (`syscall/mod.rs:4749`): `isr.offset` is taken
  verbatim (`e.device.isr_cfg` → `(e.bar_phys, isr.offset)` at line
  ~4764) into `read_isr_status(bar_phys, isr_off)` — a physical byte
  read whose value is returned to the ring-3 driver (line 4788).
- `SYS_VIRTIO_GET_STATUS`/`SET_STATUS` (lines 4797/4826): `common.offset`
  feeds `get_device_status`/`set_device_status` byte R/W at
  `bar_phys + common.offset + field`; `teardown_device` writes the reset
  byte at the same unchecked offset (`handoff.rs:558`).

Any of these landing outside the mapped 64 KiB window is a kernel page
fault (single-threaded boot CPU → unrecoverable crash); landing on
another device's mapped BAR or on direct-mapped RAM is a stray write /
phys byte read outside the grant.

**severity + trigger sketch:** **major.** Trigger is a device whose caps
carry out-of-grant offsets (malicious device, or a fuzzed/mis-programmed
capability list) plus one driver syscall — NOTIFY for the write, READ_ISR
for the read-to-userspace. The grant extent is the security contract the
broker issued; it is recorded and never enforced.

**owner suggestion:** plumb `bar_len` into every `checked_mmio_addr`
call as `offset + field_span <= bar_len`, or bake the bound into a
single `entry.mmio_read/write(offset, width)` that consults the recorded
grant; honor the cap's `bar` index for notify (a cap may name a BAR other
than the common-cfg BAR — the current code always uses `entry.bar_phys`,
the common-cfg's BAR base, for every cap); refuse caps whose
`offset + length` exceeds the resolved BAR extent at registration time.
Audit lane does not fix.

#### F-VIRT-1-3 (M) — packed `complete()` stamps every secondary descriptor with the head's wrap-derived used mark — lap-crossing chains publish the wrong marks

**surface:** `kernel/src/virtio/queue/packed/chain.rs` —
`PackedChainLease::complete`

**stream:** ring mechanics (packed used-flag publication)

**reach:** every completed packed direct chain whose descriptors straddle
the ring lap boundary — `head.offset() + descriptor_count > queue_size`.

**bound analysis:** at `kernel/src/virtio/queue/packed/chain.rs:1723` the
used mark is computed once from the *head's* wrap counter:

    let avail_used_bits = if self.head.wrap() == PackedWrapCounter::One {
        PACKED_DESC_F_AVAIL | PACKED_DESC_F_USED
    } else {
        0
    };

and at line 1748 the same `avail_used_bits` is written to
`mark_slot_used(layout, memory, pos.offset(), avail_used_bits)` for every
secondary position `pos = self.head.advance(size, i)` — whose own wrap
counter differs once the chain crosses the lap. For a chain at head
`(qsz-2, w1)` with `descriptor_count = 4`, positions `(0, w0)` and
`(1, w0)` get stamped `AVAIL|USED = 0b11` (the w1 mark) where the correct
used mark at a w0 position is `0b00`. In the packed scheme each slot's
consumed state is defined per-position (the mark matching that
position's wrap in the traversal); the VIO-INV-080 head-last comment is
satisfied for ordering but the flag *values* are wrong for every
post-boundary slot.

**severity + trigger sketch:** **major.** A spec-conformant driver
re-using or auditing per-slot used flags on lap-crossing chains sees
positions that read as "not consumed at their own wrap" — stale marks at
w0 positions — producing accounting desync, mis-attributed completions,
or double-completion interpretations depending on the driver's
used-poll strategy. Trigger is deterministic: fill the ring so a chain's
head sits in the last `n-1` slots with `descriptor_count` spanning the
boundary. Consequence is bounded to wrong flag state (the head mark is
always correct, so drivers that poll only the head stay functional) —
filed major for the spec-deviating publication rather than a memory
safety escape.

**owner suggestion:** derive the mark per position —
`let bits = if pos.wrap() == One { AVAIL|USED } else { 0 }` — inside the
secondary loop (and pass `pos` to `mark_slot_used` already computes it;
the head mark stays correct because `pos.offset == head.offset` there).
Audit lane does not fix.

#### F-VIRT-1-4 (m) — split `walk_indirect` never applies `check_metadata` to the indirect table range (packed does)

**surface:** `kernel/src/virtio/queue/chain.rs` `walk_indirect`
(~lines 1510–1601) vs `kernel/src/virtio/queue/packed/chain.rs:846`

**stream:** ring mechanics (indirect descriptor tables)

**reach:** any split queue with `VIRTIO_F_INDIRECT_DESC` negotiated — the
driver chooses the table address.

**bound analysis:** the split walker validates `table_len != 0`,
`% DESC_SIZE == 0`, 16-byte alignment, `entries <= MAX_INDIRECT_ENTRIES`,
range overflow, `memory.validate_range(table_addr, table_len, Read)`,
then stamps `st.indirect = Some(...)` and walks — with no check that the
table range overlaps the queue's own descriptor/avail/used regions. The
packed walker runs `check_metadata(outer_index, table_range, layout)`
at `packed/chain.rs:846` before `st.indirect_table` is set. The split
payload side is still covered (`check_metadata` on each entry's payload,
`check_indirect_payload` against the table itself) and the table is only
ever *read* by the device-side parser, so no write escapes — but the
hardening is asymmetric: an indirect table aliased onto the used ring
makes the parser read descriptors out of the device's own publication
area, and one aliased onto the avail ring lets driver avail-writes
simultaneously mutate the table mid-walk.

**severity + trigger sketch:** **minor.** Consequence is bounded —
device only reads the table, and every payload it names is still
metadata-checked — so this is a conformance/hardening asymmetry, not a
write escape. Trigger: `VRING_DESC_F_INDIRECT` descriptor whose
`addr` names the used ring region.

**owner suggestion:** apply the packed shape —
`check_metadata(outer_index, table_range, layout)` after
`validate_range` in the split walker. Audit lane does not fix.

#### F-VIRT-1-5 (m) — `detect_packed_overlaps` insertion-sorts up to 2·max_descriptors events — quadratic kernel spin on a crafted giant chain

**surface:** `kernel/src/virtio/queue/packed/chain.rs:1094` insertion
loop in `detect_packed_overlaps`

**stream:** ring mechanics (overlap sweep complexity)

**reach:** every packed chain acquisition — cost scales with the chain's
own descriptor count; driver chooses chain shape.

**bound analysis:** the sweep snapshots `2 * interval_len` events into
`scratch.event_buf` and sorts them with a hand-rolled insertion sort
(`for i in 1..ev_needed { while j > 0 { comparisons += 1; ... } }`).
`interval_len` is bounded by `check_scratch` to `limits.max_descriptors ≤
queue_size ≤ 32768`, so the worst case is ~65 536 events → ~2×10⁹
comparisons+swaps in kernel context per `acquire_next`. The split
implementation's `heapsort_events` is O(n log n) for the identical sweep
— the asymmetry leaves the packed path carrying the quadratic the split
path engineered out. `scratch.bump_comparisons` records the count for
diagnostics but nothing caps it.

**severity + trigger sketch:** **minor.** A driver submitting a 32 K-entry
indirect chain (allowed at max queue size) burns multi-second kernel CPU
per acquire — a schedulable DoS primitive bounded by the queue size the
device config permits. Not escalated to major because the bound is
finite and caller-configurable, but the fix is one line's worth of
algorithm choice.

**owner suggestion:** share the split side's heapsort (or a bottom-up
mergesort into the same scratch) for packed; alternatively cap
`interval_len` for the overlap pass at a fixed bound since pairwise
overlap semantics don't need the full event set beyond it. Audit lane does not fix.

#### F-VIRT-1-6 (m) — `SYS_VIRTIO_SET_STATUS` collapses the FEATURES_OK round-trip and never re-reads device status

**surface:** `kernel/src/syscall/mod.rs:4826` `SYS_VIRTIO_SET_STATUS` arm

**stream:** LDD syscall doors (status protocol)

**reach:** the capability-holding driver domain.

**bound analysis:** the arm keys off `status & 0x04` — the DRIVER_OK bit
(line 4839) — and on that path performs `read_device_features`, writes
the accept-masked `driver_features` (VERSION_1|IOMMU_PLATFORM only),
then `set_device_status(..., status | 0x08)` at line 4860 — i.e. it sets
FEATURES_OK and DRIVER_OK in ONE status write and returns without ever
re-reading device status to confirm the device accepted the offered
features. VirtIO spec §3.1.1 requires the driver to write FEATURES_OK,
re-read status, and only proceed to DRIVER_OK if the device echoes
FEATURES_OK set — the kernel door writes both bits together and skips
the echo check, so a device that rejects FEATURES_OK is driven on
anyway. The non-DRIVER_OK path (line 4884) writes `status` verbatim —
a driver can set FEATURES_OK alone without any `driver_features` write,
and can set FAILED or NEEDS_RESET-shaped byte values the kernel's own
`core/status.rs` machine would refuse — the syscall door bypasses the
transactional status machine entirely (it is the raw MMIO door by
design, but it re-implements part of the protocol incorrectly).

**severity + trigger sketch:** **minor.** QEMU/T fuzzer devices accept
the collapsed write; a device enforcing step order may
mis-negotiate. No privilege escape — just protocol-shaped wrongness at
the door. Trigger: `SYS_VIRTIO_SET_STATUS` with `status=DRIVER_OK`
without a prior FEATURES_OK echo loop.

**owner suggestion:** split the door: feature write → status FEATURES_OK
→ status re-read → require echo before accepting DRIVER_OK; or route the
byte through the `core/status.rs` state machine so the kernel's own
ordering rules apply at the door. Audit lane does not fix.

#### F-VIRT-1-7 (m) — `virtio_roundtrip_result`'s "independent verification" reads the driver's own recorded pages, and ROUNDTRIP_LATCHED is spent before the verdict is validated

**surface:** `kernel/src/syscall/mod.rs:6074` `virtio_roundtrip_result`;
`kernel/src/virtio` `ROUNDTRIP_LATCHED`

**stream:** LDD syscall doors (selftest verdict)

**reach:** the virtio driver cap holder — the verification target is the
driver's own DMA window.

**bound analysis:** the one-shot latch is consumed by
`compare_exchange(false, true)` at `syscall/mod.rs:6088` BEFORE the
verdict code is checked (`frame.rsi != G3_VERDICT_OK` at line 6099) —
a bogus first report permanently burns the single round-trip slot.
Then the "independent kernel-side verification" reads `win.hpa +
DIRECT_MAP_OFFSET` (line 6112) — the recorded window's physical pages,
which are the driver's own mapped DMA frames — and checks
`used_idx == 1`, `elem_id == 0`, `elem_len`, `status` (lines 6115+). The
driver can write every one of those bytes itself; the kernel is reading
memory the driver controls and calling it device-visible evidence.
A driver that fabricates the used ring produces a kernel-printed PASS;
a driver that reports FAIL first wedges the one-attempt gate so a later
honest round-trip can never emit its marker.

**severity + trigger sketch:** **minor.** The verdict feeds the PHASE4
boot markers, not a security boundary — but the latch ordering turns a
self-test flap into a permanent wedge, and the verification reads are
ceremonial: they cannot distinguish a real completion from a driver
writing `used_idx=1` into its own buffer.

**owner suggestion:** latch AFTER the verdict code is validated; verify
against device-published state the driver cannot write (the used-event
suppression area, an ISR bit, or an MMIO-observable queue state) — or
drop "independent" from the comment and mark it as what it is. Audit lane does not fix.

#### F-VIRT-1-8 (m) — `parse_capabilities` accepts capability fields verbatim: `cap_len` ignored, missing notify multiplier normalized to 0, offsets never cross-checked against `length` or the BAR extent

**surface:** `kernel/src/virtio/transport.rs` `VirtioPciDevice::parse_capabilities`,
`compute_notify_offset`

**stream:** transport (capability parse)

**reach:** everything downstream — every MMIO door consumes these fields.

**bound analysis:** the cap walk is bounded (48 hops, `cap_ptr + 16 <=
len`, self-loop break — lines 145-196) but every parsed field is stored
uninterpreted: `let _cap_len = config_space[cap_ptr + 2]` (line 151) is
read and discarded — a cap whose declared length is shorter than the 16
bytes consumed (or shorter than 20 for notify, which needs the
multiplier at +16..+20) is still accepted; `bar`, `offset`, and `length`
are stored verbatim with no `offset + length <= bar extent` check;
`notify_off_multiplier` is `None` whenever `cap_ptr + 20 > len` or the
cap isn't notify — and `compute_notify_offset` then runs
`unwrap_or(0)` (line 211), silently normalizing a missing multiplier to
`offset = notify.offset + queue_notify_off * 0 = notify.offset` —
queue N's doorbell collapses onto queue 0's for every queue index. The
`isr_cfg`/`device_cfg` caps never have their `length` honored at all —
`read_isr_status` reads at `isr.offset` with no `length` bound (which
feeds F-VIRT-1-2). The scan predicate
(`vendor == 0x1af4 || device_id in 0x1000..=0x107f` at
`boot_selftest.rs:35`) is wider than the parser's own
`vendor != VIRTIO_PCI_VENDOR_ID → NotVirtioDevice` rejection
(transport.rs:129) — a foreign-vendor device with a virtio-shaped ID is
probed but fails closed at parse; that half is benign.

**severity + trigger sketch:** **minor.** Mostly feeds F-VIRT-1-2 (the
unchecked doors) — on its own, the `unwrap_or(0)` multiplier collapse is
the concrete wrong-behavior: a notify cap without a multiplier
(malformed config) doorbells queue 0 for every queue, silently. Trigger:
device whose notify cap is `cap_len = 16` (spec permits caps without the
multiplier field only when absent — multiplier missing means the door
geometry is uncomputable, not "0").

**owner suggestion:** honor `cap_len` as the authoritative field count
(`cap_len < 16` → reject; notify with `cap_len < 20` → `MissingNotifyCfg`
rather than multiplier 0); validate `offset + length <= resolved BAR
extent` at registration; propagate the cap's `bar` to consumers instead
of discarding it. Audit lane does not fix.

#### A-VIRT-1-1 (note) — packed `push_payload` silently skips interval recording when scratch intervals are full; split fails `ScratchTooSmall`

`packed/chain.rs:965` guards recording with `if st.interval_len <
scratch.intervals_mut().len()` and increments inside — no error when
full. Split's equivalent refuses loudly. Unreachable today because
`check_scratch` pre-allocates `max_descriptors` interval slots and every
payload consumes at most one descriptor — but the failure posture is
inconsistent: if the bound ever decouples from `check_scratch`, a
dropped interval silently defeats `detect_packed_overlaps` for that
buffer.

#### A-VIRT-1-2 (note) — dead observability fields: `SuppressionUpdateOutcome.partial_advisory_update` never set; `InFlight.writable_capacity` write-only

`ring.rs:156` declares `partial_advisory_update: bool` and every
construction site (lines 928/939/957/969) writes `false` — the field is
never true and never read meaningfully. `ring.rs:229`
`writable_capacity` is stored at :1044 and exposed by
`writable_capacity()` (:436) but no consumer reads it — both are honest
dead weight, no defect, but they imply a suppression-advisory path that
was never wired.

#### A-VIRT-1-3 (note) — packed indirect entries decode `id` but don't enforce it as MBZ

`packed/descriptor.rs:60-61` documents "`id` is decoded but carries no
authority" and the reserved flag bits ARE rejected — the posture is
deliberate and documented; per spec the `id` field of a table entry is
reserved (must be zero) and a conformant device may ignore it — this
implementation stores it uninterpreted, which is the documented choice;
noted so a future strictness pass can flip it intentionally.

#### A-VIRT-1-4 (note) — `teardown_device` ordering: `reset_device` failure leaves `entry.active = true` after the domain revoke; `queue_armed` survives teardown

`handoff.rs:551` — `reset_device(bar_phys, common_off)?` at line 558
propagates before `entry.active = false` (line 568), and teardown never
touches `queue_armed`/`queue_notify_offset`/`armed_queue_idx` — those
are cleared only by `disarm_queue_for_bdf` (drain_held path). On a
revoke where the reset write fails (e.g. the unchecked-offset issue of
F-VIRT-1-2 faults on the common cfg), the entry stays `active` with
domain mappings already revoked: the cap keeps answering doors on a
de-mapped device. Contained (unmapped IOVAs fault), but the
"active-only-after-successful-reset" ordering the docstring promises is
one-sided on the error path.

#### A-VIRT-1-5 (note) — `SYS_VIRTIO_DMA_UNMAP` under `!iommu-program` returns 0 — silent success on a no-op

`syscall/mod.rs` — the `#[cfg(not(feature = "iommu-program"))]` arm of
the UNMAP door returns `0` having done nothing: the driver's window is
never unmapped because nothing ever mapped it; the silent success is
faithful but indistinguishable from a real unmap on builds without the
gate. Cosmetic; flag it if such builds ship.

#### A-VIRT-1-6 (note) — `descriptor_count: u16`/`readable_count`/`writable_count` wrap past 65 535 — unreachable today

`packed/chain.rs:440-441` counts are `u16`; `walk_indirect` admits
`entries <= MAX_INDIRECT_ENTRIES = 65536` — but `st.count >=
limits.max_descriptors` trips WorkLimit first (`max_descriptors <=
queue_size <= 32768`), so the u16 fields can't overflow in the current
binding. If `max_descriptors` is ever decoupled from queue_size, the
counts silently wrap.

#### A-VIRT-1-7 (note) — `bar_base_from_dump` reads the 64-bit BAR's high dword at `want_bar + 1`

`boot_selftest.rs:488-491` — a `want_bar = 5` device reads the dword at
config `0x10 + 6*4 = 0x28`, i.e. past BAR5 into cardbus/ROM territory;
a garbage high dword produces a garbage `bar_phys` and a
`map_mmio_region` of whatever it shaped. Guarded at the top by the
`bar_phys == 0` skip only for the all-zero case — nonzero garbage maps a
wrong region. Device-shaped input again; the fix is `want_bar <= 4` for
the 64-bit leg.

#### A-VIRT-1-8 (note) — the blk driver never reads device `capacity`; sector goes verbatim into the request header

`crates/virtio-blk-driver/src/main.rs` — `check_range` bounds count and
buffer length, but no `capacity` field read exists anywhere in the
driver (`device_cfg` is never consulted) — a sector ≥ capacity relies
on the device's IOERR → `BlockStatus` typed refusal. Fail-closed via
the device, per spec the driver should bound; noted, not filed — the
consequence lands on the device's own refusal path, which is typed.

## C. Coverage matrix

| commissioned area | probed? | outcome |
|---|---|---|
| virtqueue ring mechanics — chain parsing, `next` chains, cycle detection, INDIRECT, chain bounds vs queue_size, buffer totals, used idx wrap, avail/used monotonicity, desc table OOB on crafted len/next | split `chain.rs`/`ring.rs`/`state.rs`/`config.rs`/`layout.rs`/`size.rs`/`desc.rs` + packed chain/state/position/event/descriptor/flags/layout/scratch fully read | F-VIRT-1-3, F-VIRT-1-4, F-VIRT-1-5; A-VIRT-1-1/3/6; wrap/monotonicity/OOB clean |
| transport — feature negotiation, status-bit ordering, FAILED on bad, vendor/device id, irq/config-cap parsing | `transport.rs` + `core/status.rs` + `core/features.rs` fully read | F-VIRT-1-2, F-VIRT-1-6, F-VIRT-1-8; core machines conformant |
| device — blk/gpu request construction, sector overflow, capacity vs bounds, status decode, flush/discard | kernel `device/` holds only `queue_set.rs` (inactive-set bookkeeping — clean); blk request construction lives in `crates/virtio-blk-driver` (adjacent glue — read) | `queue_set` clean; driver `clean` + A-VIRT-1-8 (no capacity read); no gpu request path exists in-tree |
| handoff / boot_selftest — kernel↔driver contract at the LDD boundary; selftest verdicts vs reality | `handoff.rs` + `boot_selftest.rs` fully read | F-VIRT-1-2 (probe/reset doors), F-VIRT-1-7 (ceremonial verdict), A-VIRT-1-4/7 |
| DMA/interplay — SLPT window lifecycle vs `dma_ref_count`, new map paths, IOVA aliasing, unmap-not-installed asymmetry | `SYS_VIRTIO_DMA_MAP`/`UNMAP` + `validate_dma_window` + `dma_map_and_record` + `cap/space.rs` retain/release + `handoff.rs` window record/clear | clean — authorize-subset + caller-VSpace translate + retain-first-unwind + exact-match unmap; A-VIRT-1-5 (no-op success without iommu-program) |
| SMP/interrupt-adjacent — MSI-X arming, notify/wait race, spurious handling | `iommu/intel_ir.rs` (IRTE band + parked vectors + CFI-deny) + `iommu/mod.rs` drain/probe + driver-side irq arm/ack ordering in `virtio-blk-driver` | clean — parked-vector band, requester-id-filtered fault probes, IRQ unmask-before-doorbell in the driver |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-VIRT-1-1 | M | SETUP_QUEUE commits BAR state + armed record before the translation check; `TRANSLATION_LOGGED` makes that check run at most once per boot |
| F-VIRT-1-2 | M | cap-declared MMIO offsets used as phys offsets into the granted BAR with no bound vs `bar_len`; notify BAR selector discarded — NOTIFY write / ISR read-leak / status R/W / revoke+drain probes |
| F-VIRT-1-3 | M | packed `complete()` stamps every secondary with the head's wrap-derived used mark — lap-crossing chains mis-marked |
| F-VIRT-1-4 | m | split `walk_indirect` never `check_metadata`s the table range (packed does) |
| F-VIRT-1-5 | m | `detect_packed_overlaps` insertion sort O(n²) — crafted giant chain spins seconds in kernel |
| F-VIRT-1-6 | m | `SYS_VIRTIO_SET_STATUS` collapses FEATURES_OK round-trip, never re-reads device status |
| F-VIRT-1-7 | m | round-trip "independent verification" reads driver-owned pages; `ROUNDTRIP_LATCHED` spent before verdict validation |
| F-VIRT-1-8 | m | `parse_capabilities` takes cap fields verbatim — `cap_len` ignored, missing multiplier → 0, offsets never checked vs `length`/BAR extent |
| A-VIRT-1-1 | n | packed interval recording silently skipped on full scratch (unreachable via `check_scratch`) |
| A-VIRT-1-2 | n | `partial_advisory_update` never set; `InFlight.writable_capacity` write-only |
| A-VIRT-1-3 | n | packed indirect `id` decoded but not MBZ-enforced (documented) |
| A-VIRT-1-4 | n | `teardown_device` reset failure leaves `active=true` post-revoke; `queue_armed` survives teardown |
| A-VIRT-1-5 | n | `SYS_VIRTIO_DMA_UNMAP` returns 0 silently under `!iommu-program` |
| A-VIRT-1-6 | n | `descriptor_count: u16` wrap past 65535 unreachable (≤32768 bound) |
| A-VIRT-1-7 | n | `bar_base_from_dump` reads high dword at `want_bar+1` (index 5 reads past BAR5) |
| A-VIRT-1-8 | n | blk driver never reads `capacity` — relies on device IOERR |

## F. Context register

- Prior fixes verified in place, not re-reported: F-39-2-A SLPT
  `dma_retention` (`dma_map_and_record` retains frames BEFORE the map
  and unwinds on failure — `syscall/mod.rs:5961`); F-39-2-B
  STORE_CHUNK wrap; F-MEM-1-* (`84352a37` — every stored-root door now
  consults the registry); F-39-6-* IOMMU lifecycle
  (`drain_held_binding` hardened tail); the 39.x device-model-removal
  shape; VIRTIO_DMA_UNMAP window clear via `clear_window_on_unmap`
  exact-match (`syscall/mod.rs:4959` arm).
- Held carries: none. No blocker in this surface is owned outside the
  read scope; F-VIRT-1-1..8 are all actionable inside `kernel/src`.
- Threat posture: the commissioned adversary is the compromised guest /
  ring-3 driver domain AND a hostile device personality — the broker
  grant (`entry.bar_len`) is the device→kernel contract and the audit's
  central escape is that it is recorded but never enforced (F-VIRT-1-2).
- TCG-only evidence; never claim hardware. QEMU/TCG accepts the
  collapsed FEATURES_OK write and the unbounded offsets — the filed
  defects are latent against the spec or against non-QEMU shapes, not
  caught by the current TCG legs.

## G. Gaps

- **No in-tree gpu request path** — area 3's `gpu` leg has no producer;
  `device/` carries `queue_set` only. The blk request construction was
  audited in `crates/virtio-blk-driver` (adjacent glue, outside the
  read-only tree but inside the commissioned surface's "adjacent" reach);
  `vmm_smoke`'s virtio emulation (`vmm_smoke/src/virtio/*`) was sampled
  for the device side but is test-harness, not kernel.
- **MSI-X arming** — no MSI-X vector programming exists in
  `kernel/src/virtio` (INTx/`read_isr_status` polling is the delivery
  model; the IRTE band exists for the claim-facing attach path).
  Spurious-interrupt handling for virtio is therefore N/A in-tree —
  LAPIC spurious handling lives in `arch/x86_64/smp.rs`, outside this
  lane's surface.
- **No `cargo test` on the kernel itself** — gates are the r01a-host
  pin suite + `check-abi-freeze.sh`, per convention.
- **Queue-index/size validation vs device max** — `setup_queue` writes
  driver-supplied `queue_idx`/`queue_size` verbatim (device-enforced
  only); a device advertising N queues gets index N+1 written — QEMU
  clamps, a malicious device can alias. Folded into F-VIRT-1-8's
  "cap fields verbatim" shape rather than filed separately.

## H. Recommendations

1. Gate `SYS_VIRTIO_SETUP_QUEUE`'s BAR programming on a stamped
   `iommu_domain` (precondition, not epilogue); make translation
   verification per-queue/per-device or delete the one-shot latch;
   unwind `queue_armed` + `queue_enable` on failure. (F-VIRT-1-1)
2. Thread `entry.bar_len` into every `checked_mmio_addr` call as a
   hard `offset + span <= bar_len` bound, honor each cap's own `bar`
   index, and validate `offset + length <= bar extent` at registration.
   (F-VIRT-1-2, F-VIRT-1-8)
3. Compute the packed used mark per position (`pos.wrap()`), not once
   from the head. (F-VIRT-1-3)
4. Apply `check_metadata` to the split indirect table range — match the
   packed walker's posture. (F-VIRT-1-4)
5. Share the split side's heapsort (or a mergesort into the same
   scratch) for `detect_packed_overlaps`. (F-VIRT-1-5)
6. Split the SET_STATUS door into the spec's two-step
   FEATURES_OK→echo→DRIVER_OK or route through `core/status.rs`.
   (F-VIRT-1-6)
7. Consume `ROUNDTRIP_LATCHED` after verdict validation; verify against
   driver-unwritable state or re-label the check honestly. (F-VIRT-1-7)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-virt-1.cmd.txt`.
TCG-only evidence; never claim hardware.
