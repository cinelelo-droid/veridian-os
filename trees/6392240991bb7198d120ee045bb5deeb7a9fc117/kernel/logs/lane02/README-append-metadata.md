# Lane-02 round-2 evidence — grow-append, `stat`, `df`, and `echo >`/`>>`

Scope: end-to-end append and file/volume metadata over the same
mounted VRD1FS/D3 chain round-1's file verbs already ride
(shell → spawn-srv → vfs client leg → D3 wire → vfs_server →
`BlockVfsTransport` → virtio-blk image). The honest design pivot of
the round: **VRD1FS has no handle-level length mutation** — the entry's
declared `byte_len` is simultaneously the visible size and the write
ceiling, and `send_write` refuses any write ending past it
(`README-semantics-ops.md` pin 1). So append could NOT be implemented
as "STAT len → WRITE at offset len": that write would refuse NoSpace
at the old end byte-exactly. Append is therefore a **name-addressed
table mutation** in the CREATE/DELETE family, not a handle-offset
trick and not a format-breaking reinterpretation.

## Append mechanism: dedicated grow op (D3_VFS_APPEND = 0x4D)

Wire flow mirrors the write stream:

1. client stages the payload with `D3_VFS_WCHUNK` messages (shared
   2048-byte stage, 48 bytes per chunk — identical coverage
   discipline; a dropped chunk dooms the commit, never smears bytes);
2. commit `[D3_VFS_APPEND, name0..name3, len]` (the CREATE word shape);
3. `BlockVfsTransport::append_entry` GROWS the entry's declared
   `byte_len` by `len`, lands the payload in the grown span FIRST
   (boundary-sector RMW + interior direct writes via the shared
   `write_span`), persists the candidate superblock through the
   provider, then commits the live table — the CREATE ordering, so a
   device failure can only scorch unclaimed space, fail-closed;
4. tagged reply `[D3_VFS_APPEND, 1, new_byte_len, file_type, writable,
   0, 0, 0]` reports the grown entry; every refusal is a clean
   `D3_OP_ERR`.

Grow constraints (all checked before a byte moves): writable mask bit
(`ReadOnly`), `byte_len + len <= D1_CREATE_MAX_BYTES` = 2048
(`FileTooLarge`), the grown extent must not intersect another live
entry's extent — under monotone tail allocation only the tail-most
entry (or one growing into a delete-abandoned gap) can grow
(`NoSpace`) — and, when the superblock records a nonzero
`total_sectors`, the grown extent must fit inside it (`NoSpace`).
A zero-length append is a metadata no-op success. Live handles are
untouched: read/write re-resolve `entries[open.entry]` per op, so an
open handle observes the grown `byte_len` (POSIX append visibility)
and its write ceiling moves with it.

## Format extension (bounded, backward-compatible)

One new superblock field: `total_sectors` (u64) at offset 496
(16 + 6×80 — the byte right after the six directory entries). The
mount probe now zero-checks the pre-field unused tail and the 8-byte
reserved tail at 504..512, and parses 496..504. A pre-extension image
carries 0 there → "capacity unknown", never zero sectors. Every
`persist_entries` rebuild rewrites the field, so it cannot silently
drop. `tools/build_d1_disk.py` now stamps
`IMAGE_SIZE / SECTOR_SIZE` = 16384. Open-flag semantics are unchanged:
`send_open` still rejects CREATE/TRUNC/APPEND bits at the format
level — the named `append_entry` table op is the only growth path.

## Metadata ops

- `D3_VFS_STAT` reply word5 now carries the live open-handle count on
  the entry (`stat_name_full` → `(byte_len, writable, open_handles)`).
  The field was reserved-zero before, so a pre-extension server can
  never over-report.
- `D3_VFS_VSTAT` (0x4E) — volume probe for `df`/`vfsfree`: replies
  `[VSTAT, entry_count, tail_lba, file_bytes, total_sectors,
  open_handles, 0, 0]`. `tail_lba` is the allocation high-water
  (lowest unallocated LBA); the format has no free-space map, so
  delete-abandoned extents stay inside it — an honest "allocated"
  bound, never a fabricated free-space map.

## New shell surface (spawn-srv ops 13/14/15)

