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
