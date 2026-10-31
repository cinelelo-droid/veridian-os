# Lane-02 round-3 evidence — `cp`, `mv`, and the flat-format `mkdir`/`rmdir` refusal

Scope: the next honest storage gap on the same mounted VRD1FS/D3
chain (shell → spawn-srv → vfs client leg → D3 wire → vfs_server →
`BlockVfsTransport` → virtio-blk image). Three verbs, two mechanisms,
one documented refusal:

- `cp SRC DST` — a **client-side** composition over the stock wire
  ops. There is no format copy op and none was added: the spawn
  service STATs the source (miss → NOT_FOUND, over the stage bound →
  TOO_BIG), refuses an existing destination outright (VFS_EXISTS —
  the flat layout has no truncate/replace, so an in-place overwrite
  could keep stale tail bytes), then OPEN(READ)s the source end-to-
  end into the shared `VFS_IO_BUF`, CREATEs the destination at the
  source's declared length, and WRITEs the staged bytes back. The dst
  extent is real tail allocation — a copy legitimately consumes
  space. A mid-flight failure can leave a minted-but-zero-filled dst
  entry: declared length committed, payload refused — `ls`/`stat`
  report it honestly, `rm` removes it.

- `mv SRC DST` — a **format-level** metadata op, new D3 wire op
  `D3_VFS_RENAME = 0x4F`. The VRD1FS entry carries its name inline in
  the superblock's 80-byte record, so a rename is a pure metadata
  rewrite: `BlockVfsTransport::rename_entry` rewrites the name field
  in the candidate table, persists the superblock through the
  provider BEFORE the live table commits (the CREATE/DELETE/APPEND
  ordering), then swaps in the candidate. No extent moves, no handle
  re-index (the slot index is stable, so a live handle keeps reading
  its own file — POSIX rename-over-open semantics, no busy gate), and
  monotone tail allocation is untouched — nothing consumed, nothing
  abandoned, which a copy+delete emulation could never honestly claim
  (the abandoned source extent would stay inside the high-water
  forever).

- `mkdir`/`rmdir` — a **documented refusal**, not an op. VRD1FS is a
  flat, fixed six-entry layout: the record carries
  {name, lba_start, byte_len, writable}, there is no directory node
  type, and the mount probe rejects `/` inside a name outright.
  Nothing to mint, so the shell refuses with the reason printed:
  `VRD1FS is a flat layout - no directories`. No directory-listing
  gate step exists — directories are not real.

## Wire shapes

Spawn-srv pair ops (shell → service, 8-word messages):

- `SPAWN_OP_VFS_COPY = 16`, `SPAWN_OP_VFS_RENAME = 17`. Request
  packing: word1 = `src_len | dst_len<<32`, words 2..8 carry the flat
  `src ++ dst` byte region — the same 48-byte name+payload shape
  SPAWN_OP_VFS_WRITE uses, so `src_len + dst_len <= 48` and both names
  pass the printable-name rule ([A-Za-z0-9_.-], no leading '.',
  <=32 bytes each). Empty halves, over-limit spans, illegal bytes,
  and src==dst all refuse at decode.

`cp` leg (all stock ops): STAT src → STAT dst (must miss) →
OPEN(READ) src → chunk stream → CLOSE → CREATE dst at src's declared
length → OPEN(WRITE) dst → WCHUNK stage → WRITE commit → CLOSE.

`mv` leg: WCHUNK stage carrying the raw destination name (one chunk
carries the 32-byte wire bound whole), then the commit
`[D3_VFS_RENAME, src_name0..3, dst_len]` — the CREATE/APPEND word
shape. The serve arm gates `out[2] < 6` (received length), requires
`1 <= len <= 32 <= staged` — the 32-byte ServiceName bound, because a
longer commit would mint a name no name-addressed op could ever reach
again — then calls `rename_entry`. Success replies the tagged
`[D3_VFS_RENAME, 1, byte_len, file_type, writable, 0, 0, 0]` (the
STAT reply shape on the RENAMED entry); every refusal is a clean
`D3_OP_ERR`, and the svc attributes post-facto (STAT src → NOT_FOUND,
STAT dst → VFS_EXISTS) exactly like the delete path.

## Shell surface

```
cp SRC DST    -> "cp: 'SRC' -> 'DST'" on success
mv SRC DST    -> "mv: 'SRC' -> 'DST'" on success
mkdir|rmdir   -> "VRD1FS is a flat layout - no directories"
```

Refusals print verb-prefixed reasons: invalid name, same source and
destination, `src+dst` over the 48-byte wire limit, source not found,
destination already exists, source over the 2048-byte stage bound,
vfs service unavailable, generic vfs refusal. TAB completion lists
`cp`/`mv` as file-argument verbs; `help cp`/`help mv`/`help mkdir`
document semantics and the flat-layout refusal.

