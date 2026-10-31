# Lane-02 evidence — created-file persistence + recreate lifecycle (D3 wire)

Scope: prove that a file minted by `D3_VFS_CREATE` survives a real
UNMOUNT → REMOUNT cycle (the persisted superblock, not the live table),
that DELETE's compaction persists likewise (the tombstone is the
persisted `entry_count`), and that a deleted name can be re-CREATED at a
new declared length as a fresh tail entry.

## Driver phase (crates/virtio-blk-driver/src/main.rs, mod d3b)

`created_persistence(vfs_ep)` runs after `mutation_ops` as the storage-d1
chain's last phase:

1. CREATE `persist.bin` (512 B declared extent) — distinct name and
   payload (`PERSIST_PATTERN`, 96 B) from mutation_ops' `created.bin` —
   + WCHUNK write + SYNC.
2. UNMOUNT → REMOUNT through the server (the mounted client dies; the
   fresh mount re-probes sector 0 off the device through the `blk`
   provider).
3. LIST on the new mount reports 5 entries; STAT hits `persist.bin`
   with (512, file, writable) — metadata came back from the persisted
   superblock.
4. Full-extent readback through a handle minted on the NEW mount:
   `received == 528` (11 chunks for 512 B), pattern head + zero-fill
   tail + 0xFF overrun canary.
5. DELETE, UNMOUNT → REMOUNT again: LIST is back to the image's four
   and STAT on `persist.bin` answers the bounded ERR — the tombstone
   persisted, not just the live table.
6. RECREATE edge: CREATE `persist.bin` at byte_len 256 succeeds as a
   fresh tail entry (same abandoned LBA — the create's zero-fill clears
   the deleted file's pattern tail at [48..96)). STAT reports the NEW
   length, the readback stream is bounded by it (`received == 288` =
   6 chunks for 256 B — a stale 512 B entry would stream 528), the
   extent reads the new pattern head + zeros. Closing DELETE + LIST +
   STAT-miss leave the image at its four-entry ground truth.

New ordered markers appended at the END of the storage-d2 list in
tools/ci-boot-smoke.ps1 (the existing 34-marker chain is byte-identical):

- `[D3] client persisted create: PASS files=5 bytes=512`
- `[D3] client persisted tombstone: PASS files=4 miss=err`
- `[D3] client persisted recreate: PASS bytes=256 files=4`

## Host coverage (kernel/tests/r01a-host/src/d3_mount_chain.rs)

Six new tests (40 → 46) drive the PRODUCTION `BlockVfsTransport` (via a
new `veridian-vfs-proto` path dependency — the same crate vfs_server
consumes) over a shared in-memory VRD1FS sector store; each `mount()`
is a real `BlockVfsTransport::new` sector-0 re-probe, the host stand-in
for UNMOUNT → REMOUNT:

- `created_entry_round_trips_through_the_persisted_superblock` — minted
  entry's name/byte_len/lba/writable ride the persisted superblock
  (slot-4 record + mask bit 4 verified byte-exact).
- `created_file_payload_survives_unmount_remount` — 96 B pattern +
  zero-fill tail read back on the new mount; declared length bounds EOF.
- `deleted_entry_stays_deleted_across_remount` — shrunk `entry_count`
  persists; vacated record reads zero; abandoned extent retains stale
  bytes (delete abandons, create's zero-fill is the hygiene).
- `recreate_same_name_after_delete_mints_a_fresh_tail_entry` — same
  name at 256 B: tail index, new length bounds the read (256, not 512),
  fresh extent fully zero-filled over the victim's old sector.
- `recreate_on_a_fresh_mount_sees_the_persisted_tail` — full
  create → remount → delete → remount → recreate@256 → remount chain.
- `mutation_requests_stay_gated_across_the_unmount_cycle` — MountGate
  mirror: CREATE/DELETE between UNMOUNT and REMOUNT answer clean ERR.

## Bug watch result

`persist_entries` + the remount probe round-trip created entries and
tombstones correctly — no transport fix was needed. The persisted
candidate commits BEFORE the live table on both create and delete, so a
fresh probe sees exactly the last committed table.

## Transcripts

- `host-d3-mount-chain-persist.txt` — `cargo test ... d3_mount_chain`
  (46 passed).
- `cargo-check-persist.txt` — virtio-blk-driver --features storage-d1 and
  vfs_server `cargo check` for x86_64-unknown-none.
- `storage-d2-persist-gate.txt` — `ci-boot-smoke.ps1 -Profile storage-d2`
  verdict: PASS, all 37 ordered markers observed (QEMU present at
  `C:\Program Files\qemu\qemu-system-x86_64.exe`).
- `storage-d2-persist-excerpt.txt` — serial excerpt of the new phase.
