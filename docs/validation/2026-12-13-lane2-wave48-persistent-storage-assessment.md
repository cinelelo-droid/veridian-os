# Lane 2 wave48 prep — path from mock/tmpfs VFS to persistent storage

Design/analysis only. No production code changed. Base: `orch47/lane2`
at `74c47db1b` (wave47 freeze, vfs-core 1439/1439 host tests).
Status vocabulary: everything below is host-TESTED or code-proven
unless stated; nothing here claims a guest boot observed in this lane.

## Executive summary

The tree is much closer to persistence than "mock only" suggests, and
the remaining gap is concentrated in one seam: **the sector image
never leaves RAM**.

Three of the four legs already exist and are tested:

1. A writable D1 filesystem core (`D1BlockDriver`) that seeds an
   in-memory filesystem from a sector image and flushes every accepted
   mutation back into that image, with rollback on flush refusal.
2. A ring-3 virtio-blk driver that really reads sectors from a QEMU
   raw disk through the kernel broker/IOMMU path and mounts the D1
   image read-only in-process.
3. A deterministic, pinned 8 MiB D1 disk image builder and a QEMU
   runner that attaches it as `virtio-blk-pci`.

What does not exist:

- Any device **write** path (`VIRTIO_BLK_T_OUT` is not even defined).
- Any connection between the guest VFS server (which registers the
  plain mock driver) and the virtio-blk driver task (which one-shot
  reads, walks, and parks).
- Any shell verb that mutates a file, so even a wired stack would
  have no user-visible writer yet.
- Crash consistency: no journal, checksum, generation counter, or
  fsync/flush opcode anywhere in the stack.

The smallest end-to-end slice is therefore not a new filesystem. It
is: give the existing driver a `write_sector`, turn it into a sector
service the VFS server can call (or co-locate the D1 driver in the
server task with device caps), stop the runner regenerating the
image, add one shell write verb, and prove write → reboot → read on
the same image file. Section 4 sequences that slice; section 5 lists
what a "real" filesystem still needs after it.

## 1. What exists today

### 1.1 The filesystem the guest actually serves: in-memory mock

- `crates/veridian-vfs-core/src/fs_mock.rs` — `InMemoryMockFs`,
  `no_std`, no heap: 16 nodes, 8 data slots, 4096 B max file size,
  64 B names, 8 entries/dir (`VFS_MOCK_*` constants, fs_mock.rs:30-80).
  Full semantics: create/truncate/append, rename, unlink-while-open,
  permissions; wave47 pinned the serve-queue behaviour exhaustively
  (1439 tests in the crate).
- `init/src/main.rs` `boot_vfs_server` (main.rs:2405-2430) constructs
  `VfsServer`, registers **`MockFsDriver::new()`** (plain, no block
  backing), mounts at `/`, spawns the server task under its dedicated
  cspace root (wave46 F1), grants the shell endpoint/reply caps.
  The served filesystem starts **empty** every boot and forgets
  everything at reboot. Shell verbs are `help/echo/mem/ps/cap/ls/cat`
  (main.rs:5731-6035) — read-only surface; no write/create verb.

### 1.2 The writable D1 core: seed/flush over an in-memory sector image

- `crates/veridian-vfs-core/src/block_transport.rs`:
  - `BlockVfsTransport<F>` (block_transport.rs:55-70) — read-only
    `VfsTransport` over a caller-supplied sector reader
    `FnMut(u64, &mut [u8; 512])`. Validates the superblock at
    construction (`parse_d1_superblock`, :85-160: magic `VRD1FS\0\0`,
    ≤6 entries, ASCII names without `/`, no duplicate names, no
    overlapping extents, LBA 0 rejected, unused tail must be zero).
  - `D1BlockDriver` (:775-980) — owns `D1SectorImage =
    Vec<[u8; 512]>`. `seed()` populates an `InMemoryMockFs` from the
    image (mode 0644, system principal; D1 stores no owner/mode).
    `flush()` rewrites root regular files back into the image:
    validates the whole filesystem first (subdirectory, 7th file, or
    unrepresentable name → `Unsupported` **before any sector is
    touched**), lays data sectors out contiguously from LBA 1 in
    directory order, rewrites the superblock last, resizes/truncates
    the vector to the laid-out length.
- `crates/veridian-vfs-core/src/server.rs`:
  - `VfsServer::register_block_driver(driver_id, image)`
    (server.rs:4105-4150) — constructs `D1BlockDriver`, registers a
    `MockFsDriver`, seeds its filesystem, attaches the backing to
    the driver; rolls registration back on seed failure.
  - Write-through: every successful mutating driver operation calls
    `flush_or_rollback` (server.rs:517-560) — snapshot before
    mutation, restore filesystem + handle table on flush failure, so
    the filesystem view never diverges from the sector view and no
    refused bytes persist via a later collateral flush.
  - `unregister_block_driver` returns the sector image
    (`into_sectors`), i.e. the reopen handle exists at API level.
- Host evidence: the composition is pinned by tests in
  `block_transport.rs` (from :3785) and
  `kernel/tests/r01a-host/src/lane8_wave12_pins.rs`, including
  seed→mutate→flush→reopen roundtrips. **But no guest code calls
  `register_block_driver`** — grep shows callers only in tests. The
  image it flushes to is a heap `Vec`, so "sector-backed before the
  operation returns" currently means RAM-backed.

D1 format limits inherited by this design: ≤6 flat regular files,
names ≤64 B ASCII without `/`, file size ≤4096 B (the coherent
wire/memory cap; fs_mock.rs:41-65), no directories, no owner/mode/
timestamps, no free-space management (flush re-lays-out everything).

### 1.3 The device driver: real reads, one-shot, read-only

- `crates/virtio-blk-driver/src/main.rs` (624 lines) — ring-3,
  `no_std/no_main`, single queue, split virtqueue in a fixed 4 KiB
  DMA window (`shared/src/g3_contract.rs`: descriptors, avail/used
  rings, 16 B request header, one 512 B data buffer, status byte;
  layout const-asserted against `agent.ld`).
- Negotiation and DMA go through kernel broker syscalls
  (`virtio_set_status/get_status/dma_map/setup_queue/notify/read_isr`
  via `libveridian`); the kernel side is
  `kernel/src/virtio/{transport,handoff,boot_selftest}.rs` plus the
  syscall arms in `kernel/src/syscall/mod.rs` (from :4596). The
  driver holds a VirtioDevice capability in its dedicated cspace
  (spawned by `init/src/loader.rs:79` `spawn_virtio_driver`, only
  when the ELF is present in the initramfs, main.rs:2994-3007).
- `read_sector` (main.rs:246-300 approx.) is the only I/O operation:
  request type `VIRTIO_BLK_T_IN = 0` (`shared/src/g3_contract.rs:38`
  is the **only** block opcode constant in the tree), descriptor
  chain header → data (`VRING_DESC_F_WRITE`, device writes) → status,
  poll used ring with timeout, validate used geometry and status.
- Two profiles:
  - default: deterministic G3 round-trip — read sector 0, verify the
    `VERIDIAN-G3-DMA:` pattern, report verdict to kernel, park.
  - `storage-d1` feature: read superblock, build `BlockVfsTransport`
    over `read_sector`, mount via `VfsClient` in-process, readdir,
    open/read `hello.txt` byte-exact, run `d1_walk`
    (`crates/veridian-vfs-core/src/walk.rs`), print markers, park.
    This is a boot self-test, not a service: after the walk it loops
    on `yield_now()` forever and serves nobody.
- No capacity discovery: nothing reads the virtio-blk config space
  capacity field; the driver trusts the image layout. No interrupt
  path (polling only), one request in flight, one sector per request.

### 1.4 Image and runner

- `tools/build_d1_disk.py` — deterministic 8 MiB raw image, 512 B
  sectors, superblock + 3 files (`hello.txt`, `about.txt`,
  `multisector.bin` 795 B). `tools/build-image.sh` double-builds and
  asserts byte-identical; digest pinned in `tools/image-sha256.pin`
  (`e4af856c…`, verified 2026-12-09; wave47 Lane 9 re-verified the
  pin on this host and added `--check-pin`).
- `tools/run-phase4-virtio.sh --storage-d1` builds kernel with
  `storage-d1` feature, driver with `storage-d1`, stages the driver
  ELF into the initramfs, **regenerates the D1 image**
  (`python3 tools/build_d1_disk.py "$blk_disk"`, run-phase4-virtio.sh
  blk section) and attaches it `-drive file=…,format=raw -device
  virtio-blk-pci,…`. Regeneration every run is correct for a
  deterministic read test and fatal for a persistence test: any
  guest-written bytes are overwritten before the next boot.
- Format decision record: `docs/ring0/decisions/ADR-0006-D1-FIXED-LAYOUT-BLOCK-FS.md`
  — explicitly read-only, explicitly **not a frozen on-disk ABI**,
  "a real filesystem (e.g. ext2 read-only) is out of D1 scope and
  would need its own ADR". That non-freeze is what makes evolving
  D1 (or replacing it) cheap now.

### 1.5 What the VFS protocol already supports

Opcodes 1-18 (`crates/veridian-vfs-core/src/ipc.rs`) cover
open/read/write/seek/stat/close/create/mkdir/unlink/rename/rmdir/
readdir plus handle claim/move delegation. There is **no sync/fsync
opcode** and no flush/barrier semantics in the protocol; durability
today is "flush to RAM image on every mutation", which is exactly
the write-through policy a device-backed version would inherit.

## 2. The gap, precisely

| # | Missing piece | Evidence |
|---|---|---|
| G1 | Device write | No `VIRTIO_BLK_T_OUT`/`FLUSH` constant; driver has `read_sector` only; data descriptor is device-writes |
| G2 | Sector service seam | Driver is one-shot + park; no IPC endpoint, no request loop; VFS server task has no cap to the driver or device (its cspace holds exactly recv/send locals 1/2, `init/src/vfs_boot.rs`) |
| G3 | Guest registration | `boot_vfs_server` registers plain `MockFsDriver`; `register_block_driver` has no guest caller; nobody reads the image into a `D1SectorImage` at boot |
| G4 | Image lifetime | Runner regenerates the D1 image every run; no "keep disk" mode, no separate writable data disk distinct from the pinned fixture |
| G5 | User writer | Shell has no write/create verb; wire Write path exists host-side (trailer framing) but guest shell never sends it |
| G6 | Crash consistency | Flush rewrites data sectors then superblock in a `Vec`; on a real device that order is necessary but not sufficient — no checksum/generation/journal, torn superblock write is undetectable beyond magic/count validation, no device flush/barrier |
| G7 | Capacity/geometry | No config-space capacity read; flush truncates the image vector to laid-out length, which on a fixed-size device must become "zero/ignore the tail", and seed must bound extents by real capacity |
| G8 | Scale limits | 6 files / 4 KiB / flat / no metadata — fine for a persistence proof, not a general filesystem (mock caps: 16 nodes, 8 data slots) |

