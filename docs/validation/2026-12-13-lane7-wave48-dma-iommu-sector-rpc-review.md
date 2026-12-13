# Lane 7 (Security) — wave48 DMA/IOMMU authority review for virtio-blk sector RPC

Analysis only. No code changed by this document, nothing merged or
pushed by the lane. Written against `orch47/lane7` tip `c46acb7b1`
(wave46 base `b7e0cbf0c`) before the sector-RPC write path exists, so
the implementation is judged against properties fixed in advance.
This is residual **R7** in the wave48 threat model
(`2026-12-13-lane7-wave48-threat-model.md` §5): persistence makes the
virtio-blk driver the holder of a durable asset, and the first
durable write is the moment DMA authority stops being a boot-smoke
concern and becomes a data-integrity boundary.

Architect decision recorded in the threat model: **Option B** — the
virtio-blk driver becomes a sector RPC service, DMA authority stays
in the driver, the VFS server receives only WRITE-send / READ-recv
endpoint locals 3/4 in its dedicated root 2103, requests carry badge
`SECTOR_RPC_BADGE_VFS = 1`, write-back is superblock-last, a dead
driver poisons the sink, and seed failure over a data disk fails
closed. This document reviews what that decision inherits, what the
write path changes, and what must be evidenced before the first
durable write is claimed.

Status discipline: host pins are TESTED, a serial boot is BOOTED for
that tree, a two-boot write/read proof is the persistence claim, and
none of those is a hardware IOMMU claim. QEMU `intel-iommu` evidence
does not transfer to AMD-Vi or to physical hardware.

## 1. Current state, as verified in this tree

### 1.1 The driver today: read-only, one-shot, single page

`crates/virtio-blk-driver/src/main.rs` is a ring-3 process with two
profiles. Default (G3): one verified read of sector 0, kernel
cross-check of the verdict, park. `storage-d1`: read superblock,
mount D1 in-process via `BlockVfsTransport`, enumerate/read/walk,
park. Both are read-only by construction:

- The only block opcode in the tree is `VIRTIO_BLK_T_IN = 0`
  (`shared/src/g3_contract.rs:38`). There is no `write_sector`, no
  flush, no capacity read. The descriptor chain is built once:
  header (device-reads) → data (device-writes, `VRING_DESC_F_WRITE`)
  → status (device-writes), queue size 8, one request outstanding,
  bounded polling (10M spins) with used-element id/length and status
  validation before the data is trusted.
- The DMA window is one 4 KiB page at `G3_DMA_VADDR_BASE =
  0x4002_0000`, linker-pinned (`.g3_dma`), layout asserted at
  compile time against `g3_contract` offsets. Rings, request header,
  512-byte data buffer and status byte all share that single page.
- The driver maps the whole window once with permissions `3`
  (read+write) via `SYS_VIRTIO_DMA_MAP` and requires the returned
  IOVA to equal the vaddr (identity-VA contract). It never unmaps;
  the comment at the verdict path correctly assigns unmap + IOTLB
  flush to the broker-mediated revoke sequence.
- Failure handling is park-forever (`fail_and_park`) with a distinct
  marker per stage. There is no reset, no retry, no service loop.

### 1.2 Broker provisioning and the device capability

Boot provisioning (`kernel/src/virtio/boot_selftest.rs`,
`pci-program` + `iommu-program` only) finds the virtio-blk PCI
function, enables Memory + Bus Mastering in the PCI command register,
parses capabilities, maps the BAR, then provisions through the
broker: manifest-declared device → session → `deliver_mmio` grant
(lifecycle + range + global non-overlap, INV-SYM) → DMA domain
authority → authorized IOMMU domain → attach + Root→Context
programming → handoff-table registration → broker session revoked
(the MMIO grant now lives in the handoff entry).

Authority facts that matter for the RPC future:

- The handoff entry (`kernel/src/virtio/handoff.rs`) holds the
  device model, a `DmaDomainAuthority<16>`, the broker MMIO grant
  extent, BDF, active/handed-off/queue-armed flags, the bound IOMMU
  domain and one recorded DMA window. `VirtioDevice` caps mint
  **exactly once** per device, only from a registered entry.
- `SYS_VIRTIO_BIND` fixes rights by policy to **RW, no GRANT, no
  REVOKE** (wave47 grant-rights sweep). The driver cannot delegate
  or re-mint the device cap. Every virtio syscall gates on READ or
  WRITE as appropriate; status/queue/notify/DMA-map/unmap require
  WRITE.
- The DMA authority range is exactly the one window
  (`authorize_range(G3_DMA_VADDR_BASE, G3_DMA_WINDOW_LEN)`), added
  with **read+write** permissions, `DmaBufferKind::Pinned`. A second,
  manager-bound authority (`<8` ranges) carries the same range for
  the IOMMU gate. `authorize()` requires containment in an approved
  range with sufficient permissions, overflow-checked.
- `SYS_VIRTIO_DMA_MAP` additionally requires page alignment and
  validates that every page of the caller's vspace window translates
  to physically contiguous backing (`validate_dma_window`) before
  programming the domain. The IOVA is the vaddr; translation
  readback (`verify_domain_translation`) enforces IOVA ≠ HPA per
  mapped page, once per boot, at queue setup.
- Revocation (`revoke_device`) is lawful-order: unmap every recorded
  mapping + flush, prove former leaves not-present, deterministic
  fault probe (doorbell the armed queue against the unmapped IOVA,
  require a hardware-recorded FSTS/FRCD fault), reset, and only then
  `active = false`. Absence of fault evidence fails the sequence.

### 1.3 IOMMU layer: real code, narrow proof

`docs/ring0/IOMMU_STATE.md` is stale relative to this tree (it
describes map/unmap as `UnsupportedMapping` stubs). The code today:

- Feature chain: `iommu` → `iommu-smoke` → `iommu-program` →
  `iommu-program-confirm`; `virtio = [pci, iommu]`,
  `pci-program = [pci, virtio, iommu-program]`,
  `storage-d1 = [pci-program]`. The default profile contains no
  iommu-program code paths (`tools/audit_iommu_cfg_split.sh` proves
  the split both ways). Without `iommu-program`,
  `dma_map_and_record` returns `u64::MAX`: DMA mapping fails closed
  rather than silently identity-mapping.
- `map_iova` under `iommu-program` is authority-enforced: state gate
  (Blocked → denied, ReadOnlyProbe → unsupported, only
  GuestCandidate proceeds), bound-authority range+permission check
  **before** any hardware effect, then second-level table
  programming (Intel VT-d or AMD-Vi) + flush, then the in-memory
  mapping record.
- `unmap_iova` requires a bound authority, clears tables, flushes,
  removes the record. `revoke_domain_mappings` unmaps everything,
  flushes, and proves leaves not-present.
- Feature negotiation in `SYS_VIRTIO_SET_STATUS` accepts only
  `VIRTIO_F_VERSION_1` (bit 32, required) and
  `VIRTIO_F_IOMMU_PLATFORM` (bit 33) — notably not `RING_PACKED`,
  and no block-device feature bits are read or negotiated at all.

That is a real broker/IOMMU control surface, but its exercised
envelope is one device, one page, one read, in QEMU. The gaps in §3
are where the envelope, not the design, is thin.

## 2. What the write path and sector RPC change

The write path is not "read, backwards". Each item below is a new
authority or integrity fact the review must see handled explicitly.

1. **Descriptor direction flips for data.** `VIRTIO_BLK_T_OUT = 1`
   requires the data descriptor to be device-**readable**
   (`VRING_DESC_F_WRITE` clear) while header stays device-readable
   and status stays device-writable. A chain that keeps the read
   shape for a write either fails or, worse, lets the device write
   the buffer the driver believes it sent. The chain must be rebuilt
   or re-flagged per direction, and the used-length expectation
   changes (write completion reports status only, not 513 bytes).