## Host coverage

`veridian-vfs-proto` crate tests (crate copied outside the worktree
to escape the build-std lang-item clash, `cargo test --release
block_transport`): **29 passed / 0 failed** — 3 new rename tests:

- `rename_rewrites_only_the_name_and_persists_the_candidate` — slot,
  lba, byte_len, writable all kept; persisted superblock carries the
  new name at the same slot; extent bytes untouched.
- `rename_rejects_collision_miss_and_bad_names_before_any_persist` —
  AlreadyExists (including self-rename: the destination resolves to
  the source itself), NotFound, empty/'/'-carrying/non-ASCII/
  over-long names — every refusal before any sector moves.
- `rename_failure_on_the_device_commit_stays_uncommitted` — the LBA-0
  write failing leaves live table and device in agreement on the OLD
  name.

`kernel/tests/r01a-host` d3_mount_chain (`cargo +stable test
--release d3_mount_chain` from a neutral dir): **75 passed /
0 failed** (was 69; +6):

- `rename_rewrites_the_inline_name_and_persists_across_a_remount` —
  rename, byte-exact readback of the same extent under the new name,
  persisted sector-0 slot, REMOUNT re-probe.
- `rename_moves_no_extent_and_no_tail_water` — volume_stat identical
  around the op; the multi-sector victim's persisted LBA start
  untouched.
- `rename_to_an_existing_name_is_refused_and_the_table_is_untouched`
  — AlreadyExists/self-rename/NotFound/'/'-carrying, live listing and
  remount both show the seed table.
- `rename_preserves_an_open_handles_stable_slot` — a live READ handle
  opened on the old name still streams the same extent after rename;
  the open-handle count follows the entry to its new name.
- `rename_commit_wire_shape_mirrors_the_stage_gate` — coverage
  discipline: `1 <= len <= 32 <= staged`; a dropped byte dooms the
  commit; `out[2] < 6` refuses before decode; the word0 echo can
  never alias DONE/ERR.
- `rename_packing_on_the_spawn_wire_is_src_then_dst_flat` — the
  word1 `src_len|dst_len<<32` + 48-byte flat-region packing the shell
  and svc decode agree on.
- (plus the contract's op-distinctness test extended with
  D3_VFS_RENAME.)

## Gate anchors (storage-d2-shell, ExtraShellSteps)

Appended to the r4 chain (ci.txt holds `OW-DATA-01-R2R3`, 15 B):

```
cp ci.txt ci2.txt   -> cp: 'ci.txt' -> 'ci2.txt'
cat ci2.txt         -> OW-DATA-01-R2R3        (byte-exact cp readback)
mv ci2.txt ci3.txt  -> mv: 'ci2.txt' -> 'ci3.txt'
cat ci3.txt         -> OW-DATA-01-R2R3        (same bytes, new name)
stat ci2.txt        -> stat: 'ci2.txt' not found   (src absent)
mkdir sub           -> VRD1FS is a flat layout - no directories
rmdir sub           -> VRD1FS is a flat layout - no directories
rm ci3.txt          -> removed
rm ci.txt           -> removed
```

Markers are placed so the echoed command text can never self-match
(the arrow + quotes in the cp/mv success echoes, 'not found',
'no directories').

## Limitations (honest)

- `cp` refuses an existing destination — no POSIX overwrite (the flat
  layout has no replace; the refusal is byte-honest). A failed copy
  can leave a zero-filled dst entry of the declared length — visible
  via `ls`/`stat`, removable via `rm`.
- `mv` cannot overwrite either (destination-present → AlreadyExists);
  self-rename refuses through the same gate.
- Names stay inside the 32-byte wire bound (ServiceName), src+dst
  inside 48 bytes on the spawn pair op; copy sources bounded by the
  2048-byte stage (larger files refuse TOO_BIG rather than silently
  truncating).
- `mkdir`/`rmdir` are shell refusals — no directory node type exists;
  paths with `/` never reach the format (name validation rejects).
- `cp` copies data only — there are no timestamps/permissions to
  carry; the dst mints at the writable mask's tail bit.
- Pre-existing display-count defects at the integration tip (not
  introduced here): a handful of `shell_write_str` byte counts in
  `help write|append|stat|df`, `dmesg`, `uptime`, `tasks`, and the
  `echo >` usage line disagree with their literal lengths by a byte
  or two — truncated or garbage tail output on those paths, cosmetic,
  left as-found.

## Runtime findings uncovered while gating (fixed in this round)

Three pre-existing/latent defects surfaced on the way to clean shell
evidence; each was root-caused against the serial log and fixed here
because they blocked ANY shell-vfs observation:

1. **Interactive-thread stack guard overflow.** The console and shell
   threads ran on the kernel's auto-provisioned single 4 KiB stack
   page + guard (`tcb_configure(stack_top=0)`). The deepest shell
   chain (`shell_main -> execute_command -> shell_dmesg ->
   shell_syscall`) overflowed the guard twice under the scripted
   battery — deterministic ring-3 #PF with `fault_addr == RSP`,
   thread parked, console c2p drain wedged behind it. Both threads
   now get explicit 8-page (32 KiB) stacks mapped into their own
   VSpaces before configure — the spawn-srv 64 KiB precedent — at
   `CON_STACK_VADDR`/`SHELL_STACK_VADDR` 0x9800_0000, slots
   2150..2157 and 2160..2167; the page below each stack stays
   unmapped as the natural guard.

2. **Cross-lane CSpace-slot collision (deterministic).**
   `CPTR_SPAWN_VFS_ENDPOINT` was 2120 — the same slot lane-05's
   `CPTR_GCP_STACK_FRAME_BASE` (16 pages, 2120..2135) already claims
   in `init/src/gcp_agent.rs`. Whichever subsystem minted first won:
   this boot the gcp stack took 2120 and every lazy `vfs_connect`
   mint bounced off `SYS_RETYPE: destination slot already occupied`
   — vfs unreachable all boot, `ls` silently served initramfs. The
   session endpoint is renumbered to 2140 (the 2136..2149 gap) and
   minted EAGERLY beside the spawn-srv stack frames so a kernel
   first-fit IPC-cap deposit (lowest free slot >= 16) can never claim
   it either; `vfs_connect`'s lazy mint remains as fallback.

3. **vfs_server shared-endpoint consumption (documented, not
   fixed).** The server's provider-read loop recvs on
   `CHILD_CSPACE_SELF_ENDPOINT_SLOT` — the same endpoint that serves
   client requests. A client op arriving while a REMOUNT waits on
   blk-provider chunks is consumed by the wrong recv loop
   (`[VFS] range bad op=`), fails the remount, and leaves the server
   UNMOUNTED for the rest of the boot. Trigger window: the virtio-blk
   driver's lane-08 self-test (12 churn cycles + persistence
   remounts) owns the mount for the first minutes of boot. Mitigation
   here is gate-side: the row's first storage step now carries a
   `@@delete-busy` Ready gate (new `cmd=>expected@@ready` syntax in
   `-ExtraShellSteps`, 30 s grace) so no verb can land inside a
   self-test remount window. The end-to-end fix (a dedicated
   provider-reply endpoint) belongs to the vfs_server owner lane.

## QEMU evidence

`target/ci-manual/vfs-shell-drive.py` (scratch driver, socket
chardev + send-anchored matching, skips the 103-step battery):
**30/31 steps PASS** against the storage-d1 image — including every
new verb live:

- `ls` -> `vfs contents (4 entries)` (real mounted listing)
- `cp ci.txt ci2.txt` -> `cp: 'ci.txt' -> 'ci2.txt'` (w0=16,
  SPAWN_OP_VFS_COPY; create ok on svc leg)
- `cat ci2.txt` -> `OW-DATA-01-R2R3` (byte-exact readback)
- `mv ci2.txt ci3.txt` -> `mv: 'ci2.txt' -> 'ci3.txt'` (w0=17,
  `[D3] vfs server: rename ok`)
- `cat ci3.txt` -> `OW-DATA-01-R2R3` (same bytes, new name)
- `stat ci2.txt` -> `stat: 'ci2.txt' not found` (source gone -
  native rename, not copy+delete)
- `mkdir sub` / `rmdir sub` -> `VRD1FS is a flat layout - no
  directories`
- `rm ci3.txt`, `rm ci.txt`, trailing `cat` miss — cleanup chain ok.

The single FAIL is a driver-side matcher race on the trailing
`rm ci.txt` not-found step — the serial log shows the correct
`rm: 'ci.txt' not found` response; the send-anchored window missed
it. Serial: `target/ci-manual/vfs-shell-storage.serial.log`
(excerpt: `storage-d2-shell-verbs-excerpt.txt`).

The official `storage-d2-shell` profile row (advisory): 42/42 boot
markers pass; the shared 103-step battery previously wedged at
step 55 (`run hello foo bar`) when `llm_agent`'s 2.4e12-cycle
bench flood starved the console's trailing-prompt matcher — no
guest fault. With the stack + slot fixes the guest side is healthy;
the row verdict depends on the battery's scheduling luck, which is
why it stays Advisory. See `storage-d2-shell-gate.txt`.

## Evidence files

- `storage-d2-shell-gate.txt` — the scripted storage-d2-shell run.
- `storage-d2-shell-verbs-excerpt.txt` — manual driver transcript,
  all new verbs.
- `host-d3-mount-chain-rename.txt` — the 75-test d3_mount_chain run.
- `vfs-core-block-transport-r3.txt` — the 29-test crate subset.