## 3. Design options for the seam (G2/G3)

**Option A — co-locate device in the VFS server task.**
Give the server task the VirtioDevice cap (new local slot 3 in its
dedicated root) and link the sector read/write code into init; at
`ConstructServer`, read the whole image (8 MiB = 16384 sectors, one
polling read each — slow but bounded; or read superblock + extents
only, ≤ 1 + 6×8 = 49 sectors at current caps), call
`register_block_driver`, and on each flush write back changed
sectors. Flush currently rewrites the whole image layout; the
write-back can diff old vs new `D1SectorImage` and issue
`write_sector` only for changed LBAs, superblock last.
Pros: no new IPC protocol, single writer by construction, reuses
seed/flush/rollback verbatim. Cons: VFS server task gains DMA/device
authority (least-privilege regression vs wave46/47 direction — the
server was just given a minimal dedicated root); init link grows;
device probing/negotiation code moves into init.

**Option B — sector service task (driver stays separate).**
Turn `virtio-blk-driver` into a long-lived service: endpoint with a
tiny sector RPC (read LBA → 512 B, write LBA + 512 B → status,
flush → status), cap granted to the VFS server task as local slot 3.
Server-side, `D1BlockDriver` gains a write-back callback (or a
`SectorSink` trait) invoked from `flush` with the changed-sector
list; seed reads through the same RPC at registration.
Pros: device authority stays in the driver task (matches ADR-0005
least-privilege and the existing broker design); driver becomes the
future home of queue depth/interrupts. Cons: new IPC protocol +
framing for 512 B payloads (wire trailer machinery exists host-side
but guest data leg is young), boot ordering (driver must be ready
before `ConstructServer` or registration must defer/fallback),
another failure domain in the flush path (RPC refusal must map to
flush failure → rollback, which the server already handles).

**Option C — driver owns the filesystem (status quo shape, writable).**
Keep VFS in-process in the driver task as the `storage-d1` profile
does today, add writes there, and let the shell talk to the driver
task instead of the init VFS server. Pros: least new plumbing for a
demo. Cons: splits the filesystem authority away from the VFS server
the shell already grants to; two VFS stacks to keep coherent;
rejected except as a throwaway spike.

Recommendation: **Option B** for anything beyond the first proof,
**Option A** only if the first slice must land in one wave — with
the explicit note that A's device cap in the server root is a
deliberate, recorded exception to be undone by B. The deciding
factor is the project's own trajectory: waves 46-47 spent effort
removing inherited authority (F1 VFS root, AI/KB/LLM roots, grant
reductions); putting DMA device authority into the filesystem server
walks that back.

## 4. Smallest end-to-end slice: file persisted across reboot

Goal statement: boot with a kept D1 image, create/write a file from
the shell, reboot on the same image file, `cat` it back byte-exact.
Each step is independently landable and testable.

1. **Driver write primitive (host + guest).** Add
   `VIRTIO_BLK_T_OUT = 1` (and `VIRTIO_BLK_T_FLUSH = 4` if the
   feature bit is negotiated; check broker feature mirroring first)
   to `shared/src/g3_contract.rs`; `write_sector` in the driver
   mirroring `read_sector` with the data descriptor flags flipped
   (device reads). Host-pin descriptor geometry; guest self-test:
   write a scratch LBA beyond the D1 extents, read back, compare,
   restore. Risk: broker/IOMMU policy may implicitly assume reads —
   verify DMA window permissions are R|W (ADR-0006 says they are).
2. **Runner keep-disk mode.** `--storage-d1` gains
   `--keep-disk` (or a separate `--data-disk PATH`): build the image
   only if absent; never regenerate an existing kept image; the
   pinned fixture path stays deterministic for read tests. This is
   the step that makes "across reboot" observable at all.
3. **Sector seam.** Implement Option B RPC (read/write/flush sector)
   or Option A co-location, per the decision above. Boot order:
   driver ready → server `ConstructServer` seeds from device →
   grant → shell. Any failure keeps today's fail-closed fallback
   (mock filesystem, conditional notice) — persistence must never
   fake success; a failed seed should mount read-only or fall back
   loudly, not silently serve an empty writable root over a disk
   that has data.
4. **Write-back on flush.** Diff-based changed-sector write-back,
   data sectors first, superblock sector last, then device flush if
   available. Flush failure → existing rollback. Bound the image to
   device capacity (read config space or pass capacity from the
   runner contract); stop truncating below the device size — tail
   sectors beyond the layout are ignored by the parser already
   (unused-tail-zero rule applies inside sector 0 only).
5. **Shell writer.** One verb, smallest form: `write <path> <text>`
   (create/truncate + write + close through the existing wire Write
   trailer path). This also exercises the guest data leg end-to-end,
   which wave39-47 left as the known next step.
6. **Persistence proof.** Scripted two-boot test on a kept image:
   boot 1 writes `/note.txt`, clean shutdown or kill; boot 2 `cat
   /note.txt` byte-exact; host-side, parse the image with the D1
   rules (or `BlockVfsTransport` in a host test) to confirm the
   on-disk state independently of guest claims. Marker lines must
   follow the anchored-evidence discipline from wave47 Lane 9.

Explicitly out of the slice: directories on disk, >6 files, >4 KiB
files, metadata, journaling, multi-writer, performance.

## 5. Beyond the slice: gaps to a real filesystem

- **Format evolution.** D1 is not a frozen ABI (ADR-0006), so the
  cheap path is a D2 format: superblock with version, generation,
  checksum; inode table instead of flat entries; block bitmap/
  allocator; directory entries as data. Each step needs its own ADR
  per ADR-0006's consequence note. Alternative: ext2 read-only then
  read-write — large, and its metadata model (uid/gid/mode/times)
  exceeds what the VFS protocol currently carries.
- **Crash consistency.** Minimum viable: generation counter +
  superblock checksum + write data before metadata + device flush
  barrier; then copy-on-write metadata or a small journal. Today's
  flush-rewrite-everything layout is actually friendly to a
  shadow-superblock scheme (two superblock sectors, pick the valid
  newer generation) because the whole directory fits in one sector.
- **Durability semantics in protocol.** Add a sync opcode (or define
  close/write return as durable — current write-through already
  implies it) before applications depend on either reading.
- **Scale.** Mock caps (16 nodes, 8 data slots, 4 KiB files, 8
  dir entries) and wire caps (4096 B data plane) lift together or
  not at all; heap-backed node/data tables replace fixed arrays;
  the 198440 B server table footprint grows accordingly.
- **Driver maturity.** Queue depth >1, interrupt completion instead
  of polling, multi-sector requests, capacity/feature negotiation
  (flush, discard), error recovery/reset, second device. The DMA
  window is one page with one 512 B buffer — a real block layer
  needs a bounce-buffer pool or scatter-gather contract revision in
  `g3_contract.rs` (kernel broker + linker script move together).
- **Security.** A writable disk is a new authority: who may mount
  writable, badge/principal on the sector RPC, DMA window bounds
  under IOMMU (existing), image validation on seed (existing parser
  is strict — keep it that way), and the Option A/B least-privilege
  decision above. A corrupted/hostile image must fail seed closed,
  never partially populate (today seed stops at the first bad entry
  and registration rolls back — pin that behaviour for the device
  path too).
- **Metadata.** Owner/mode are synthesized 0644/system on seed and
  lost on flush; timestamps do not exist. Any multi-principal use
  needs format + protocol changes together.

## 6. Risks

- **Silent data loss by regeneration** (G4) — mitigated by step 2;
  until then, no persistence claim is testable.
- **Torn writes** — power loss mid-flush can leave data sectors new
  and superblock old (safe: old directory, possibly stale contents)
  or superblock torn (unsafe: unparseable). Superblock-last ordering
  plus parser strictness bounds the damage; generation+checksum is
  the real fix.
- **Boot-order deadlock** — server construction waiting on a driver
  that waits on init; keep the fail-closed fallback and a bounded
  wait.
- **Authority creep** — Option A shortcut becoming permanent.
- **Fixture drift** — kept images diverge from the pinned digest;
  keep pinned-fixture tests and persistence tests on separate image
  paths so neither invalidates the other.
- **Performance surprise** — 49-sector seed and per-mutation flush
  over polling single-sector RPCs is fine at D1 scale and must not
  be extrapolated.

## 7. Suggested wave48 lane split

- Lane 2 (VFS): `SectorSink`/write-back seam in `block_transport.rs`
  + diff-based changed-sector computation, host tests incl. torn-
  flush simulation (fail the Nth sector write, assert rollback and
  parseable image).
- Lane 6 (boot/QEMU): runner keep-disk mode + two-boot persistence
  harness with anchored markers.
- Lane 4/5 (Linux/bridge): not on this path; virtio-blk write
  primitive could sit with Lane 6 or a driver lane — it is guest
  device code, not Linux-domain code.
- Lane 1 (shell): `write` verb + guest wire data leg.
- Lane 7/8 (security/verify): sector RPC authority review; verify
  seed-failure rollback and image-parser strictness on the device
  path.
- Lane 9 (CI): persistence fixture (kept image, two boots) in
  check-all as INCOMPLETE until the guest path lands, then PASS.

Decision needed from the architect before implementation: Option A
vs B (section 3), and whether D2 format work (generation/checksum)
rides along with the first slice or follows it.
**Decided 2026-12-13: Option B, D2 follows. See section 8.**

## 8. Option B detailed design (architect decision, 2026-12-13)

**Decision recorded:** Option B — the virtio-blk driver becomes a
sector RPC service; DMA/device authority stays in the driver task.
D2 (generation/checksum) follows after the first slice, not with it;
the slice ships with D1 ordering rules (data before superblock,
superblock last) and parser-strict seed as its only crash story,
explicitly labelled as such.