2. **Flush becomes a durability primitive.** Superblock-last
   write-back is only meaningful with a barrier: `VIRTIO_BLK_T_FLUSH
   = 4`, gated on negotiating `VIRTIO_BLK_F_FLUSH` (bit 9). If the
   device does not offer flush, or the driver does not negotiate it,
   "flushed" is a hope about a write cache. The RPC `FLUSH` op must
   refuse — not silently succeed — when flush was not negotiated.
   Likewise `VIRTIO_BLK_F_RO` (bit 5) must be read at HELLO time: a
   read-only device must refuse WRITE/FLUSH typed, before any
   descriptor is published.
3. **Capacity becomes a security bound.** Today nothing reads the
   device config space; the driver reads LBAs the D1 parser derived
   from the superblock. An RPC service takes LBAs from another
   process. The driver must read capacity (config offset 0, u64
   sectors) itself, refuse `lba >= capacity` and any count ≠ 1 (per
   the Option B design), and never let the VFS server's arithmetic
   be the bound. A write past capacity that the device wraps or
   truncates is silent corruption of sector 0's neighbours.
4. **The driver becomes a server.** One-shot park-on-error becomes a
   long-lived loop taking requests from a less-trusted peer. New
   surface: request parsing (op, rid, lba, reserved fields), badge
   checking (`SECTOR_RPC_BADGE_VFS = 1`, refuse others), single-
   outstanding discipline, bounded waits both sides, reply
   correlation, and behaviour on malformed/duplicate/late requests.
   The VFS server must hold **no** `VirtioDevice` cap, no DMA
   window mapping, and no endpoint that reaches the driver except
   the badge-1 request path. Data crosses by copy through IPC
   frames, never by a shared DMA buffer the VFS could mutate
   mid-request.
5. **Lifetime becomes the normal case.** Today the mapping lives
   from map to revoke-at-verdict; the RPC driver holds its window
   for the system's life. Driver death, timeout, or poison must have
   a defined device state: queue quiesced or device reset before any
   remap/rebind, no new request accepted against a half-completed
   write, and the sink poisoned (reads may continue from RAM per
   design; writes refuse) until a deliberate restart re-seeds.
6. **The disk becomes an asset (A6).** A compromised driver today
   can read the D1 image and DMA within one page. A compromised
   RPC driver can additionally destroy or forge the durable
   filesystem — but must still not DMA outside its mapped window,
   reach other devices, or mint authority. Driver compromise =
   disk contents is the accepted residual; driver compromise =
   memory is not.

## 3. Gaps in the current envelope the write path must not inherit

These are verified in this tree. None blocks the read-only present;
each becomes load-bearing once writes are durable, so each needs a
fix or an explicit, recorded acceptance before the first write.

- **G-DMA-1: map can succeed without programming hardware.**
  In `IommuManager::map_iova` (`iommu-program`), if neither an
  Intel nor an AMD unit is present, neither backend runs, yet the
  mapping is recorded and `Ok` returned. `attach_and_program_device`
  similarly returns `Ok` when no Intel unit exists (AMD context
  programming is not wired there), and `unmap_iova` mirrors the
  pattern. On such a path the device DMAs to the IOVA as a physical
  address — `0x4002_0000` — wherever that lands. For a read smoke
  this fails loudly; for writes it is silent memory corruption.
  **Must:** mapping/attach refuse when no backend will actually
  translate for this device's BDF, per-backend, not "any unit
  exists". Backend selection must be by the device's routing, not
  by first unit kind found.
