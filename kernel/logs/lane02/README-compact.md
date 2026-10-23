# Lane-02 round-7 evidence — `compact` (sector reclaim)

Scope: close the last honest gap on the mounted VRD1FS/D3 chain
(shell → spawn-srv → vfs client leg → D3 wire → vfs_server →
`BlockVfsTransport` → virtio-blk image). The free-map-less layout
leaks every sector a mutation abandons:

- `rm NAME` — DELETE compacts the directory table but abandons the
  victim's extent inside the allocation high-water.
- `mv SRC DST` with REPLACE — rename-over removes the victim entry;
  its extent is abandoned the same way.
- rewrite/truncate shrink — `D3_VFS_TRUNCATE` resizes `byte_len` in
  place; the released tail sectors stay under the high-water.
- append/rewrite grow into a delete-abandoned gap is the only reuse
  the old format could express, and only adjacent to the tail.

Until this round `df` reported the allocation high-water climbing
forever — freed sectors never returned to any pool.

## Design decision: repack-compact, not a persisted bitmap

Two options were on the table; the on-disk format decides:

- **Free-sector bitmap in the superblock — rejected.** The sector-0
  layout is fully allocated: 8 B magic + entry count + writable mask,
  six 80-byte entries at offset 16, `total_sectors` extension at
  496, and only 8 reserved bytes at 504. A bitmap for the 16384-
  sector D1 image needs 2 KiB — it cannot live in sector 0 without a
  format break, and a second map sector means every allocate/free
  op needs a *two-sector atomic commit* the single-sector ordering
  cannot express. Worse, every abandoning op (delete, rename-over,
  shrink) would have to journal map+table together — a crash between
  them leaks sectors anyway, which is the very problem reclaim
  solves.

- **Compact pass — chosen.** `BlockVfsTransport::compact_layout`
  repacks every live extent contiguously from LBA 1 through the free
  tail as bounce space, then persists the packed table. No format
  change: the high-water is *derived* from the table, so dropping it
  IS the reclaim — `next_free_lba` recomputes the packed end, the
  freed span rejoins the allocatable pool immediately, the next
  create/grow reuses it (with the mint's existing zero-fill clearing
  stale bytes), and `df`'s tail accounting reports it. "Truncating
  the image tail" on a fixed-size block device = the high-water
  drop; the device itself does not shrink.

## Method — two-phase move, every persisted superblock mountable

Crash-safe ordering carried to a multi-sector move:

1. **Bounce**: copy each live extent into the free tail
   `[old_tail, old_tail + live)`, packed in table order. Every write
   lands in space the on-disk superblock has never allocated — a
   crash or device failure scorches only free sectors.
2. **Persist + commit** the bounce candidate (`lba_start` → bounce
   positions). Device and mounted table now agree on the bounce
   layout — a complete filesystem already.
3. **Pack**: copy the contiguous bounce span down to `[1,
   1 + live)` — writes land only on the OLD extents, dead under the
   persisted bounce table; the live bounce data is disjoint and
   untouched.
4. **Persist + commit** the final candidate (`lba_start` → packed
   positions inside the same entry slots).

A crash in any phase lands on a self-consistent superblock (old,
bounce, or final); the only residual window is a torn sector-0
write — the single-sector atomicity every mutation already rests
on. A device failure inside steps 3–4 reports `IoError` honestly
with both sides on the valid bounce layout — the op is re-runnable.

Rejections all land before a sector moves: an already-packed layout
is a no-op `Ok((tail, 0))` — never a fabricated reclaim — and a
bounce that cannot fit the recorded `total_sectors` is `NoSpace`.
A pre-extension image (`total_sectors == 0`) cannot pre-prove the
bounce fits: the pass proceeds and lets the writer bound it — an
overrun fails a bounce copy while only free sectors were touched,
fail-closed.

Live handles are unaffected: they pin table slots and re-resolve
`entries[open.entry]` per op (the rename discipline) — only
`lba_start` fields change. No busy gate needed.

## Wire shapes

- `D3_VFS_COMPACT = 0x51` — request `words [op]`, no operands.
- Tagged reply `[D3_VFS_COMPACT, 1, new_tail_lba, reclaimed_sectors,
  entry_count, 0, 0, 0]` — word0 echoes the op so the payload never
  aliases `D3_OP_ERR`/`D3_OP_DONE`. `reclaimed` is the drop in the
  allocation high-water (0 on an already-packed layout).
- Refusals: `D3_OP_ERR` on the wire (unmounted, bounce-space, or
  device failure) → the spawn-srv handler disambiguates with a
  VSTAT probe: mounted = the pass refused (`compact: refused (bounce
  space or device error)`), unmounted = the mount gate answered
  (`compact: refused (volume not mounted)`). No `vfs` binding at
  all answers VFS_UNAVAILABLE. Typed refusal at every layer — never
  a hang, never a silent success.
- `SPAWN_OP_VFS_COMPACT = 18` — svc reply renders
  `vfs compact: entries=E tail O -> N sectors, reclaimed R (B B)`.

## Host evidence (r01a-host `d3_mount_chain`: 85 → 95)

- `compact_request_wire_shape_is_the_bare_op_and_reply_is_tagged`
- `compact_fails_closed_while_unmounted`
- `compact_reclaims_the_delete_abandoned_gap` (df tail 6→5, mint
  lands inside the reclaimed span, persisted lbas verified)
- `compact_reclaims_a_rename_over_victims_extent`
- `compact_reclaims_a_rewrite_shrinks_released_sectors` (tail 11→8)
- `compact_reports_the_no_op_when_the_layout_is_packed` (tail,0)
- `compact_refuses_when_the_bounce_cannot_fit_the_recorded_extent`
  (NoSpace before a sector moves)
- `compact_keeps_a_live_handle_on_the_moved_extent`
- `compact_then_remount_serves_the_packed_layout_byte_exact`
- `compact_pack_failure_leaves_a_mountable_consistent_volume`
  (one-shot device fault inside the pack phase → remountable bounce
  layout, byte-exact reads)

Transport unit tests (+8): the interior-gap reclaim, the no-op, the
bounce NoSpace refusal, bounce-phase failure leaving the old layout,
pack-phase failure leaving a remountable bounce state + re-run
success, live-handle byte streams, remount + reclaimed-span reuse,
and the rewrite-shrink abandonment reclaim.

## Limitations / tradeoffs

- **Copy cost**: every live sector crosses the device twice (bounce
  out, pack back) — O(live data), not O(volume). On the 8 MiB D1
  image with ≤6 files of ≤2 KiB the bound is trivially small; on a
  larger image this is the price of having no free map.
- **Crash window**: a torn sector-0 write is unrecoverable — the
  same single-sector atomicity every VRD1FS mutation already rests
  on (the format has no journal). Every *completed* persist leaves a
  mountable layout.
- **Bounce space**: the pass needs a free tail ≥ total live
  sectors. A nearly-full volume refuses (`NoSpace`) rather than
  risk partial moves; `total_sectors == 0` images let the writer
  bound it (still fail-closed before live data moves).
- **Stale bytes**: reclaimed sectors keep stale content until a
  mint/grow's zero-fill or payload overwrites them — unreachable by
  name by construction (the same state abandoned extents already
  held inside the high-water).
- **Tail-only reclaim on `rm`**: deleting the tail-most entry drops
  the high-water immediately (next_free_lba recomputes) — compact
  only owes the INTERIOR gaps. The QEMU gate deletes ci.txt before
  ci3.txt for exactly this reason.