### 8.1 Topology and capabilities

Three tasks, two new endpoints, no new authority in the VFS server
beyond a send cap and a receive cap:

```
shell ──(existing VFS door, locals 12/13)──▶ VFS server task
VFS server ──(sector RPC request, local 3)──▶ virtio-blk driver task
VFS server ◀─(sector RPC reply,   local 4)── virtio-blk driver task
virtio-blk driver ──(VirtioDevice cap, broker/IOMMU)──▶ device
```

- Init root slots: next free block after the VFS block
  (2100 TCB / 2101 request / 2102 reply / 2103 server root) —
  **2104 = sector request endpoint parent, 2105 = sector reply
  endpoint parent**, single-sourced in `init/src/vfs_boot.rs`
  beside the existing constants, same next-free justification.
  Parents stay in the init root as mint sources, exactly as
  2101/2102 do today.
- VFS server locals (dedicated root 2103, radix 6): local 1 recv
  READ and local 2 send WRITE unchanged; **local 3 =
  `VFS_SERVER_SECTOR_SEND_SLOT`** (WRITE-only mint of 2104),
  **local 4 = `VFS_SERVER_SECTOR_RECV_SLOT`** (READ-only mint of
  2105). The server root still holds no device, DMA, TCB, or
  untyped cap — the least-privilege property wave46 F1 bought is
  preserved; the server can ask for sectors, nothing more.
- Driver locals: the driver cspace is the loader agent canon
  (radix 12, `CHILD_CSPACE_*` in `libveridian/src/types.rs`;
  device at 320, registry at 1, self endpoint at 3). Add
  **`CHILD_CSPACE_SECTOR_RECV_SLOT`** (READ-only mint of 2104) and
  **`CHILD_CSPACE_SECTOR_SEND_SLOT`** (WRITE-only mint of 2105) at
  the next free canon slots, checked by
  `tools/check-cspace-slots.sh`. The driver gains no cap it did
  not have except the two endpoint halves; it cannot reach the
  shell, the VFS door, or any TCB.
- Rights: WRITE-only / READ-only mints, **no GRANT anywhere** in
  the seam (wave47 Lane 7 grant discipline). Neither side can
  re-mint or delegate the channel.
- Badges: request mint badge = **`SECTOR_RPC_BADGE_VFS = 1`**
  (nonzero, so the driver can distinguish the VFS server from a
  badge-0 forgery and from future clients, which get distinct
  badges); reply mint badge 0 (only the driver sends on it; the
  server accepts replies only while a request is outstanding —
  see 8.3). This deliberately does **not** copy the shell grant's
  badge 0: the sector service is a device authority boundary and
  the driver must be able to refuse other senders by badge, not
  by trust. Driver refuses (typed `BadBadge`, no device touch)
  any request whose badge is not a known client badge.
- Single client, single outstanding request in the slice. The
  driver serves one RPC at a time, in arrival order; the server
  issues sector RPCs only from its serve loop / construction,
  never concurrently with itself. Multi-client arbitration is a
  D2-era question.

### 8.2 RPC protocol

IPC messages carry a label + 8 words (`IPC_MAX_DATA_WORDS = 8`,
`shared/src/syscall_abi.rs:251`). A 512 B sector is 64 words =
8 data frames. The protocol mirrors the existing VFS wire door
(header frame, then data frames, drain discipline) rather than
inventing a shared-memory channel: no frame cap crosses, no
mapping lifetime to manage, and the framing failure modes are the
ones wave47 already pinned on the VFS door.

Labels (new namespace, single-sourced in `shared/src/g3_contract.rs`
beside the block opcodes, or a new `sector_rpc` module in
`shared/` if the contract file should stay device-only — decide at
implementation; constants, not literals, either way):

| Label | Direction | Meaning |
|---|---|---|
| `SECTOR_RPC_HELLO` | server → driver | readiness/capacity probe |
| `SECTOR_RPC_READ` | server → driver | read one sector |
| `SECTOR_RPC_WRITE` | server → driver | write one sector (header + 8 data frames) |
| `SECTOR_RPC_FLUSH` | server → driver | device flush/barrier |
| `SECTOR_RPC_REPLY` | driver → server | reply header (+ 8 data frames for READ) |

Request header frame (8 words, all frames exactly 8 words like
the VFS door; a short frame is a protocol refusal, drained):

- word0: magic/version `SECTOR_RPC_MAGIC` (version in low byte;
  unknown version → `BadVersion`, no device touch)
- word1: request id (server-chosen, monotonic per boot, nonzero;
  echoed in reply; server accepts only the outstanding id)
- word2: op (HELLO/READ/WRITE/FLUSH; must match the label —
  label/op mismatch → `BadOp`)
- word3: LBA (READ/WRITE; ignored-zero for HELLO/FLUSH, nonzero
  there → `BadOp`, strict like the VFS wire)
- word4: sector count — **must be 1** in the slice (multi-sector
  is a later extension; count ≠ 1 → `BadCount`)
- words5-7: reserved, must be zero (nonzero → `BadReserved`,
  the wave47 reserved-field discipline)

WRITE data frames: 8 frames × 8 words, little-endian word order,
sector bytes verbatim. The driver reassembles into its DMA
buffer only after the header validates (badge, version, op, LBA
bounds, count); a data-frame shortfall/timeout aborts the RPC
with **no device write issued** — partial sectors never reach
the device.

Reply header frame:

- word0: magic/version echo
- word1: request id echo
- word2: status (0 = ok; typed refusals: `BadBadge`,
  `BadVersion`, `BadOp`, `BadCount`, `BadReserved`, `LbaOutOfRange`,
  `DeviceError`, `NotReady`, `Unsupported`)
- word3: capacity in sectors (HELLO reply; also present on every
  reply so the server can re-bound without a second probe)
- word4: flags (bit0 = flush supported/negotiated, bit1 =
  write supported; others reserved-zero)
- words5-7: reserved zero

READ reply data frames follow the header only on status ok:
8 frames × 8 words. On any refusal, no data frames follow and
the server must not wait for them (status in header decides,
same rule as the VFS trailer).

Bounds enforced driver-side, before device touch:

- `LBA < capacity` (capacity from virtio-blk config space, read
  at driver init — closing G7; if capacity read fails, driver
  reports `NotReady` forever rather than guessing).
- One sector per RPC; LBA+count overflow impossible by count=1.
- The driver never writes LBA ranges it was not asked for; there
  is no "write image" op — the server diffs and asks per sector
  (8.4), so a compromised server can corrupt the filesystem
  image (it owns the format) but cannot reach other devices,
  other memory, or LBAs beyond the disk. That is the intended
  authority shape: format authority in the server, device
  authority in the driver.

Timeouts: server waits on reply with the same bounded-wait
discipline as the shell door; expiry is a flush/seed failure
(8.5), never a retry-with-different-data. Driver polling timeout
on the device maps to `DeviceError`. No unbounded waits on
either side (wave47 shell-bound precedent).

### 8.3 Server-side seam (`SectorSink`)

In `crates/veridian-vfs-core/src/block_transport.rs`:

- New trait `SectorSink` (host-testable, `no_std`):
  `read_sector(lba, &mut [u8;512]) -> VfsResult<()>`,
  `write_sector(lba, &[u8;512]) -> VfsResult<()>`,
  `flush() -> VfsResult<()>`, `capacity_sectors() -> u64`.
  Guest implementation in init wraps the RPC; host tests use a
  `Vec`-backed sink with fault injection (fail Nth write, fail
  flush, short capacity).
- `D1BlockDriver` keeps owning the in-RAM `D1SectorImage` as the
  **committed** image. `flush()` gains a sink parameter (or the
  driver holds an optional sink): compute the new layout into a
  candidate image (existing validation first — unrepresentable
  filesystem refuses before any RPC), diff candidate vs
  committed, write back changed sectors (8.4), and only on full
  success replace committed := candidate. On any sink failure,
  committed is unchanged and `flush` returns the error into the
  existing `flush_or_rollback` (server.rs:541), which restores
  the filesystem snapshot — the three views (fs, committed
  image, device) can diverge only in the device, and only in
  the bounded ways 8.5 enumerates.
- Seed path: `register_block_driver` variant taking a sink:
  HELLO for capacity, read sector 0, parse superblock (existing
  strict parser), read only the extents the superblock names
  (≤49 sectors at D1 caps — never the whole 8 MiB), build the
  committed image, seed the mock fs. Any failure → registration
  rollback (existing behaviour) and boot fallback (8.6). Extents
  beyond capacity → seed refusal, not truncation.
- Image length vs device: candidate image may be shorter than
  the device (layout truncates); sectors beyond the candidate
  length that were previously written are **zeroed via write-back
  if they differ from the committed image's tail**, or left
  stale-but-unreferenced if beyond both — parser ignores
  unreferenced sectors, and the diff rule (8.4) defines exactly
  which. The committed image length is the layout length, never
  the device size; capacity only bounds LBAs.

### 8.4 Write-back order

For one flush (one accepted VFS mutation):

1. Validate + lay out candidate image in RAM (no RPC yet).
2. Diff candidate vs committed sector-by-sector.
3. Write changed **data sectors (LBA ≥ 1) first**, ascending LBA.
4. `FLUSH` (if negotiated) — data durable before metadata.
5. Write **superblock sector 0 last**, only if changed.
6. `FLUSH` again (if negotiated).
7. Commit candidate in RAM; return ok; VFS mutation replies
   success to the shell.

If flush is not negotiated (feature absent), steps 4/6 are
skipped and the ordering is best-effort — recorded in the reply
flags and in boot log, never silently assumed. QEMU raw files
honour flush; the proof (8.7) runs there.

Rationale: superblock-last is the D1 crash story. A crash before
step 5 leaves the old directory pointing at possibly-new data
sectors (stale-or-new contents, parseable). A crash during step
5 can tear the superblock — undetectable beyond parser
strictness until D2 checksum/generation; that residual is
accepted for the slice and stated in the boot log/docs, per the
architect decision.

### 8.5 Failure and rollback semantics