- **G-DMA-2: queue setup takes unvalidated IOVAs.**
  `SYS_VIRTIO_SETUP_QUEUE` passes caller-supplied queue index, size
  and desc/avail/used IOVAs straight to MMIO. Nothing checks them
  against the authorized range, the recorded window, alignment, or
  that setup happens once. The IOMMU is the only thing between a
  compromised driver and arbitrary descriptor placement — which is
  exactly why G-DMA-1 must close. **Must:** setup validates queue 0,
  size = contract size, and all three IOVAs inside the recorded
  mapped window with contract offsets (or the RPC driver profile
  pins them kernel-side); re-setup of an armed queue refuses.
- **G-DMA-3: whole-page RW window mixes rings and data.** The one
  mapped page is device-readable and device-writable in full:
  descriptor flags are advisory to a hostile device, so the device
  can rewrite descriptors/avail/used while the driver polls them.
  Completion validation (id, len, status) is the mitigation today.
  For writes, a hostile/buggy device can also scribble the data
  buffer between driver fill and device read. **Must:** either
  split rings/data/status into separately-permissioned mappings
  (rings RW, write-data device-read-only, read-data/status
  device-write-only — needs sub-page or multi-page window redesign),
  or record whole-page RW as an accepted residual with the
  completion-validation and copy-out discipline stated. Do not
  claim descriptor flags as an isolation boundary.
- **G-DMA-4: recording can silently not happen.**
  `dma_map_and_record` maps in hardware, then records the window
  with `let _ = record_window(...)`; `record_window` itself uses
  `get_or_insert`, so a second mapping is never recorded. In
  `map_iova`, the in-memory record push happens **after** hardware
  programming and can fail `CapacityFull`, leaving a live mapping
  the revoke path does not know about. **Must:** record-or-rollback
  — capacity checked before programming, record failure unmaps +
  flushes, and every live mapping is enumerable by revoke. The RPC
  profile maps once, but "once" must be enforced, not assumed:
  a second `DMA_MAP` from the driver refuses.
- **G-DMA-5: unmap is unvalidated and unused.**
  `SYS_VIRTIO_DMA_UNMAP` checks cap + active, then unmaps whatever
  IOVA/len the caller names (under `iommu-program`); it does not
  check the recorded window, authority range, queue quiescence, or
  clear the recorded window. The driver never calls it. **Must:**
  unmap only the recorded window, only after device quiesce/reset,
  clearing the record; or remove the syscall from the RPC profile's
  reachable set. A live queue DMAing into a just-unmapped page is
  the fault-probe scenario — deliberate in revoke, accidental here.
- **G-DMA-6: permission bits are loose.** `SYS_VIRTIO_DMA_MAP`
  decodes `perms_raw & 1` / `& 2` and ignores other bits; zero
  permissions authorize trivially (`contains` of empty is true).
  The authority range is RW even though the read path needs device
  write only to data/status and read only to header/rings.
  **Must:** unknown permission bits refuse; zero-permission map
  refuses; requested permissions are exactly the profile's, and any
  narrowing from G-DMA-3 lands in the authority ranges, not just in
  driver convention.
- **G-DMA-7: bus mastering precedes IOMMU attach.** Provisioning
  sets PCI command `0x7` (Memory + Bus Mastering) before broker
  provisioning and domain attach. A device that DMAs on its own
  initiative in that window is untranslated. QEMU virtio-blk does
  not, which is an observation, not a property. **Must:** attach to
  the blocked/authorized domain before enabling bus mastering, or
  record why the window is safe for this device class. This is the
  standard DMA-remapping bring-up order and hardware will not
  forgive the reverse.
- **G-DMA-8: bind is first-come.** `SYS_VIRTIO_BIND` lets any caller
  holding a WRITE CNode cap mint the device cap for a predictable
  handle (0) into its own cnode; mint-once makes it a race the
  loader must win, and a failed spawn after bind consumes the
  handoff permanently. Today init is the only plausible caller.
  **Must:** bind restricted to the loader/init identity (or a
  one-time bind token), and spawn-failure recovery defined — an RPC
  driver that cannot restart because `handed_off` is latched turns
  driver death into permanent storage loss.