- `append NAME <data>` — grow-append; a name miss delegates to the
  write path's auto-create (POSIX `>>` create convention; VRD1FS has
  no zero-length entries, so the created entry declares the payload
  length outright).
- `echo TXT > NAME` — overwrite redirect (offset-0 rewrite,
  `SPAWN_OP_VFS_WRITE`).
- `echo TXT >> NAME` — append redirect (`SPAWN_OP_VFS_APPEND`);
  creates a missing file.
- `stat NAME` — `stat 'name': size=N type=file writable=B open=N`.
- `df` / `vfsfree` — entries/handles/file_bytes, allocated tail,
  capacity and free tail (or "capacity unknown" on a 0 field).
- `write NAME` semantics unchanged (offset-0 rewrite; the create-on-
  miss path preserved). TAB completion covers `append`/`stat`.

Wire packing for write/append is shared: word1 =
`name_len | payload_len<<32`, words[2..8) = name+payload, bounded 48
bytes total — a flat `name+data <= 48` gate covers both.

## Gate anchors (storage-d2-shell, ExtraShellSteps)

Deterministic chain after the shared battery:

```
touch ci.txt 10            -> created
write ci.txt CI-DATA-01    -> bytes at offset 0
append ci.txt -R2          -> bytes appended
cat ci.txt                 -> CI-DATA-01-R2        (byte-exact, 13 B)
echo R3 >> ci.txt          -> echo >>
cat ci.txt                 -> CI-DATA-01-R2R3      (byte-exact, 15 B)
echo OW > ci.txt           -> echo ->
cat ci.txt                 -> OW-DATA-01-R2R3      (overwrite keeps tail)
stat ci.txt                -> size=15 type=file writable=1
df                         -> capacity: 16384      (recorded extent)
```

Anchors are placed so the echoed command text can never self-match.

## Host coverage (kernel/tests/r01a-host, d3_mount_chain)

11 new tests against the PRODUCTION `BlockVfsTransport` over the
shared in-memory sector store + the wire-shape mirrors:

- `append_grows_the_declared_length_and_lands_at_the_old_end` —
  512 B seed + 100 B append → byte_len 612, head byte-exact, payload
  at the old end, EOF moved.
- `append_offset_math_is_the_old_byte_len_not_a_sector_boundary` —
  consecutive appends land at byte_len exactly, never sector-aligned.
- `append_refuses_past_the_file_bound_and_a_neighbors_extent` —
  NoSpace into a live neighbour, FileTooLarge past 2048, boundary
  commit at exactly 2048.
- `append_refuses_readonly_and_missing_names` — ReadOnly /
  NotFound, table untouched.
- `appended_growth_persists_through_remount_and_handles_see_it` —
  grown byte_len survives a real remount re-probe; a WRITE handle's
  ceiling moves to the grown bound.
- `stat_reports_the_live_open_handle_count` — 0/1/2 across
  open/close, no cross-entry leakage.
- `volume_stat_reports_tail_allocation_and_recorded_capacity` —
  tail high-water, file_bytes, 0-sentinel pre-extension, recorded
  capacity after seeding the field.
- `append_grow_moves_the_tail_high_water` — a 513th byte claims a
  second sector.
- `append_commit_wire_shape_mirrors_the_stage_gate` — coverage gate +
  the `out[2] < 6` length gate, len at word5.
- `vstat_reply_fields_decode_on_the_stat_word_shape` — tagged reply
  fields, 0-capacity sentinel.
- (plus the contract's op-distinctness test including both new ops.)

## Limitations (honest)

- Growth is tail-ward only: only the tail-most entry (or a grow into
  a delete-abandoned gap) can extend — interior files report
  `NoSpace`. There is still no relocate or free-space reclaim;
  `df`'s "free tail" is capacity minus the allocation high-water,
  not a free-space map.
- `byte_len` still cannot shrink — no truncate exists.
- File cap stays 2048 B (`D1_CREATE_MAX_BYTES`, the stage geometry),
  name+payload stays 48 B on the spawn wire.
- `echo >`/`>>` is line-oriented shell sugar — no quoting; the first
  `>` opens the operator.
- `>>`/append on a missing file creates it declared to the payload
  length (POSIX create; there is no zero-length-entry path).
- Open-flag APPEND (0x0020) remains a format-level `ReadOnly`
  rejection at `send_open` — append is only the named table op.