| Failure point | Device state | Server response |
|---|---|---|
| Validation refusal (unrepresentable fs) | untouched | existing `Unsupported`, fs rollback |
| Data-sector write refused/`DeviceError` mid-diff | some data sectors new, superblock old | flush error → fs snapshot rollback; committed image unchanged; next flush re-diffs from committed, so partially written sectors are rewritten or superseded — self-healing |
| Flush (barrier) failure after data writes | unknown durability, superblock not yet written | same rollback; do not proceed to superblock |
| Superblock write failure | data new, superblock old or torn | rollback; if torn, next seed fails closed (parser) and boot falls back loudly — data loss is possible, silent corruption is not claimed away |
| RPC timeout / driver dead | unknown | rollback; server marks sink **poisoned**: subsequent mutations refuse `Io` immediately (no repeated timeouts), reads continue from RAM fs; boot log + shell notice say persistence is down. Recovery is reboot-only in the slice |
| Reply id/badge/status mismatch | unknown | treat as `DeviceError`, poison sink, drain reply endpoint to a bounded frame count before next RPC (never let a stale reply satisfy a later request) |
| Seed failure at boot | untouched (reads only) | no block driver registered; fallback per 8.6 |

Invariants: a VFS mutation replies success to the shell **only
after** write-back completes (write-through, inherited from
today's flush-on-mutation); a refused mutation persists
nothing; the RAM filesystem never shows bytes the device
refused. There is no write cache, no delayed flush, no fsync
opcode in the slice — durability point = mutation reply. If a
sync opcode is added later (section 5), it must not weaken
this default.

### 8.6 Boot registration sequence

Order is load-bearing; every step fail-closed, mirroring the
existing `vfs_boot::PLAN` shape. New steps slot into the plan
rather than a side path:

1. **Driver spawn** (existing loader path, only if ELF present):
   broker bind, device negotiation, capacity read, then driver
   enters RPC serve loop and prints its ready marker
   (`[sector] ready capacity=<n> flush=<0|1>` anchored line).
   Driver absent/ELF missing → persistence unavailable, plan
   continues to today's mock-only boot, log says so.
2. **Retype sector endpoints** 2104/2105 (init root), mint
   driver locals (recv READ badge-agnostic parent, send WRITE)
   and server locals 3/4 (send WRITE badge
   `SECTOR_RPC_BADGE_VFS`, recv READ) — mints happen in the
   spawn steps of each task, before configure, exactly like
   locals 1/2; any mint refusal fails that task's spawn closed.
3. **HELLO probe** from init (or from server construction):
   bounded wait for driver ready + HELLO reply with capacity.
   Timeout/refusal → mock-only fallback, loudly logged; never
   block boot unboundedly on the driver.
4. **ConstructServer with sink**: seed via RPC reads (8.3),
   `register_block_driver` with sink, mount. Seed refusal
   (bad superblock, extent beyond capacity, RPC failure) →
   **do not** fall back to an empty writable mock over a disk
   that may hold data: mount nothing writable; serve the
   existing conditional-unavailable behaviour, or a read-only
   empty root if the plan prefers — decision at implementation,
   but silent empty-writable is explicitly forbidden (it would
   let a later flush overwrite a recoverable image).
   Distinguish "no disk / driver absent" (mock fallback OK,
   today's behaviour) from "disk present but seed failed"
   (fail closed, no writable root).
5. **SpawnTask / GrantShellCap / MarkReady**: unchanged, after
   construction. Shell grant only after the server task with
   locals 1-4 is started.
6. Boot log records the persistence mode in one anchored line:
   `persistence=sector-rpc capacity=<n> flush=<0|1>` or
   `persistence=none reason=<absent|seed-failed|probe-timeout>`.
   Evidence parsers judge that line, not prose.

Deadlock check: driver serve loop waits only on its recv
endpoint and the device; server construction waits only on RPC
replies with bounded waits; init waits on neither unboundedly.
The shell cannot send VFS requests before grant (step 5), so no
mutation can race seeding.

### 8.7 Two-boot proof procedure

Harness: Lane 6 runner keep-disk mode (section 4 step 2) plus a
scripted shell session. Image paths: pinned fixture
(`image-sha256.pin`, read tests, regenerated freely) and kept
data disk (persistence test, built once from the fixture, never
regenerated) are different files; the test asserts the fixture
digest is untouched at the end.

Boot 1 (kept image = fresh copy of pinned fixture):

1. Boot; assert anchored markers: driver ready, persistence
   mode line `persistence=sector-rpc`, VFS ready, shell prompt.
2. `ls /` shows the fixture files; `cat /hello.txt` byte-exact.
3. `write /note.txt <known text>` (Lane 1 verb) → success reply.
4. `cat /note.txt` byte-exact in the same boot.
5. Clean shutdown if available, else kill QEMU after the write
   reply (durability point is the reply, 8.5 — kill-after-reply
   is the honest test, not a shortcut).

Boot 2 (same kept image file, no regeneration):

6. Boot; same markers; `ls /` includes `note.txt`;
   `cat /note.txt` byte-exact vs boot 1 text.
7. Host-side independent check: parse the kept image with D1
   rules (`BlockVfsTransport` host test or the Python builder's
   parser) and assert `note.txt` contents — guest claims alone
   are not evidence (wave47 anchored-evidence discipline).
8. Negative control: boot the pinned fixture image (not the
   kept one) and assert `note.txt` is absent — proves the bytes
   came from the kept disk, not the initramfs or RAM.

Failure-injection variants (host tests, not guest): fail the
Nth sector write for N in 1..=diff-size, assert fs rollback,
committed image unchanged, and device image still parseable
with old superblock; fail superblock write; fail flush;
capacity smaller than extents at seed. Guest-level power-cut
mid-write is out of scope until D2.

Success criteria for the slice, all required: two-boot proof
green on TCG, host fault-injection suite green, check-all
gates green, persistence-mode log line present in both boots,
fixture pin untouched. Anything less is reported as TESTED
host-side only, not persistence demonstrated.

### 8.8 Implementation order (lane-sized steps)

1. `SectorSink` trait + diff write-back in `block_transport.rs`
   with fault-injecting host sink (Lane 2). No guest change.
2. Driver `write_sector` + `VIRTIO_BLK_T_OUT`/`FLUSH` constants
   + capacity read + scratch-LBA self-test (driver lane).
3. RPC constants + driver serve loop + badge refusal
   (driver lane), host-pinned framing.
4. Init wiring: slots 2104/2105, locals 3/4, HELLO probe,
   seed-at-construction, fallback split (absent vs seed-failed)
   (Lane 2/6).
5. Runner keep-disk + two-boot harness (Lane 6), shell `write`
   verb (Lane 1), anchored markers + check-all INCOMPLETE→PASS
   (Lane 9), authority review of the seam (Lane 7/8).

Each step lands with its own tests; the slice is demonstrable
only after step 5, and no step claims persistence before the
two-boot proof runs.

## 9. D2 format design sketch (follow-on, architect decision 2026-12-13)

D2 follows the first slice; it does not ride along. Its job is
narrow: close the two residuals section 8.4/8.5 explicitly accept
— a torn superblock write is undetectable beyond parser
strictness, and a crash mid-data-write leaves the old directory
pointing at possibly-new/torn contents. D2 is metadata hardening
at unchanged scale (flat, ≤6 files, ≤4096 B, same mock caps);
inodes, bitmap allocator, directories-as-data and metadata
(owner/mode/times) remain a later D3 with its own ADR. Per
ADR-0006's consequence note, D2 needs its own ADR (proposed
ADR-0007, superseding ADR-0006's format section); D1 was never a
frozen ABI, so no compatibility is owed beyond the migration
path in 9.5.

Design principle: change as little as possible. The entry table
keeps its exact D1 offsets, the seed/flush code paths are reused,
and the whole directory still fits in one sector — which is what
makes a shadow-superblock scheme sufficient without a journal.

### 9.1 Layout

```text
LBA 0          superblock slot A
LBA 1          superblock slot B (shadow)
LBA 2..49      data region A   (48 sectors = 6 files x 8 sectors max)
LBA 50..97     data region B   (48 sectors)
LBA 98..       unused (zero; reserved for D3 growth)
```

Regions are fixed-size because the format maximum is fixed:
6 entries x ceil(4096/512) = 48 sectors. Fixed regions keep the
image deterministic, the parser simple, and the kept-disk proof
byte-comparable; capacity-relative regions buy nothing until D3
lifts the caps. The 8 MiB fixture image is unchanged in size.

Superblock sector (both slots, identical format):

| Offset | Field | Notes |
|---|---|---|
| 0..8 | magic `VRD2FS\0\0` | distinguishes D2 from D1 at seed |
| 8..12 | `entry_count` u32 LE | as D1, ≤6 |
| 12..16 | `version` u32 LE = 2 | D1 reserved-zero field, now load-bearing |
| 16..496 | entries, 80 B each | **byte-identical to D1**: name[64], `lba_start` u64 LE, `byte_len` u64 LE |
| 496..504 | `generation` u64 LE | monotonic, +1 per committed flush |
| 504..508 | `crc32c` u32 LE | over the whole 512 B sector, this field zeroed |
| 508..512 | `flags` u32 LE | reserved, must be 0 in v2.0 |

The 16-byte tail D1 required to be zero carries exactly the new
fields, so entry offsets, entry encoding and the seed loop are
untouched. Unused entry slots (`16 + count*80 .. 496`) must be
zero, as D1 required of its tail; the checksum covers them
regardless.

Checksum algorithm: CRC-32C (Castagnoli, reflected poly
`0x82F63B78`, init/xorout `0xFFFF_FFFF`), computed over the full
sector with bytes 504..508 treated as zero. Rationale: torn-
sector detection is the requirement, and CRC-32C's burst-error
detection fits a half-old/half-new sector better than the
FNV-1a32 already in `wire_transport.rs`; a bitwise `no_std`
implementation is ~20 lines and 512 B is trivial. (Reusing
FNV-1a32 to avoid new code is the acceptable fallback — the
detection probability against a random tear is 1-2^-32 either
way; the decision belongs in ADR-0007.) The checksum detects
metadata tears and bit rot in the superblock. It does **not**
cover file data: data integrity rests on copy-on-write placement
plus flush ordering (9.3), not detection. Per-file data CRCs
have no room in the 80 B entry without shrinking the name field;
that is a D3 decision, stated here so nobody claims D2 detects
data bit rot. It does not.

Parser additions over `parse_d1_superblock`, all fail-closed:
magic/version exact, `flags == 0`, checksum match, every extent
lies wholly inside region A or wholly inside region B, all
extents in the **same** region (one generation, one placement),
no extent overlaps LBA 0/1, extents within device capacity
(from the sector-RPC HELLO, section 8.2). Empty files
(`byte_len == 0`) point `lba_start` at their region base, as
today's zero-sector handling already permits. All D1 strictness
(names, duplicates, overlap, zero tail) carries over.

### 9.2 Generation and slot selection at boot

Seed reads **both** slots (2 RPC reads) and classifies each:
valid (magic + version + checksum + full parser rules), D1
(magic `VRD1FS\0\0`, section 9.5), or invalid (anything else,
including torn). Selection:

| Slot A | Slot B | Boot behaviour |
|---|---|---|
| valid gen g | valid gen h, g != h | pick higher generation; log both |
| valid gen g | valid gen g, byte-identical | pick either (post-migration mirror state) |
| valid gen g | valid gen g, contents differ | **fail closed** — forked generations indicate a bug or two writers; never guess |
| valid | invalid/torn | pick valid; log the torn slot (expected crash signature) |
| invalid | valid | pick valid; log |
| D1 | invalid (D1 data sector) | D1 seed + migrate-on-first-flush (9.5) |
| D1 | valid D2 | pick D2 (migration had committed; see 9.5) |
| invalid | invalid | seed fails closed; no writable root (8.6 rule) |

Generation comparison is plain `u64` ordering; wraparound needs
2^64 flushes and is not handled beyond a debug assertion that
generation never decreases in RAM. The committed generation and
active slot/region are recorded in the driver state and in the
anchored persistence log line
(`persistence=sector-rpc format=d2 gen=<n> slot=<a|b>`).

### 9.3 Flush: copy-on-write regions, alternate slots

D2 replaces section 8.4's in-place diff with whole-region
copy-on-write. At D2 scale this is cheap and much simpler to
reason about: the candidate region is at most 48 sectors.

1. Validate + lay out candidate in RAM (as today; refusal
   touches nothing). If the candidate filesystem is identical
   to the committed one, skip the flush entirely — no writes,
   no generation bump.
2. Zero-fill the **inactive** data region in the candidate
   image (deleted-file bytes must not survive in stale sectors),
   lay file data into it in directory order.
3. Write all 48 inactive-region sectors via sector RPC,
   ascending LBA. (Writing unchanged sectors too is deliberate:
   it makes the region self-contained and the crash argument
   independent of diff correctness. ≤48 writes per mutation is
   fine at this scale and must not be extrapolated to D3.)
4. `FLUSH` barrier (if negotiated).
5. Write the **inactive superblock slot** with
   `generation + 1` and its checksum. This single sector write
   is the commit point.
6. `FLUSH` barrier (if negotiated).
7. Commit in RAM (active slot/region flip, generation+1);
   only then reply success to the shell, as in 8.5.

No mirroring step: slots strictly alternate, so the previous
generation remains intact in the other slot until the next
flush overwrites it — by which time a newer committed
generation exists elsewhere. The invariant is: **at every
instant, at least one slot holds a valid superblock whose
region was fully written and flushed before that superblock
was.** The old generation's region is never written while it
is the newest valid one, which is what removes the section 8.4
residual (old directory over new/torn data): a crash anywhere
before step 5 leaves the old superblock pointing at its
untouched region; a crash during step 5 tears only the
inactive slot, which the checksum then rejects at boot.

If flush barriers are not negotiated, ordering is best-effort
against a reordering device cache, exactly as in 8.4; the
checksum still detects a torn superblock, and CoW still
protects the old region from *guest-issued* writes. Recorded
in the log line, never silently assumed. QEMU raw files honour
flush; the proof runs there.

Failure handling inherits 8.5's table with one improvement:
every failure before the commit point leaves the **device**
in the old committed state (not merely the RAM view rolled
back), because nothing the old superblock references was
touched. Poisoned-sink semantics, reply-mismatch draining and
write-through reply ordering are unchanged.

### 9.4 Crash cases

| Crash point | On-disk state | Next boot |
|---|---|---|
| During region writes (step 3) | inactive region partial; both slots old/older valid | old generation, contents exact; mutation lost, never replied |
| During barrier (step 4) | region maybe-not-durable; slots unchanged | old generation (region contents irrelevant until referenced) |
| During superblock write (step 5) | inactive slot torn or complete | torn → checksum rejects, old generation; complete → new generation. Either is consistent |
| During barrier (step 6) | new slot maybe-not-durable | old or new generation, both consistent; mutation may or may not survive — it was not yet replied |
| After reply (step 7 done) | new generation durable (flush negotiated) | new generation; replied mutation present — the durability contract |
| During boot seed | reads only | no state change; re-seed |
| Two flushes, crash in second | gen g+1 committed, gen g+2 region/slot partial | gen g+1 exact; g slot already overwritten only if g+2 committed first — it did not |
| Device lies about flush | ordering unenforced | checksum catches torn superblock; data tear under a valid new superblock is **undetected** (no data CRC) — accepted residual, D3 |
| Bit rot in data region | superblock valid, contents wrong | undetected — accepted residual, D3 |
| Bit rot in one superblock | checksum mismatch on that slot | other slot (older generation) boots; log loudly — silent rollback to older contents is possible, so the log line must name the rejected slot |

Visibility semantics, stated for the shell contract: a mutation
that was replied is durable; a mutation that was not replied
may or may not be present after reboot, but the filesystem is
always exactly some committed generation — never a mixture.
`write` + kill-after-reply (8.7) remains the honest proof;
kill-before-reply must show old-or-new, and the harness should
assert exactly that disjunction, not a specific outcome.

### 9.5 Migration D1 -> D2

Two paths, host first:

- **Host conversion (preferred):** `tools/build_d1_disk.py`
  gains `--format d2` (or a sibling builder) emitting both
  slots at generation 1, data in region A, region B zeroed,
  deterministic, new pinned digest in a D2 pin file. The D1
  fixture and its pin stay for read-path tests; kept data disks
  and pinned fixtures remain separate files (section 6 fixture
  drift). If D2 lands before persistence is user-facing, this
  is the only migration that needs to exist.
- **Guest migrate-on-first-flush (only if kept D1 disks must
  survive):** seed parses D1 as today, records format=D1,
  generation 0. The first mutation flush writes candidate data
  to **region B** (LBA 50..97 — beyond every possible D1
  extent, which ends by LBA 49), barrier, writes **slot A**
  (LBA 0) as D2 generation 1, barrier — commit point — then
  writes slot B (LBA 1) generation 1, barrier. Ordering is
  chosen so every crash outcome is loud, never silent:
  crash before slot A commits → D1 superblock and D1 data
  (LBA 1..) untouched, extra bytes at LBA 50+ ignored, D1
  boots exact; crash tearing slot A → no valid superblock
  (slot B still holds D1 data, magic mismatch) → seed fails
  closed per 8.6, data recoverable host-side from region B,
  never silently served torn; crash after slot A, before/
  during slot B → slot A valid D2 gen 1 wins per 9.2, slot B
  rewritten on next flush. Writing slot B first was rejected:
  it overwrites D1's first data sector while the D1
  superblock still references it, so a tear there is silent
  corruption under a valid D1 directory.
- **Downgrade:** D1 code reading a D2 disk sees magic mismatch
  and seed fails closed. No downgrade path is provided;
  host conversion D2->D1 is a builder feature if ever needed,
  not guest behaviour.

### 9.6 What D2 deliberately does not do

No inodes, no allocator/bitmap, no directories, no metadata,
no data checksums, no journal, no scale lift (6 files / 4 KiB
/ flat names unchanged), no sync opcode (write-through reply
remains the durability point). Each is D3+ with its own ADR.
D2's entire claim, once proven: **every boot sees exactly one
committed generation, torn metadata is detected and rejected,
and a replied mutation survives power loss** (flush negotiated;
QEMU raw in the proof).

### 9.7 Implementation order (lane-sized steps)

1. `parse_d2_superblock` + CRC-32C + slot selection, host
   tests incl. torn-sector simulation (half-old/half-new
   sector must reject) and the 9.2 selection table (Lane 2).
2. `D2BlockDriver` flush: region CoW + alternate slot over the
   existing `SectorSink`, fault injection failing the Nth
   write and tearing the superblock write; assert old
   generation always recoverable and parseable (Lane 2).
3. Builder `--format d2` + D2 pin + host-side independent
   parser check (Lane 9/6); D1 fixture untouched.
4. Guest wiring: two-slot seed, format/generation in the
   persistence log line, D1 seed + migration flush if the
   architect requires kept-disk survival (Lane 2/6).
5. Proof: two-boot kept-disk test as 8.7, plus kill-mid-flush
   variant asserting old-or-new generation byte-exact, plus
   torn-slot negative control (corrupt one slot host-side,
   boot must pick the other and log it) (Lane 6/9, verify
   Lane 8).

No D2 claim before step 5 runs; until then D2 is host-TESTED
design + code at most, and the slice's accepted residuals
(8.4/8.5) remain the honest statement for D1.

## 10. Host-side fault-injection test plan (`SectorSink` / `flush_or_rollback`)

Design only; no code in this commit. This section is the test
contract for implementation step 1 of 8.8 (and step 2 of 9.7 for
the D2 rows). It exists so the fault-injection suite is written
against the failure semantics of 8.5/9.4 as specified, not
reverse-engineered from whatever the implementation happens to
do. Where a row's expected behaviour is a residual the design
explicitly accepts (D1 torn superblock, D1 old-directory-over-
new-data), the test pins the residual as documented behaviour —
it must never be written to imply the residual is closed.

### 10.1 Harness: `FaultSink`

Host-only, in `block_transport.rs` tests (or a `#[cfg(test)]`
module beside it). No guest code, no RPC: the sink is the seam,
so every failure below is injected at the exact boundary the
guest RPC implementation will also fail at.

```text
struct FaultSink {
    sectors: Vec<[u8; 512]>,        // the "device"
    capacity: u64,                   // may be < sectors.len() (short-capacity cases)
    log: Vec<SinkOp>,                // every call, in order: Read(lba)/Write(lba)/Flush
    faults: FaultScript,             // armed faults, consumed as specified
    poisoned_expected: bool,         // set by test, asserted by harness helper
}
enum Fault {
    FailWriteAt { nth: usize, err: VfsError },   // Nth write_sector call (1-based) errors, sector untouched
    FailFlushAt { nth: usize, err: VfsError },   // Nth flush() call errors
    FailReadAt  { nth: usize, err: VfsError },   // seed-path failures
    TearWriteAt { nth: usize, keep_prefix: usize }, // write "succeeds" (Ok) but only first
                                                    // keep_prefix bytes land; rest keep old bytes
    DropWriteAt { nth: usize },                  // write returns Ok, nothing lands
                                                    // (device lies; cache-loss model)
    TimeoutAt   { nth_write: usize },            // write errors IoError AND sink must be
                                                    // treated as poisoned by the caller
}
```

Rules for the harness itself:

- Faults are armed per test, counted from the first sink call
  after arming (seed reads do not consume write ordinals; the
  log is cleared or ordinal bases recorded after seed).
- `TearWriteAt`/`DropWriteAt` return `Ok(())` — they model a
  device that acknowledged and then lost/tore the sector. The
  server cannot detect them in-band; only re-seed assertions
  observe them. This is deliberate: it keeps "refused write"
  (detectable, rollback) and "lost write" (undetectable until
  reboot, D2 territory) as separate test families.
- Every test asserts the **call log** as well as state: exact
  sequence of `Write(lba)`/`Flush` the design mandates (8.4
  order for D1, 9.3 order for D2). A flush that reaches the
  right state by the wrong order is a failure — ordering is
  the crash argument.
- Fixtures: build the committed image through the existing
  layout code from a known file set (never hand-assembled
  bytes), seed server + driver from it through the sink, then
  perform one mutation whose candidate diff is known exactly.
  Two canonical mutations cover most rows:
  - **M1 (data+superblock diff):** create/write a new file —
    candidate differs in ≥1 data sector and in sector 0.
  - **M2 (data-only diff):** rewrite an existing file's bytes
    in place, same length — candidate differs only in data
    sector(s), superblock byte-identical (asserts superblock
    is *not* rewritten when unchanged, 8.4 step 5).
  A third, **M3 (shrink)**, deletes a file so the candidate
  image is shorter than committed (tail-sector rule, 8.3).

### 10.2 Assertion vocabulary (the three views)

Every row below asserts all applicable views; "rollback" alone
is not an assertion.

- **FS view:** after the refused mutation, reading every file
  through `VfsServer` yields the pre-mutation contents exactly;
  the mutation's reply/error is the typed error named in the
  row; a subsequent unrelated mutation still works (or refuses
  `IoError` immediately, if poisoned — row says which).
- **Committed view:** `D1BlockDriver` committed image is
  byte-identical to pre-mutation (expose a test accessor or
  compare via a following no-op flush producing an empty diff:
  zero `Write` calls in the log).
- **Device view:** sink sectors equal the exact expected mix
  (old superblock + named new data sectors, etc.), and —
  the load-bearing one — **re-seed from the sink sectors into
  a fresh server** yields a parseable filesystem whose contents
  equal the row's stated generation (old, new, or
  old-directory-over-new-data for the D1 residual row).
  Re-seed is how host tests observe "next boot" without QEMU.
- **Log view:** exact sink call sequence up to the failure
  point, and *no further calls* after it (no superblock write
  after a data failure, no second flush after a barrier
  failure, no retry with different data ever).

### 10.3 D1 matrix — fail the Nth write (the core sweep)

For mutation M1 with diff size `k` data sectors + superblock
(total writes `k+1`), for each `N in 1..=k+1`, arm
`FailWriteAt { nth: N, err: IoError }`, perform M1, assert:

| N | Log view | FS + committed | Device + re-seed |
|---|---|---|---|
| `1..=k` (data write N fails) | writes `1..N` attempted in ascending LBA, then stop; no `Flush`, no sector-0 write | mutation errors `IoError`; FS = pre-mutation byte-exact; committed unchanged (no-op flush diff empty) | sectors `1..N-1` of the diff are new, sector 0 and the rest old; re-seed parses and yields **old directory**; file contents for extents overlapping written sectors may be new bytes under old names — assert exactly which, per fixture (D1 residual, pinned not hidden) |
| `k+1` (superblock write fails) | all k data writes, `Flush`, sector-0 write attempted, stop; no second `Flush` | as above | all data new, sector 0 old; re-seed = old directory over new data, contents asserted exactly |

Plus the sweep's boundary rows:

- **N = k+2 (no fault fires):** control row — mutation
  succeeds, log is exactly `Write(data…) Flush Write(0) Flush`,
  re-seed yields new contents byte-exact. Proves the sweep's
  ordinals count the real calls.
- **Self-healing row:** after any `N <= k` failure, disarm
  faults and repeat the identical mutation: it succeeds, and
  its log writes exactly the sectors still differing from
  committed (partially written sectors from the failed attempt
  are rewritten iff their bytes differ from candidate — with
  identical candidate they are already correct on device but
  the diff is vs committed RAM image, so they *are* rewritten;
  assert the log, this pins diff-vs-committed, not
  diff-vs-device). Re-seed = new contents.
- **M2 row:** data-only diff, fail its only write: log has no
  sector-0 write attempt even in the control run; failure
  leaves device byte-identical to committed; re-seed = old.
- **M3 row (shrink):** delete-file mutation; assert tail
  sectors beyond candidate length are handled per the 8.3 rule
  (zeroed if they differ from committed tail, else untouched),
  log order still data-then-superblock, and a failure mid-tail
  -zeroing rolls back FS/committed with re-seed = old
  directory (deleted file present, contents per overlap rule).

Error-identity rows (same shape, different `err`): `NoSpace`
and `ReadOnly` from the sink propagate as themselves, not
folded to `IoError` — the shell's typed-error surface depends
on it. One row each is enough; the sweep runs with `IoError`.

### 10.4 Barrier (flush) failures

Arm `FailFlushAt` on M1:

| Point | Assertions |
|---|---|
| First barrier (after data, before superblock) fails | log stops at that `Flush`; **sector 0 never attempted**; FS/committed rolled back; device = new data + old superblock; re-seed = old directory (overlap contents asserted) |
| Second barrier (after superblock) fails | log = full sequence; mutation still errors (durability unproven ⇒ no success reply, 8.5); FS/committed rolled back in RAM **even though device holds the complete new image**; re-seed yields **new** contents — pin this divergence explicitly: RAM says old, disk says new, next boot sees new. This is the row most likely to be "fixed" wrongly later; the test name must say so |
| Flush not negotiated (flags bit0 = 0) | no `Flush` calls in log at all; write order unchanged; success path identical; boot-log/flags recording is guest-side, host asserts only the call sequence |

### 10.5 Torn and dropped writes (device lies)

These return `Ok`; the mutation replies success. Assertions
are therefore only about re-seed (next boot) and about the
design's stated residuals:

| Fault | D1 expected (pinned residual) |
|---|---|
| `TearWriteAt` on a data sector, keep_prefix 256 | mutation succeeds; re-seed parses; affected file = new prefix + old suffix byte-exact; no detection claimed |
| `TearWriteAt` on superblock (last write), keep_prefix 256 | mutation succeeds; re-seed outcome is whatever the strict parser does with half-old/half-new sector 0 — test asserts the *actual* parser verdict for the fixture (parse-with-mixed-entries or refuse) and names it undetectable-by-design until D2; if parser accepts, contents asserted exactly so a future parser change that alters this is a deliberate, visible diff |
| `DropWriteAt` on superblock | mutation succeeds; re-seed = old directory over new data (same as 10.3 N=k+1 device state, but reached via success reply — pin the replied-but-lost case as the D1 durability residual) |
| `DropWriteAt` on all writes (device discards everything) | mutation succeeds in RAM; re-seed = fully old filesystem; pin as flush-negotiation/device-trust boundary, not a server bug |

### 10.6 Timeout, poison, and reply mismatch

Host seam level (the RPC framing itself is driver-lane host
tests; here the sink models its outcomes):

- **Timeout on write N:** sink returns `IoError` via
  `TimeoutAt`; assertions = 10.3 row N **plus** poison:
  next mutation refuses `IoError` with **zero sink calls** in
  log; reads (`cat`-equivalent server reads) still succeed
  from RAM; a second mutation also refuses with zero calls
  (no repeated timeouts). Poison is sticky for the server's
  lifetime — assert no un-poison path exists in the slice.
- **Timeout on flush barrier:** same poison assertions;
  device state per 10.4 first-barrier row.
- **Timeout during seed read:** registration fails, no driver
  registered, server serves mock-only/absent behaviour per
  8.6 distinction — host asserts registration error and that
  no writable block backing exists (a mutation then behaves
  as today's mock, and the test name records that guest-side
  this case must be seed-failed-fail-closed, not mock
  fallback, when a disk was present).
- **Reply mismatch** is not expressible at the `SectorSink`
  trait (it returns `VfsResult`, no ids); it belongs to the
  guest RPC wrapper's host tests. Plan row for that suite:
  wrong request-id echo, wrong badge, status-ok-but-short
  data frames, and a stale reply arriving after timeout each
  ⇒ `DeviceError`, sink poisoned, drain bounded, next RPC
  never satisfied by the stale reply. Listed here so the row
  is not lost between lanes; owner is the RPC implementation
  step (8.8 step 3/4), not this suite.

### 10.7 Seed-path failures

| Case | Assertions |
|---|---|
| `FailReadAt` sector 0 | registration errors; zero writes in log; no driver registered |
| `FailReadAt` on an extent sector (superblock ok) | registration errors; zero writes; partial seed state discarded (registering again with faults disarmed succeeds and contents exact) |
| Capacity < superblock extent end (HELLO capacity small) | seed refusal before extent reads beyond capacity: log shows sector-0 read only, no read with `lba >= capacity` ever attempted |
| Capacity = 0 / `NotReady` HELLO equivalent | registration errors; zero reads attempted beyond the probe equivalent |
| Extent beyond candidate image but within capacity (corrupt superblock) | existing strict-parser refusal; zero writes; unchanged from today's D1 parser tests — one row proving the sink path reuses the same parser |
| Seed succeeds, first mutation diff vs seeded committed | control: log writes only differing sectors (proves committed image came from device, not from layout of seeded fs alone) |

### 10.8 Validation refusal and no-op rows (zero-RPC guarantees)

- **Unrepresentable filesystem** (existing layout refusal,
  e.g. file set exceeding D1 caps constructed host-side):
  mutation/flush errors `Unsupported`; **log is empty** —
  validation precedes any sink call (8.4 step 1). This row
  guards against a future refactor diffing before validating.
- **No-change flush** (mutation that rewrites identical
  bytes, or explicit flush with clean fs): zero `Write`
  calls; zero or one `Flush` per the implemented rule —
  whichever is chosen, pin it; success reply.
- **Read-only operations** (open/read/stat through server):
  zero sink calls of any kind after seed. Persistence must
  not tax or endanger reads.

### 10.9 D2 rows (land with 9.7 step 2, same harness)

Same `FaultSink`, D2 driver. The assertions strengthen —
that strengthening *is* the D2 claim, so each row names the
D1 row it supersedes:

- **Fail Nth region write, N in 1..=48:** log stops at N, no
  barrier, no slot write; FS/committed/generation unchanged;
  device old slot + old region byte-identical; re-seed picks
  old generation, contents exact. (Supersedes 10.3 overlap
  caveat: no old-directory-over-new-data state exists.)
- **Fail first barrier:** no slot write attempted; re-seed =
  old generation exact.
- **Fail slot write (commit point):** region fully written,
  slot old; re-seed = old generation; retry succeeds and
  writes the *other* slot/region pair (alternation asserted
  in log LBAs), generation +1 exactly once across both
  attempts.
- **Fail second barrier:** mutation errors, RAM rolls back,
  device holds complete new generation; re-seed picks new
  generation — same pinned divergence as 10.4, now with
  generation numbers asserted in the seed result.
- **Torn slot write** (`TearWriteAt` on commit sector,
  keep_prefix in {1, 255, 256, 496, 504, 511}): mutation
  replies success (device lied); re-seed rejects torn slot
  via checksum, picks old generation, contents exact, and
  the seed result/log names the rejected slot. Every prefix
  length must reject — a prefix that accidentally validates
  is a checksum-coverage bug. (Supersedes 10.5 superblock
  tear residual.)
- **Torn region write:** re-seed picks old generation (slot
  for torn region was never committed); contents exact.
  Torn region + subsequently committed slot cannot co-occur
  via `Ok`-returning tears only if the tear is in the region
  and slot write is honest — that combination yields new
  generation with torn file data, undetected (no data CRC,
  9.1): pin as D2's stated residual, contents asserted
  byte-exact, test name says residual.
- **Slot-selection table (9.2):** one host test per row,
  constructed by writing slot sectors directly into the sink:
  higher gen wins; identical-gen identical bytes ok;
  identical-gen differing bytes fail closed; one torn slot
  picks other; both invalid fails closed with zero writes;
  D1 slot A + invalid B seeds D1; D1 A + valid D2 B picks D2.
- **Generation discipline:** N successful mutations ⇒
  generation increases by exactly N, slots strictly
  alternate, no-op flush bumps nothing and writes nothing;
  failed mutation between successes bumps nothing.
- **Migration rows (only if guest migration is required,
  9.5):** fault at each migration step (region-B write,
  barrier, slot-A write incl. tear, slot-B write) with
  re-seed asserting the loud-never-silent table: D1 exact,
  or D2 gen 1, or fail-closed — never a parseable mixture.

### 10.10 Suite discipline

- Deterministic, no timing: timeouts are scripted outcomes,
  never sleeps. Whole suite runs in the existing
  `veridian-vfs-proto --lib` host gate; census flip reported
  with the implementing commit like every lane2 wave47 task.
- Test names encode fault point and expected generation,
  e.g. `sink_fail_data_write_2_of_3_rolls_back_old_superblock`,
  `sink_fail_second_barrier_ram_old_disk_new`,
  `d2_torn_slot_write_rejected_old_generation`. A reader must
  be able to tell from the name whether the row pins a
  guarantee or a residual; residual rows carry `_residual`
  suffix.
- The sweep (10.3, 10.9) is a loop over N inside one test per
  mutation fixture, asserting per-N — not N copy-pasted tests.
  Diff sizes stay small (k ≤ 3 data sectors) so the sweep is
  exhaustive over failure points without being slow; one
  max-size fixture (6 files × 4 KiB) runs the control row and
  first/last failure points only.
- No row may assert guest behaviour: poison *notice* text,
  boot log lines, and fallback split are guest/CI evidence
  (8.6/8.7). Host rows assert server/driver state only.
- Success criterion for the suite as a whole: every 8.5 table
  row and every 9.4 crash-case row has at least one host test
  whose assertions would fail if that row's semantics changed.
  The implementing commit lists the mapping row → test name in
  its summary doc, the way wave47 lane summaries did.

## 11. Shell `write` verb × persistence interaction (wave48 prep 5)

Design only. This section is the Lane 2 (VFS/persistence) half of the
shell writer; the door mechanics are Lane 1's wave48 write-door plan
(send leg, server trailer leg, guest arm) and the typed-error
rendering shape is Lane 1's typed-guest-errors plan. Neither is in
this branch; this section states what the persistence stack requires
of them so the two halves compose without either lane guessing.
Base facts in this tree: shell verbs are `help/echo/mem/ps/cap/ls/cat`
(`init/src/main.rs` dispatch, `init/src/shell_filecmds.rs` parsing);
`FileCmdError` has no `NoSpace`/`FileTooLarge`/`ReadOnly` variant and
`write_error` folds everything unlisted into `I/O error`; guest
`ls`/`cat` arms test only `result_code.raw() == 0` and collapse every
typed server refusal into the conditional `VFS unavailable` notice.
The server side already distinguishes the codes this section needs
(`crates/veridian-vfs-core/src/error.rs`): `FileTooLarge = -9`,
`NoSpace = -10`, `ReadOnly = -11`, `AlreadyExists = -3`,
`PermissionDenied = -2`, `IsDirectory = -5`, `NotDirectory = -4`,
`NotFound = -1`, `InvalidPath = -18`, `IoError = -7`,
`Unsupported = -8`.

### 11.1 The verb and its two durability points (the core problem)

Proposed surface (Lane 1 plan, adopted here): `write <path> <text...>`
with the remainder verbatim, one wire chunk in the guest (line cap
128), open flags `WRONLY|CREATE|TRUNC`, then one Write with trailer,
then Close. Under write-through (8.5: durability point = mutation
reply, no cache, no fsync opcode) that sequence is **two** durable
mutations, not one:

1. `Open(CREATE|TRUNC)` — creates and/or truncates, flushed and
   replied before any text moves. This is durability point 1.
2. `Write(handle, text)` — flushed and replied. Durability point 2.
3. `Close` — no mutation, no flush, no durability meaning.

Consequences that must be designed, not discovered:

- If step 2 refuses (e.g. `NoSpace` for a data slot, sink poisoned
  between the two replies), the file is already durably empty (or
  newly created empty). The error line must not claim or imply
  "nothing changed". Either the rendering says so
  (`write: /note.txt: No space left on device (file truncated)`) or
  the semantics change so it cannot happen (11.2).
- A crash/power loss between the two replies leaves the same
  durably-empty file. That is the D1 crash story applied at verb
  granularity: parseable, never torn, but the old contents are gone
  before the new ones were accepted. For a notes file that is
  acceptable; the plan must say it out loud rather than let
  "write-through" sound atomic.
- Short write (`bytes_written != text_len` in the Write reply) is a
  failure of the verb even if the code is 0. With one chunk it
  should be unreachable; the guest arm treats mismatch as `Io` and
  still closes/drains. It never retries silently — a retry would be
  a third mutation with its own durability point.

### 11.2 Atomicity options, in order of preference

1. **Preflight + honest two-step (slice default).** Before opening,
   the shell refuses what it can prove locally: text longer than
   the 4 KiB file cap → `FileTooLarge` with zero frames sent (in
   the guest the 128-byte line cap makes this unreachable, but the
   host `run_write` layer needs it for chunked callers). Everything
   else (slots, nodes, representability, sink health) is only
   knowable server-side, so preflight narrows but does not close
   the empty-file window. Rendering carries the `(file truncated)`
   qualifier whenever Open succeeded and Write refused. Zero
   protocol change; lands with the slice.
2. **Server-side admission at Open.** `Open(CREATE|TRUNC)` could
   take the intended final size (aux field) and refuse `NoSpace`
   before truncating if the write cannot be admitted. This closes
   the capacity window but not sink failure mid-Write, and it
   spends protocol surface on a hint the server must not trust for
   the actual Write bound. Not recommended for the slice; revisit
   if empty-file-on-refusal proves confusing in practice.
3. **Atomic replace opcode (post-slice).** One request
   `ReplaceFile(path, trailer)` = one server mutation = one
   `flush_or_rollback` = one durability point; refusal persists
   nothing, crash leaves old or new exactly (D1) / generation-exact
   (D2). This is the correct long-term shape and the natural
   companion to D2, but it is a protocol addition (opcode, census,
   wire pins) and must not gate the two-boot proof. Temp-file +
   rename is **not** a substitute with current semantics: rename
   onto an existing path refuses `AlreadyExists` (wave47 Lane 2
   rename-edge pins), so replace-by-rename needs unlink first,
   reopening a worse window, and burns one of 6 file slots.

**Decision recorded (architect, 2026-12-13):** option 1
(preflight + two-step honest rendering) is the slice default.
Option 3 (`ReplaceFile` atomic replace) is accepted as the
post-slice follow-on, with D2 — it must not gate the two-boot
proof. The slice proves durability, not atomic replace, and the
`(file truncated)` rendering qualifier keeps the two durability
points honest until `ReplaceFile` lands.

### 11.3 Reply semantics per stage (what the user may conclude)

| Stage outcome | Durable state | Shell rendering |
|---|---|---|
| Parse refusal (`Usage`/`MissingPath`/`InvalidPath`) | untouched, zero frames | existing `write_error` lines, `Usage: write <path> <text>` |
| Transport unavailable (no grant / send refused) | untouched | conditional notice byte-identical to `ls`/`cat`: `write: VFS unavailable in this build (guest end-to-end is conditional).` |
| Open typed refusal | untouched (admission precedes mutation; `CREATE\|EXCL` precedent in `server.rs`) | typed line per 11.4, no qualifier |
| Open ok, Write typed refusal | **file created/truncated durably** | typed line + ` (file truncated)` qualifier |
| Open ok, Write ok, bytes == len | **text durable** (write-through; barrier-honoured iff flush negotiated, 8.4) | success rendering per 11.5 |
| Open ok, Write ok, bytes != len | partial text durable | `I/O error (short write)` + qualifier; never success |
| Close refusal after Write ok | text durable (Close mutates nothing) | success rendering; Close outcome never downgrades a durable write |
| Reply decode failure / desync at any stage | unknown for that stage; earlier stages stand | conditional notice only if no Decoded answer was obtained (Lane 1 typed-error invariant); otherwise `I/O error` |

Two rules bind every row: success is rendered only after the Write
reply, never after Open; and no rendering claims durability the
stack did not achieve (11.5 for mock mode and unnegotiated flush).

### 11.4 Error rendering: new variants and exact strings

`FileCmdError` gains `AlreadyExists`, `NoSpace`, `FileTooLarge`,
`ReadOnly` (Lane 1 typed-error plan already proposes these four;
this section fixes their persistence meanings) and `write_error`'s
reason match becomes exhaustive — the current `_ => I/O error` fold
is exactly how `NoSpace` would silently become a generic failure.
Mapping is a pure raw-`i32` function in `shell_filecmds.rs`
(no VFS-crate dependency, preserving its host-pin property):

| Server code | Variant | Rendered line (`write` verb) | Persistence meaning |
|---|---|---|---|
| `-10 NoSpace` | `NoSpace` | `write: <path>: No space left on device` | dir entries (8), data slots (8), nodes (14), or device capacity exhausted; refusal atomic per mutation, zero partial bytes (wave47 capacity pins) |
| `-9 FileTooLarge` | `FileTooLarge` | `write: <path>: File too large` | final size over 4 KiB cap; shell preflight normally catches it before Open |
| `-11 ReadOnly` | `ReadOnly` | `write: <path>: Read-only file system` | seed-failed mount (8.6: disk present, no writable root) or read-only block profile; distinct from unavailable — the disk is there, writing is refused |
| `-3 AlreadyExists` | `AlreadyExists` | `write: <path>: File exists` | only reachable if flags change to `CREATE\|EXCL`; pinned now so the mapping is total |
| `-2 PermissionDenied` | `Denied` | `write: <path>: Permission denied` | handle/mode rights (e.g. Write on RDONLY handle — unreachable from this verb, reachable from host layer) |
| `-5 IsDirectory` / `-4 NotDirectory` / `-1 NotFound` | existing | existing strings | target is a directory; parent component is a file; parent missing (create does not make parents) |
| `-18 InvalidPath` | `InvalidPath` | `write: <path>: Invalid path` | server-side path refusal beyond shell `check_path` |
| `-8 Unsupported` | `NoSpace` (fold) | `No space left on device` | D1 representability refusal at flush validation (unrepresentable fs) is capacity-shaped from the user's seat; folding is deliberate and documented here, not an accident of the `_` arm |
| `-7 IoError` | `Io` | `write: <path>: I/O error` | device error, barrier failure, or poisoned sink (8.5). Poison is reboot-only recovery; see below |
| unknown / positive | `Io` | `I/O error` | never the conditional notice once a Decoded answer exists |

Poisoned-sink rendering needs one distinction the codes do not yet
carry: after a timeout/driver death, every later mutation refuses
`Io` immediately while reads keep working. Rendering that as a
bare `I/O error` forever invites retry loops. Options: (a) new
`VfsError` code for persistence-down (protocol addition, census
churn); (b) shell-side latch — after the first Write `Io`, later
writes render `write: <path>: I/O error (persistence unavailable; reboot required)`
without sending. (b) is wrong if the first `Io` was transient
device error with a healthy sink. **Decision recorded
(architect, 2026-12-13):** option (a) accepted — a new
`VfsError` code for persistence-down / poisoned sink lands at
slice implementation time, with its census cost paid then; the
bare-`Io` wart (option b / shell-side latch) is rejected. The
mapping table above gains the new code when it is allocated;
until then poison still renders `Io` in the current tree.

Path display follows existing discipline: `emit_display` sanitizes
the typed path token (control bytes render `?`), reason strings are
byte-exact constants, CRLF terminator. The `(file truncated)`
qualifier, when present, goes after the reason, before CRLF:
`write: /note.txt: No space left on device (file truncated)\r\n`.

### 11.5 Success rendering and the mock-mode honesty problem

Unix-silent success is the Lane 1 default and is right for the
verb, with two persistence caveats:

- **Mock fallback (`persistence=none reason=absent`, 8.6):** the
  write succeeds in RAM and evaporates at reboot. Silent success
  there teaches the user a durability the system did not provide —
  the exact failure mode this stack's evidence discipline exists
  to prevent. The shell must know the mode. Cheapest honest
  channel: the boot banner already prints the anchored
  `persistence=` line; the shell additionally renders, on the
  first successful write per boot in mock mode only,
  `write: /note.txt: written to volatile mock filesystem (not persistent)`.
  That requires the mode to reach the shell: either init passes it
  in the grant/bootstrap, or the server answers a mode query.
  **Decision recorded (architect, 2026-12-13):** the mock-mode
  volatile warning is required — silent success indistinguishable
  from durable success is not acceptable in the slice. Channel
  choice (init→shell bootstrap flag recommended over a new query
  opcode) is settled with Lane 1 at implementation; whichever
  channel lands, the first successful mock-mode write per boot
  renders the volatile warning above. In seed-failed mode this
  does not arise: mutations refuse `ReadOnly` (11.4) and nothing
  succeeds.
- **Flush not negotiated (8.4):** success means ordered writes
  reached the device, durability best-effort. No per-write caveat
  line (it would train ignoring); the boot log records
  `flush=0`, and the two-boot proof runs where flush is honoured.
  The verb never prints the word "saved"/"durable" in any mode.

For the two-boot proof (8.7) silent success is sufficient: proof
is `cat` byte-exact in boot 2 plus host-side image parse, judged
by anchored markers, not by shell prose. Scripted sessions must
wait for the prompt, not for a success string.

### 11.6 Interaction with existing verbs and limits

- `cat` after `write` in the same boot reads RAM state, which
  write-through keeps identical to committed device state; a
  same-boot readback proves nothing about durability and test
  scripts must not present it as such (8.7 negative control).
- `ls` shows the created file immediately; directory mutation is
  the Open's flush, so a crash after Open-ok shows the empty file
  in boot 2 — consistent with 11.1, and the proof's kill-after-reply
  point is after the **Write** reply specifically.
- Caps the verb can hit, all rendered per 11.4: 6 files on disk
  (D1 layout), 8 dir entries / 8 data slots / 14 nodes (mock
  caps), 4 KiB per file, 128-byte guest line (text ≤ ~120 bytes
  after verb+path in the slice; larger writes are host-layer only
  until a chunked guest sender exists). `write` with empty text
  (`write /note.txt` with no remainder) is `Usage`, not truncate:
  truncating by accident must not be one missing argument away.
  Explicit empty-file creation waits for a `touch`-shaped verb or
  a `--` convention. **Architect decision recorded
  (2026-12-13): empty write text = `Usage`, never truncate by
  accident.**
- No append verb in the slice: `write` always replaces. Append
  would need seek-to-end + write as two mutations with the same
  two-durability-point analysis, and is deferred with atomic
  replace (11.2 option 3).

### 11.7 Test plan (host first, guest proof last)

Host (Lane 1 + Lane 2 suites, no QEMU):

- `parse_write` table: verbatim remainder incl. interior/trailing
  spaces per Lane 1 decision, missing text → `Usage`, control-byte
  path → `InvalidPath`, over-cap text → `FileTooLarge` preflight
  with zero backend calls.
- Mapping totality: every `VfsError` code `-1..-48, -99` maps to
  exactly one rendered string; the four new variants render
  byte-exact; unknown/positive → `Io`, never conditional.
- Stage table (11.3) against a scripted backend: Open refusal
  (no qualifier), Write refusal after Open ok (qualifier present,
  backend shows truncated file), short write, Close refusal after
  Write ok (success stands), transport unavailable (conditional
  byte-identical).
- Persistence composition against `FaultSink` (section 10):
  fail-Nth-write during the verb's Write flush renders `Io`/
  `NoSpace` as mapped, RAM fs rolled back to post-truncate state
  (not pre-verb state — pinning 11.1 honestly), re-seed shows
  empty file; poisoned sink second write refuses immediately.
- Mock-mode notice: first-write volatile line renders once, only
  in mock mode, never in sector-rpc mode.

Guest (Lane 6 harness, after integration): two-boot proof per 8.7
with `write /note.txt <text>` in boot 1, kill after Write reply,
`cat /note.txt` byte-exact in boot 2, host image parse, fixture
negative control; plus one scripted refusal boot (seed-failed
image) asserting `Read-only file system` rendering and no writable
fallback. No durability claim from same-boot readback.

### 11.8 Implementation order and decisions

Order: (1) Lane 1 typed-error layer (variants, mapping, exhaustive
`write_error`) — independently landable, fixes `ls`/`cat` collapse
too; (2) Lane 1 write door + guest arm with 11.3 stage semantics;
(3) Lane 2 sink/RPC + registration (8.8 steps); (4) mode channel
to shell (11.5); (5) two-boot proof. Steps 1–2 must not wait for
persistence: the verb is correct against the mock, and mock-mode
honesty (11.5) is the only persistence-specific shell behaviour.

**Architect decisions recorded (2026-12-13):**

- Atomicity (11.2): preflight + two-step honest rendering is the
  slice default; `ReplaceFile` atomic replace is accepted as the
  post-slice follow-on, with D2, and does not gate the two-boot
  proof.
- Poisoned sink (11.4): new `VfsError` code for
  persistence-down accepted for slice implementation; bare-`Io`
  wart and shell-side latch rejected.
- Mock mode (11.5): volatile warning on first successful
  mock-mode write per boot is required; silent success is not
  acceptable. Channel (init→shell bootstrap flag recommended
  over a new query opcode) settled with Lane 1 at implementation.
- Empty text (11.6): `write <path>` with no text remainder is
  `Usage`, never a truncate; empty-file creation waits for a
  `touch`-shaped verb or a `--` convention.

No decisions in this section remain open. Status: planned,
host-TESTED at best when implemented, nothing BOOTED by this
section.