## 4. Review criteria for the sector-RPC implementation

The implementation diff is reviewed against this section. Every
**must** needs evidence in the diff or its pins; "the driver is
trusted" is not evidence.

### 4.1 Authority shape

- [ ] VFS server holds no `VirtioDevice` cap, no DMA mapping, no
      MMIO/IoPort/IRQ authority for the device. Its only new caps
      are sector-RPC send (WRITE, badge 1) / reply-recv (READ)
      locals in root 2103. Driver holds the device cap RW, no
      GRANT, exactly as today.
- [ ] Request identity comes from the cap badge, never from a
      message field. Non-badge-1 senders refuse without device
      activity. Reply path cannot be used by the VFS to impersonate
      the driver to a third party (send-only inheritance residual
      from wave47 stated, not widened).
- [ ] No new minter: sector RPC introduces no cap minting in driver
      or VFS. Any slot additions are in the cspace canon gate.
- [ ] DMA window, authority ranges and permissions are stated as a
      table in the diff: what is mapped, IOVA, len, device
      read/write, and why each is needed. Growth beyond one page
      reopens G-DMA-3 explicitly.

### 4.2 Request validation (driver side, before any descriptor)

- [ ] Ops are exactly HELLO/READ/WRITE/FLUSH (or the designed set);
      unknown op, nonzero reserved, count ≠ 1, rid reuse while
      outstanding, and oversized frames refuse typed, with zero
      device activity and zero mutation.
- [ ] `lba < capacity` checked in the driver against capacity the
      driver read from config space; capacity 0 or unreadable config
      refuses HELLO (no service), never defaults to a guessed size.
- [ ] WRITE data is copied into the DMA buffer by the driver after
      validation; the VFS cannot mutate it afterwards. READ data is
      copied out only after completion validation (used id/len,
      status OK) — partial/error completions return no bytes.
- [ ] FLUSH refuses if `VIRTIO_BLK_F_FLUSH` was not negotiated;
      WRITE/FLUSH refuse if `VIRTIO_BLK_F_RO` was offered. Feature
      negotiation diff shows exactly which block feature bits are
      accepted and why; `IOMMU_PLATFORM` handling unchanged.
- [ ] Descriptor flags per direction are pinned by test: write data
      descriptor has `VRING_DESC_F_WRITE` clear, read data and
      status have it set, header never does. Used-length expectation
      differs per op and is checked per op.

### 4.3 Completion, timeout, poison

- [ ] Single outstanding request enforced in the driver, not just
      by VFS discipline. A second request while one is in flight
      refuses or queues boundedly — never overwrites the chain.
- [ ] Timeout is bounded and terminal for the sink: on timeout the
      driver does not accept the next request against unknown device
      state; poison/reset sequence is stated, and a late completion
      after timeout cannot be mistaken for the next request's reply
      (rid/epoch discipline).
- [ ] Device status errors (IOERR/UNSUPP) map to typed RPC refusals;
      UNSUPP on WRITE/FLUSH is a profile failure, not a retry loop.
- [ ] Driver death / poison: VFS writes refuse, reads-from-RAM
      behaviour matches the design, seed-failed vs driver-absent
      distinction preserved (never silent empty-writable over a
      data disk).

### 4.4 IOMMU and lifecycle

- [ ] G-DMA-1 closed or the profile refuses to start writes when
      translation is not actually programmed for this BDF/backend.
      AMD-Vi either programs device context or the profile is
      Intel-only and says so in the marker/log line.
- [ ] G-DMA-2/4/5/6 dispositions implemented or explicitly accepted
      with rationale in the diff; queue re-setup and second DMA map
      refuse; unmap only via revoke order.
- [ ] Revoke/restart order preserved: quiesce/reset device → unmap
      + flush → prove leaves not-present → observable revoked.
      Restart re-seeds from disk; it never resumes a half-written
      write-back as if committed.
- [ ] Bus-mastering order (G-DMA-7) and bind race (G-DMA-8)
      dispositioned before the profile is called production-shaped.

### 4.5 Negative tests required

Host pins or fixtures, each asserting refusal **and** no device
activity / no mutation where applicable:

1. WRITE with `lba == capacity`, `lba = u64::MAX`, count 0 and 2.
2. Unknown op, nonzero reserved, bad badge, rid replay, second
   outstanding request.
3. WRITE on RO device; FLUSH without negotiated flush feature.
4. Descriptor flag matrix per op (read/write/flush).
5. Completion with wrong used id, short/long used len, nonzero
   status, timeout then late completion.
6. DMA map outside authority range, excess permissions, unknown
   permission bits, zero permissions, second map, unmap of
   unrecorded range, queue setup with IOVAs outside the window.
7. Map/attach with no translating backend (G-DMA-1) refuses.
8. Seed over corrupt superblock and over capacity-0 device fails
   closed; driver absent keeps mock fallback distinct.

### 4.6 Evidence for the persistence claim

- Two-boot proof on a kept image: write in boot 1, kill after reply,
  byte-exact read in boot 2, host-side independent image parse,
  negative control on the pinned fixture image. Anchored markers
  only (Lane 9 discipline); timeout exit is not a pass.
- Serial log shows the profile actually used: backend
  (Intel VT-d / AMD-Vi / none-refused), capacity, flush negotiated
  or refused, `persistence=...` line distinguishing mock, seeded,
  and seed-failed.
- Gates: check-all, r01a full, vfs-proto, shared, bare-metal
  init/kernel/driver rebuilds, cspace-slots canon. ESP/D1 pin drift
  deliberate and re-pinned from a canonical build, never by editing
  the pin to match.
- Claim wording matches evidence: host fault-injection is TESTED,
  two-boot QEMU proof is BOOTED+persistent for that profile, neither
  is a hardware DMA-isolation claim. AMD-Vi and physical hardware
  remain separate campaigns (HW-01).

## 5. Architect decisions (recorded 2026-12-13)

1. **G-DMA-3 — split by permission preferred.** Split the DMA
   window by permission (multi-page, authority ranges per region)
   is the preferred design. Whole-page RW is not the preferred
   first-slice shape; if implementation constraints force it
   temporarily, that requires an explicit recorded residual and the
   split scheduled before any second device or queue.
2. **Refuse durable writes without programmed IOMMU hardware.**
   A durable write must be refused when IOMMU hardware has not
   actually been programmed for that device, judged per-BDF and
   per-backend. Recorded/in-memory state alone is not sufficient:
   Intel VT-d, AMD-Vi, or any other backend must either program
   the device context/translation for the specific BDF or refuse
   the durable write. A refused write is recoverable; an
   untranslated write is not.
3. **Driver restart — poison until reboot for slice 1.** Driver
   death poisons storage until reboot in the first slice, stated
   in the log line. Rebind-after-death (G-DMA-8) is not in slice 1;
   restart is its own authority review.
4. **Flush absent = refuse persistence.** If flush is absent —
   not offered by the device or not negotiated — persistence is
   refused; the RPC `FLUSH` op and any durability claim must fail
   closed rather than silently succeed. Where flush is present,
   the two-boot proof must still state what "durable" was actually
   demonstrated against (kept image file, kill method, host fsync
   behaviour), because QEMU flush over a host file bounds the
   claim.

## 6. Non-claims

Nothing in this document is implemented or observed runtime
behaviour. The current driver is read-only and one-shot; no sector
RPC, write, flush, or persistence exists in this tree. DMA isolation
is broker/IOMMU-shaped and QEMU-exercised for one read; it is not
hardware-proven, not AMD-Vi-proven, and — per G-DMA-1 — not yet
proven to refuse when translation is absent. The first durable
write should not land until §4.1–4.3 and G-DMA-1 are evidenced.
