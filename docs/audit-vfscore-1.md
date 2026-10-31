# audit-vfscore-1 — the 33rd external audit cycle (veridian-vfs-core spine)

**Engagement:** lane `audit/vfscore-1`, the 33rd external adversarial
audit cycle for VeridianOS — the **first-ever dedicated cycle on
`crates/veridian-vfs-core`** (45,574 LoC / 16 files — the shared VFS
spine that tmpfs, vfs_server, blk, and every file-touching client ride:
`path.rs` canonicalisation, `namespace.rs`/`mount.rs` resolution +
provider routing, `fd_table.rs` client descriptor state machine,
`security.rs` rights/DAC/delivery/delegation machinery, `ipc.rs` wire
messages + per-request validators, `memory.rs` mock process address
space, the three transports (`block_transport`, `inprocess_transport`,
`mock_transport`), `fs_mock.rs` the in-memory flat filesystem, and the
`server.rs`/`client.rs` serve+consume pair (server.rs alone is 19,195
lines of two-phase prepare/commit offer machinery). Every prior audit
cycled a leaf cluster; this one reads the shared layer UNDER them —
verified-clean siblings (tmpfs/vfs_server wire bounds, shell
flag-refusals) all call INTO this crate, so any bound looser than the
leaf contract makes the leaf contract vacuous.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`bc9f9239`. Branch `audit/vfscore-1`. All file:line cites are at
`bc9f9239`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_vfscore_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — a process
holding a live vfs session issuing crafted wire shapes (pathological
`PathRef`/`BufferRef`, sentinel `delivery_id=0`, out-of-alphabet
result/flags, `..`-heavy spellings, seek-past-EOF then readdir), plus
the API-level adversary on the internal surface (register/unregister
orderings, namespace churn, mount stacking, driver-handle leaks through
error paths). Boundary: other processes' fds/deliveries, the provider
registries' finite pools, the mock filesystem's node/data slots.

**Method:** adversarial+fidelity, read-only on source (the lane authors
report + host pins + ledger row + sidecar only). All 16 files' production
code walked end-to-end; class sweep (`as` truncations, `wrapping_`/
`saturating_`, `unwrap`/`expect`, `let _ =`, sentinel consts, derived
`PartialEq` on padded structs) run crate-wide after the per-file pass.

**Verdict: `findings-filed`** — 0 critical, **4 major**, **13 minor**,
**3 notes**. The record moves to
`audit: cycle delivered — findings-filed (0c/4M/13m/3n)`.

---

## A. Surfaces table

| surface | anchors (file:line) | verdict |
|---|---|---|
| `path.rs` — NormalizedPath, `normalize_path_bytes` :323, `starts_with` :237, `strip_prefix` :256, `parent` :189, `validate_path_ref_meta` :288 | derived `PartialEq` over `{len,buf}` (stale-tail inequality); byte-slice strip after component-compare | **findings-filed** (F-VFSCORE-1-6, F-VFSCORE-1-7, F-VFSCORE-1-12's dead meta-gate) — 128-comp/4096B/255B-per-comp bounds hold; `..` rewind is arithmetic, not byte-clearing |
| `namespace.rs` — `NamespaceTable`/`NamespaceView`, `create_namespace` :338, `remove_namespace` :364, `resolve`/`resolve_with` | view-level `remove_mount` frees (:183 `let _ = registry.free`) but table-level `remove_namespace` never does | **findings-filed** (F-VFSCORE-1-2 registry-slot leak, F-VFSCORE-1-20 id-mint policy) |
| `mount.rs` — `MountFlags` :40, `MountTable` :178/:216, `MountRegistry` :383/:415/:445, `resolve` :273/`resolve_with` :445 | `MountResolution` :102-109 carries `{mount_id, driver_id, suffix}` — no flags field | **findings-filed** (F-VFSCORE-1-1 READ_ONLY dead, F-VFSCORE-1-9 stacking + phantom ids) |
| `fd_table.rs` — `FdSlot` 7-state machine, `set` :477, `close` :498, `allocate` :512, `len` :550, `iter` :623, two-phase prepare/commit | `len()` counts 6 busy states; `get`/`iter` expose only Occupied\|CopyOfferUncertain | **findings-filed** (F-VFSCORE-1-10 surface hazards) — the two-phase offer/claim/resolve machinery itself is disciplined (PreparedFd* tokens, debug_assert invariants) |
| `security.rs` — `VfsRights`/`try_from_raw`/`validate_delegable_rights`, `check_access` :1098, `required_dac_bit` :1050, `compute_granted_open_rights` :1171, context/delivery/delegation tables | capability filter → DAC class → shifted bit; BYPASS_DAC is an AND-gate not a grant | **findings-filed** (F-VFSCORE-1-11 fail-open catch-all + doc-drift) — rights narrowing on delegation IS enforced (server.rs:2513/:2717/:2889 `granted_rights.contains(requested)`) |
| `ipc.rs` — `VfsMessageHeader`/`VfsReplyHeader` :231/:339, `VfsDirEntry` :486/:506, per-request `validate()` :702-1441, delivery wire structs :1097-1441 | every request/response has a `validate`; census is uneven | **findings-filed** (F-VFSCORE-1-12 census gaps, F-VFSCORE-1-13 result-code success-acceptance) — opcode alphabet 1..=18 total, payload_size ≤65536 gated |
| `memory.rs` — `Region::contains` :85, `MockUserMemory` `read_path` :185, `read_bytes` :242, `write_bytes` :263 | `wrapping_add` both bounds | **findings-filed** (F-VFSCORE-1-4 wrap→panic) — in-process test-harness layer only (block transport doesn't ride it) |
| `block_transport.rs` — sector mount validator, `send_open`/`send_read`/`send_write`/`send_seek`, `unsafe from_raw_parts` same-AS contract | OpenFile lacks flags → no write-intent check; seek clamps to `0..=byte_len` | **findings-filed** (F-VFSCORE-1-15 parity, F-VFSCORE-1-17 write-intent) — next_handle checked_add fail-closed; mount validator strict |
| `inprocess_transport.rs` — `send_*` over `MockUserMemory` + `VfsServer` | `send_read`/`send_write` implement ops inline — never reach `server.handle_*`/`req.validate()` | **findings-filed** (F-VFSCORE-1-14 skipped validation) — all other ops route through `handle_*` which validate |
| `mock_transport.rs` — `MockVfsTransport` echo server + `apply_invalid` injection | claim/cancel/observe/ack move-state machine | **findings-filed** (F-VFSCORE-1-16 dishonesty census) — unknown `delivery_id` claims get Ok+fresh handle; cancel never checks source pid |
| `fs_mock.rs` — `InMemoryMockFs`, `lookup`/`lookup_authorized`/`create`/`unlink`/`reclaim_node`/`rename` :762, `write_data` slot-first | node slots u16-indexed, open_count/link_count saturating | **findings-filed** (F-VFSCORE-1-6 live rename failure, F-VFSCORE-1-20 doc-table drift) — lookup_authorized Traverse walk is bounded by the 128-comp cap |
| `server.rs` — `VfsServer` (namespace/mount/driver/registry/security tables), `MockFsDriver` open :449/create :726/seek :596/readdir :640, `DriverRegistry::unregister_driver` :894, `handle_*` wire arms | every `handle_*` runs `req.validate()` first; two-phase commit machinery thorough | **findings-filed** (F-VFSCORE-1-3 missing open_node, F-VFSCORE-1-5 open-order leak, F-VFSCORE-1-8 unregister-live, F-VFSCORE-1-15 readdir truncation, F-VFSCORE-1-20 unlink guard) |
| `client.rs` — `VfsClient` op methods, `check_reply_identity` :988, `decode_open_flags` :1010, copy/move offer+claim+observe+ack flows | request_id/pid/opcode/abi verified per reply; fd state machine honest | **findings-filed** (F-VFSCORE-1-18 wire hygiene) — no server-trust gaps that let a bad reply corrupt the local table (recovery paths exist for every uncertain state) |
| `error.rs` — `VfsError`↔`VfsResultCode` codec, `is_ok`/`is_err` | `is_ok() = self.0 >= 0` | **findings-filed** (F-VFSCORE-1-13) — error alphabet itself is closed and total |
| `types.rs` — `PathRef`/`BufferRef`/`OpenFlags`/`FileMode`/`FileStat`/`SeekWhence`/id newtypes | `is_valid`/`validate` split is flags-vs-meta | **findings-filed** (F-VFSCORE-1-19 mask/repr/pad notes) |
| `lib.rs` | module doc + re-exports | **CONFORMANT** |

## B. Findings

### F-VFSCORE-1-1 (major) — `MountFlags::READ_ONLY` is minted, stored, and never consulted: every write reaches a read-only mount

`mount.rs:40` defines `MountFlags::READ_ONLY` (and `NO_EXEC`, `NO_SUID`,
`NODEV`) and `MountEntry` stores `flags`. But the resolution record
`MountResolution` (mount.rs:102-109) carries only `{mount_id, driver_id,
suffix}` — **the flags field is dropped at resolve time and never
re-attached**. There is no `flags` read on any write-path handler: the
`server.rs` `handle_write`/`handle_create`/`handle_unlink`/`handle_rmdir`/
`handle_rename` arms all dispatch on `resolution.driver_id` + `relative_path`
alone; `MockFsDriver`/`InMemoryMockFs` have no mount-context input at all.

Exploit sketch: `mount("/mnt", driver, flags=READ_ONLY)` — any subsequent
`open("/mnt/f", WRITE|CREATE)` / `write` / `unlink` succeeds exactly as on a
writable mount. The leaf contracts verified clean in audit-vfs-1 (vfs
write-trio → typed `read-only` refusal at the **server** arm) live *above*
this layer — a provider routed through vfs-core mounts has no enforcement
underneath them. The flag is dead configuration: half the security model a
mount exists to express is not implemented.

Reach bound: any consumer that mounts with READ_ONLY expecting refusal —
the mock/inprocess path writes through unconditionally. The pin asserts
`MountResolution` keeps its exact 3-field shape.

### F-VFSCORE-1-2 (major) — `remove_namespace` drops the view but never frees its `visible_mounts`: MountRegistry slot leak → cross-namespace mount exhaustion

`NamespaceView::remove_mount_at` (namespace.rs:183) correctly calls
`let _ = registry.free(mount_id)` per removed mount. But
`NamespaceTable::remove_namespace` (namespace.rs:364-372) does only
`self.slots[idx] = None` — the `NamespaceView` and its
`visible_mounts: [Option<MountId>; VFS_MAX_NAMESPACE_MOUNTS]` are dropped
**without freeing any held `MountId` in the `MountRegistry`**.

The registry (`mount.rs:383+`, `VFS_MAX_GLOBAL_MOUNTS = 64`) is global and
shared. Exploit sketch: a lifecycle loop —
`create_namespace` → `add_mount` ×16 (VFS_MAX_NAMESPACE_MOUNTS) →
`remove_namespace` — leaks 16 registry slots per iteration. Four
iterations exhaust all 64 slots; every subsequent `mount()` anywhere in
the system fails `TooManyMounts` — a cross-namespace persistent DoS from
ordinary namespace churn. The leaked entries remain resolvable-by-id
(free() was never called) yet unreachable by any live view — phantom
mounts that also inflate `mount_count()` (F-VFSCORE-1-9's census pair).

### F-VFSCORE-1-3 (major) — `MockFsDriver::create` never calls `fs.open_node`: reclaimed node under a live driver handle → stale-handle aliasing

`MockFsDriver::create` (server.rs:726-757) does `fs.create_file(path…)`
then stores `DriverHandleState{node_id,…}` — **no `fs.open_node(node_id)`**
anywhere. Compare `open` (server.rs:482 `fs.open_node(node_id)?`) and
`duplicate_handle` (:708 same). `InMemoryMockFs`'s lifetime contract is
`link_count==0 && open_count==0 → reclaim_node` (fs_mock `unlink`/`rmdir`
reclaim arms): after `create`, `open_count` stays 0.

Exploit sketch over the wire: `handle_create` → `driver.create` (handle
h1 → node N, open_count 0) → `handle_unlink(path)` → `fs.unlink` drops
the link AND `reclaim_node(N)` because open_count==0 → node slot freed
→ next `create` reuses N for an unrelated file → **h1 now silently
aliases the new file** — reads/writes through h1 hit wrong content;
`driver.close(h1)` calls `fs.close_node(N)` and decrements the *new*
file's open_count (never incremented), underflowing it — cascading
refcount corruption. A mock-layer use-after-free reachable entirely
through public wire ops (`handle_create` → `handle_unlink` → reuse →
`handle_read`/`handle_write` via the stale handle).

### F-VFSCORE-1-4 (major) — `Region::contains` wraps on both bounds: crafted PathRef/BufferRef near u64::MAX turns `read_path`/`read_bytes`/`write_bytes` into a panic

`memory.rs:85-92`:
```rust
let end = addr.wrapping_add(size as u64);
let region_end = self.ptr.wrapping_add(self.len as u64);
addr >= self.ptr && end <= region_end
```
Both comparisons are wrap-happy. For region `[0x1000,0x2000)`: choose
`addr = 0xFFFF_FFFF_FFFF_FFFF`, `size = 0x2001` — `end` wraps to
`0x2000 ≤ region_end` AND `addr ≥ ptr` → `contains` returns **true**.
Then `read_path` (memory.rs:194-195) computes
`offset = (path.ptr - region.ptr) as usize` (≈2⁶⁴) and evaluates
`region.data[offset..offset + len]` → **slice index panic**. Same shape
in `read_bytes` (:250-253) and `write_bytes` (:273-276). The intended
"out of region" answer (`InvalidPath`/`InvalidBuffer`) is bypassed into
a panic by construction.

Reach bound: `MockUserMemory` is the in-process transport's user-memory
double (inprocess_transport.rs:33/:211/:229/:284/:303/:313 — `read_path`
on every path op, `validate_buffer_access`+`read_bytes`/`write_bytes` on
read/write). A malformed `PathRef`/`BufferRef` into `InProcessVfsTransport`
panics the harness instead of returning an error — a crash primitive in
the shared test layer every provider's host tests ride. (The real wire
transport — `block_transport` — doesn't share this code path; the finding
bounds at the mock/harness layer.)

### F-VFSCORE-1-5 (minor) — `MockFsDriver::open` bumps `open_count` before the free-slot check: `TooManyOpenFilesGlobal`/`InternalError` leaks the node refcount permanently

`server.rs:459-493`: after resolving `node_id`,
`fs.open_node(node_id)?` fires at :482 — **before** the
`handles.iter().position(|h| h.is_none())` free-slot check at :484-488
and the `next_handle.checked_add(1)` at :490-493. Either failure returns
an error with the node's `open_count` already incremented — and no
compensating `close_node`. `duplicate_handle` (:698-708) does it in the
correct order (slot → checked_add → *then* `open_node`), so the file
contains both disciplines side by side.

Reach: with the driver's 128-handle table full, every `open` against an
existing node leaks +1 `open_count`; the node then survives
`unlink`/`rmdir` forever (open_count>0 defers `reclaim_node`) — a leaked
"deleted" file that also retains its data slot. Deterministic, bounded
by table exhaustion.

### F-VFSCORE-1-6 (minor) — `NormalizedPath`'s derived `PartialEq` compares the whole padded buffer: `..`-normalization residue makes equal paths unequal — live failure at `fs_mock::rename`'s self-rename shortcut

`NormalizedPath` derives `PartialEq` over `{len, buf}` (path.rs — the
struct is `{buf:[u8;4096], len:u16}`). `normalize_path_bytes` rewinds on
`..`/`//`/trailing-slash **arithmetically** (`out_pos` moves back;
already-written bytes past the new end are never cleared). So
`"/a/bb/../c"` normalizes to `"/a/c"` len=4 with `buf[4]=b'b'` residue,
while `"/a/c"` has `buf[4]=0` — semantically identical paths compare
**UNEQUAL**.

Live consequence — `fs_mock::rename` (fs_mock.rs:774):
`if old_path == new_path { return Ok(()) }` — a self-rename spelled via
a `..`-containing old path (`rename("/a/bb/../c", "/a/c")`) misses the
shortcut, falls through to `self.lookup(new_path).is_ok()` →
`AlreadyExists` — a no-op rename **fails** on the spelling. (mount.rs's
`path == &entry.mount_point` fast-path misses too — benign there since
`strip_prefix` still lands the mount.)

### F-VFSCORE-1-7 (minor) — `strip_prefix` mixes component-wise match with a byte-slice result: relative prefix on an absolute path returns a misaligned suffix

path.rs:256-274: `starts_with` is *component-wise* (`a/b` is a prefix of
`/a/b/c` — absoluteness is not part of the compare), but the strip is a
*byte* slice `&self.as_bytes()[prefix.len..]`. For `self="/a/b/c"`,
`prefix="a/b"` (relative, len 3): the byte slice cuts the middle of
`"/a/b/c"` at byte 3 → `"/c"` → slash-strip → `"c"`… while the true
component-wise remainder is `c` — the example happens to land right, but
`prefix="a"` (len 1) on `"/a/b/c"` yields `"/b/c"`→`b/c`… and inverted
spellings misalign by the leading `/`: `prefix="/a"` on relative `"a/b/c"`
slices `[2..]` = `"b/c"` — correct by accident — while the same call in the
other direction (relative prefix on absolute self) silently produces a
suffix that *looks* normalized yet skipped the leading component boundary.
Any caller mixing absolute `self` with relative `prefix` (or vice versa)
gets a well-formed **wrong** answer — normalization isn't a canonical
witness here because starts_with already lied about the structure.

### F-VFSCORE-1-8 (minor) — `unregister_driver` removes the provider without checking open handles: live OFT entries can never close

`DriverRegistry::unregister_driver` (server.rs:894-900) does
`drivers[idx]=None; fs_indices[idx]=None; pool.release(idx)` with **no
check that the driver still owns open `OpenFileTable` entries**. Every
`OpenFile` records `driver_id`; after unregister, `get_driver*_and_fs*`
returns `DriverNotFound` for `handle_read`/`handle_write`/`handle_close`/
`handle_seek`/`handle_stat` — the OFT slot is permanently stuck (close
needs the driver to decrement `open_count`), `OpenFileTable`'s
128-entry pool leaks per stranded handle, and the driver's
`DriverHandleState`s inside the dropped `MockFsDriver` leak their
`open_count` deltas into a released fs slot. Compare: `handle_rmdir`'s
mount-root `Busy` guard (:4585) shows the codebase knows the
"busy-resources refuse teardown" shape — unregister has none.

### F-VFSCORE-1-9 (minor) — mount-point duplicates stack silently and resolution is first-wins on ties; `MountRegistry::free` doesn't scrub namespace views

`MountTable::mount` (:178), `mount_at_free_slot` (:216) and
`MountRegistry::allocate` (:383) never check whether the mount-point
path is already mounted — `mount("/m", drvA)` then `mount("/m", drvB)`
both succeed. `MountTable::resolve` (:290) and
`MountRegistry::resolve_with` (:466) select on strict
`comp_count > best_count` — equal-length duplicates hit the tie case and
**the first-encountered wins**: drvB is permanently shadowed but still
consumes a registry slot (and, on free, drvB's id can be recycled while
the shadow entry still lists it).

Companion drift: `MountRegistry::free` (:415) clears the registry slot
but never scrubs any namespace's `visible_mounts` — `resolve_with` then
silently skips the dangling id (`None => continue`) while
`mount_count()` still counted it beforehand. Freed mounts keep resolving
until slot reuse overwrites them — a stale-route window by construction.

### F-VFSCORE-1-10 (minor) — `fd_table` public surface hazards: `set()` silent-drops on busy slots, `len()` counts what `iter()`/`get()` can't see, `close()` can't close in-flight fds

fd_table.rs:
- `set()` (:477-495) returns `None` on `Reserved` **and** on every move
  state (CopyOfferUncertain/MoveOfferUncertain/MovePending/MoveResolving/
  ClaimResolving) — *without storing* — and also `None` on success into a
  `Free` slot: "stored fresh" and "silently refused" are the same return.
- `len()` (:550-565) counts all six non-free states; `get()` (:467-473),
  `iter()` (:623-639) and `contains()` only surface `Occupied |
  CopyOfferUncertain` — three move states are counted-but-invisible, so
  `len() != iter().count()` during any in-flight delivery (census drift).
- `close()` (:498-507) only clears `Occupied` — a descriptor parked in a
  move state (peer never observes/claims) can be counted, invisible, and
  unclosable for the table's lifetime.
- fds are bare indices with no generation — mitigated by the FdSlot
  state machine, but `set()` offers an unguarded overwrite path that
  trusts the caller entirely.

### F-VFSCORE-1-11 (minor) — `required_dac_bit` fails open on meaningless op/kind combos; `compute_granted_open_rights` grants metadata rights on capability alone — and the documented per-call DAC re-check doesn't exist

security.rs:1050-1079 — the catch-all arm maps
`(ReadData|WriteData, dir)`, `(ListDirectory|Create*|Remove*, file)` and
`(Traverse, file)` to `OWNER_READ`/`OWNER_EXECUTE` with a "not
meaningful" comment — for any *future* caller the DAC leg of an
unanticipated combo degrades to the weakest bit instead of denying.

security.rs:1171-1214 — `compute_granted_open_rights` hands out
`READ_METADATA`/`WRITE_METADATA` purely on `creds.has_right` with the
comment that "DAC for metadata is checked on each stat/fsync call rather
than sealed at open" — but `handle_stat` (server.rs stat arm) consults
only the sealed `granted_rights` and never re-runs `check_access` against
the node: **the per-call DAC the comment promises was never written** —
a capability holder opens any file with `flags=0` (no read/write DAC
needed) and stats it regardless of mode bits.

### F-VFSCORE-1-12 (minor) — wire-validation census gaps: unchecked pads, a dead flag mask, an unenforced dirent name floor, unbounded `end_of_dir`, a path-length gate with zero callers, and asymmetric `delivery_id==0` refusals

ipc.rs / path.rs, the census:
- `VfsMessageHeader::validate` (:231-249) and `VfsReplyHeader::validate`
  (:339-360) check abi/header_size/payload/opcode/result/reserved/flags —
  but **never `_pad0`/`_pad1`** (:189,:191,:279,:281): wire padding is
  accepted non-zero while adjacent `reserved` must be zero.
- `VFS_FLAG_RESERVED_MASK = 0xFFFF_0000` (:48) documents a
  known-vs-reserved split that no validator implements —
  `validate_message_flags` (:66) and `validate_reply_flags` (:76) reject
  **all** nonzero flags; the const is dead and misleading.
- `VfsDirEntry::validate` (:486-500) is byte-identical to `validate_eof`
  (:506-519) — the doc requires `name_len >= 1` for `has_entry=1`
  (`ReadDirResponse::validate` :902-903 picks `entry.validate()`), yet a
  non-EOF entry with `name_len=0` validates fine. `end_of_dir` (:535) is
  never range-checked and never tied to `has_entry` (`1,1` passes).
- `validate_path_ref_meta` (path.rs:288-300) is the **only** check of
  `path.len <= VFS_MAX_PATH_LEN` at the meta level — and it has **zero
  production callers** (tests only). Every request `validate()` calls
  `path.validate()` (flags-only), `is_valid()` checks `ptr!=0 && len>0` —
  a `len=u32::MAX` PathRef passes request validation on every path op.
- Sentinel census asymmetry: `ObserveHandleMoveRequest::validate` (:1337),
  `AcknowledgeHandleMoveRequest::validate` (:1387) and
  `AcknowledgeHandleClaimRequest::validate` (:1424) all reject
  `delivery_id==0`; `ClaimHandleRequest::validate` (:1257) and
  `CancelHandleRequest::validate` (:1303) don't — the same sentinel is
  load-bearing for half the alphabet and decorative for the rest.

### F-VFSCORE-1-13 (minor) — `VfsResultCode::is_ok()` is `self.0 >= 0`: any positive out-of-alphabet code is a silent success

error.rs: `is_ok()` treats **every non-negative** code as success; the
only error path is `is_err()`. `VfsReplyHeader::validate` (ipc.rs:352)
rejects `result` only when `is_err() && from_result_code().is_none()` —
so `result = +42` (no `VfsError` mapping) passes reply validation, then
`check_reply` (client.rs:982) takes the `is_err()` branch — not taken —
and the op is reported successful with whatever payload the response
carried. A forged/misaligned reply stream can mint "successes" the
client cannot distinguish from real ones — the alphabet is closed for
errors only.

### F-VFSCORE-1-14 (minor) — `inprocess_transport::send_read`/`send_write` implement the ops inline: `req.validate()` never runs on the read/write path

inprocess_transport.rs:253-320 — `send_read`/`send_write` do
`validate_buffer_access` + `fs.read_data`/`write_data` themselves; they
never call `server.handle_read`/`handle_write` and never call
`ReadRequest::validate`/`WriteRequest::validate`. Every other op on the
same transport dispatches into `server.handle_*`, which starts with
`req.validate()` — so on the inproc route a read/write can carry
`abi_version=0`, `opcode=99`, `payload_size=0`, `buf.flags=1` and still
execute (only `buf`'s region/kind is checked). The wire-hygiene floor
that every sibling op enforces is absent precisely on the two ops that
move data — an asymmetric-validation hole in the in-process double.

### F-VFSCORE-1-15 (minor) — `MockFsDriver::readdir` truncates `state.offset as u32`; `seek` never checks the handle kind → seek-to-2³² then readdir wraps to index 0 — unbounded re-enumeration; and `seek` policy diverges between transports

server.rs:652 — `let index = state.offset as u32` truncates the i64
cookie into the u32 the fs layer expects. `MockFsDriver::seek` (:596-624)
computes `new_off` for any handle — it checks `state` exists but **not
`kind == Directory`/`File`** — so `seek(dir_handle, 1<<32, Set)` stores
offset=2³², and the next `readdir` reads `index = (2³²) as u32 = 0` —
the directory enumeration silently restarts and never ends. (The same
offset arithmetic is safe on files because `read_data` bounds by
`node.size`; directories have no size ceiling on the index.)

Parity finding on the same op: block_transport's `send_seek` i128-clamps
to `0..=entry.byte_len` (the A-V1-3 tmpfs-parity shape) while
`MockFsDriver::seek`/`inprocess` allows `> len` and only rejects `< 0` —
the same `Seek` op accepts offsets the other transport refuses, by route.

### F-VFSCORE-1-16 (minor) — `MockVfsTransport` honesty census: unknown `delivery_id` claims succeed with fresh handles, cancels never check the caller pid, `End` seek ignores file size, one shared `current_offset`, readdir never EOFs

mock_transport.rs — the test double diverges from the real server in
load-bearing places:
- `send_claim_handle` (:636-693): a `delivery_id` with no record falls
  through to `Ok` with `handle = next_handle++` — the real server's
  resolve→`ok_or(NotFound)` refuses it. Client tests pass on the mock
  where the wire would fail.
- `send_cancel_handle` (:696-728): same fallthrough → `Ok` for unknown
  ids; and the record check never compares `req.header.pid` to
  `record.source_pid` — anyone cancels anyone's delivery (real server
  gates on source pid at `prepare_copy_cancellation`).
- `send_seek` (:395-399): `SeekWhence::End => req.offset` — treats End as
  Set; `Cur` reads the **single shared** `current_offset` — two open fds
  bleed offsets into each other.
- `send_readdir` (:448-477): always `has_entry=1` with a fabricated
  `"entry"` — a client loop polling until EOF never terminates.
- `next_handle += 1` (:322/:485/:677): unchecked — on wrap (u64) the mock
  mints `VfsHandle` 0 = `INVALID` as a success payload.

### F-VFSCORE-1-17 (minor) — `block_transport::send_write` has no write-intent check: a write on an RDONLY-opened handle succeeds

block_transport.rs — `OpenFile` records `{handle, owner, entry, offset}`;
**no flags field**. `send_write` checks the handle exists, the entry is
writable-masked, and the bounds — but never that the open intended
writing. `open(path, RDONLY)` then `write(handle, …)` succeeds; POSIX
would `EBADF`. The inprocess double does carry `flags` on
`DriverHandleState` (server.rs:315) — the same op diverges by transport:
intent is enforced in one route and absent in the other.

### F-VFSCORE-1-18 (notes) — client.rs wire-side hygiene: unchecked numeric casts, unvalidated handles, asymmetric `rsp.validate()`, and a sticky uncertain state on `delivery_id==0`

- `read`/`write` return `rsp.bytes as u32` (client.rs:217,:256) — u64→u32
  `as` truncation with no `bytes ≤ buf.len` bound: a corrupt/hostile
  transport reporting `bytes=u64::MAX` yields a wrapped count.
- `seek` returns `rsp.offset as u64` (:294) — a negative `i64` offset in
  a success reply sign-flips to a giant positive.
- `open` (:144-148) and `create` (:781-785) `fd_table.allocate(rsp.handle…)`
  without `rsp.handle.is_valid()` — an `Ok`-reply carrying
  `handle=INVALID(0)` mints a live fd bound to the sentinel.
- Reply-validation asymmetry: the offer/claim/observe/ack flows call
  `rsp.validate()`; `open`/`read`/`write`/`seek`/`stat`/`readdir`/`mkdir`/
  `unlink`/`rmdir`/`rename` check only `check_reply` + payload_size —
  `StatResponse::validate`'s `stat.validate()` (reserved!=0) is never run
  on receive.
- `finish_copy_offer`/`finish_move_offer` (:398/:484): `delivery_id==0`
  on a success reply returns `Err` **without** restoring the uncertain
  slot — the error arm above it does restore. The fd stays
  CopyOfferUncertain/MoveOfferUncertain (recoverable by re-offer, but a
  stickier state than every sibling error).

### F-VFSCORE-1-19 (notes) — types.rs latent traps: `OpenFlags::from(u32)` masks `0x03FF` — `DIRECTORY` (`0x400`) sits outside the mask; `SeekWhence` has no `#[repr]` inside a `repr(C)` wire struct; `FileStat::validate` skips `_pad`

- types.rs:350-353 `From<u32>` = `Self(v & 0x03FF)` — silently drops bit
  10 (`DIRECTORY=0x0400`, :279). Dormant today: `decode_open_flags`
  (client.rs:1010) builds the set bit-by-bit and `From` has zero
  production callers — the first caller that uses it silently loses
  DIRECTORY. (Same-shape dead-simple trap as RESERVED_MASK.)
- `SeekWhence` (types.rs:522-527) has explicit discriminants but **no
  `#[repr]`** — it rides `#[repr(C)] SeekRequest` (ipc.rs:416) with a
  compiler-chosen size; `SeekRequest::validate` (:761-770) never checks
  `whence`'s raw range or the `_pad` either.
- `FileStat::validate` (types.rs:667-672) checks `reserved` but not
  `_pad: [u8;7]` — same unchecked-pad class as the headers.

### F-VFSCORE-1-20 (notes) — policy drift + misc: three id-mint policies, dead `checked_add(0)`, unlink's missing mount-root guard (with a wrong-target authorize), stale doc tables, swallowed close

- Id-mint policies diverge in one crate: `namespace.rs:350-353`
  `checked_add(1).unwrap_or(self.next_namespace_id)` — on u64 wrap the
  counter silently *doesn't advance* (next create re-mints the same id);
  `mount.rs` uses `wrapping_add` (wraps silently); `security.rs` +
  `OpenFileTable`/`DriverRegistry`/`DeliveryTable` use
  `checked_add(1).ok_or(InternalError)` (fail-closed). Pick one.
- `security.rs` `create_context`: `self.next_id.checked_add(0)` —
  `checked_add` of zero can never fail — dead check.
- `handle_unlink` (server.rs:4469+) lacks the mount-root `Busy` guard
  that `handle_rmdir` has (:4585): at `resolution.relative_path.is_empty()`
  it takes `rel.parent() == None` arm and runs
  `check_access(RemoveFile)` on **the mount root's own** security
  metadata — authorizing removal of a dir against the target, not the
  parent — then `driver.unlink("")` returns NotFound/InvalidPath while
  the rmdir sibling returns Busy. Divergent verdict for the same target.
- `fs_mock.rs` module doc table (:14-21) claims
  `MAX_NODES=64/FILE_DATA=16/OPEN_FILES=128/FILE_SIZE=4096/NAME_LEN=64/
  DIR_ENTRIES=16`; the real constants (:36-51) are `16/8/128/256/64/8` —
  four of six doc values wrong.
- `MockFsDriver::close` (server.rs:529-542) takes the slot before
  `fs.close_node` — a `close_node` error leaves the handle gone AND the
  refcount leaked; `handle_close` then `let _ = driver.close(…)` swallows
  it (plus `debug_assert!(close_result == Ok(()))` — release-silent).
- `MockVfsTransport::send_offer_handle` dedups on
  `(source_pid, offer_request_id)` matching the server — fine — but the
  `fail_next_offer_handle` check fires **after** the dedup hit, so a
  retry of a committed offer returns the existing record even when the
  injection asked for failure (ordering drift vs fail-injection intent —
  note).

## C. Filed-class cross-check (corpus classes)

| class | instance here | disposition |
|---|---|---|
| census-incomplete | request-level path meta bound (`validate_path_ref_meta` unwired); header `_pad`s; `delivery_id==0` half-covered; dirent `name_len≥1` unenforced | F-VFSCORE-1-12 |
| silent-success | `is_ok()` accepts any positive code | F-VFSCORE-1-13 |
| arithmetic wrap / `as` truncation | `Region::contains` wrap→panic; `state.offset as u32` readdir; `rsp.bytes as u32`, `rsp.offset as u64` client-side | F-VFSCORE-1-4/-15/-18 |
| test-double honesty | mock claim/cancel/seek/readdir divergences | F-VFSCORE-1-16 |
| staged-vs-dispatch drift (fp-parity) | inprocess read/write skip `req.validate()`; seek policy differs between transports; write-intent absent on block only | F-VFSCORE-1-14/-15/-17 |
| sentinel packing / dead consts | `VFS_FLAG_RESERVED_MASK`; `OpenFlags::from` 0x3FF mask drops DIRECTORY | F-VFSCORE-1-12/-19 |
| generation-stale | bare-index fds + `set()` overwrite path; dangling `MountId`s after `free`/namespace drop | F-VFSCORE-1-9/-10 |
| Option-mint / silent-drop | `fd_table.set()` None-means-two-things; `resolve_with` skips dangling ids | F-VFSCORE-1-10/-9 |
| doc-drift | fs_mock constants table; `compute_granted_open_rights` promises per-call DAC that doesn't exist | F-VFSCORE-1-11/-20 |
| vacuous-error / unreachable | `checked_add(0)`; `let _ = driver.close` swallowed | F-VFSCORE-1-20 |
| flag-never-enforced | `MountFlags::READ_ONLY` dropped at resolution | F-VFSCORE-1-1 |

## D. Verified CONFORMANT

- **Rights narrowing on delivery:** `handle_offer`'s prepare requires
  `source_entry.granted_rights.contains(requested_rights)` at both copy
  (server.rs:2717) and move (:2889) sites, and `delegate_handle` gates
  the same subset (:2513). `VfsRights::try_from_raw` + `validate_delegable_rights`
  reject out-of-alphabet bits on both request validation and claim decode.
  No rights-escalation path through offer/claim.
- **Two-phase commit discipline:** the offer/claim/cancel/observe/ack
  machinery uses `PreparedFd*`/`PreparedDelivery`/`PreparedRecord` tokens
  with debug_assert'd slot states, idempotent retry on
  `(source_pid, request_id)`, and terminal-ack sweeps; client-side the
  same shape holds (`commit_move_resolving` before `acknowledge_resolving`,
  `lookup_*_resolving` recovery paths for every uncertain state).
- **Open-time DAC ordering:** `handle_open` runs `check_access(ReadData)`
  for `can_read()||is_directory()` and `check_access(WriteData)` for
  `can_write()` before granting; `open(flags=0)` correctly yields a
  metadata-only handle (POSIX O_PATH-ish) — no DAC-skip open.
- **Handle minting fail-closed:** `OpenFileTable`/`DriverRegistry`/
  `DeliveryTable`/`DelegationTable` all `checked_add(1).ok_or(InternalError)`
  — no wrap-mint anywhere; `VfsHandle::INVALID` can't be issued by OFT.
- **lookup_authorized bound:** component walk is capped by the
  128-component normalize cap (comps array `[&[u8];128]` exact-fit).
- **InMemoryMockFs accounting:** `open_node`/`close_node` saturating;
  reclaim only on `link_count==0 && open_count==0`; `write_data`'s
  slot-attach-before-size-check leaves the slot owned by the node
  (bounded once, reclaimable via truncate); `lookup_authorized` checks
  Traverse on every component but the last; name_len ≤64 == wire max.
- **block_transport mount validator** is *stricter* than its wire floor
  (magic/count/ASCII/`/`/NUL/unique names/LBA overlap all rejected) —
  the D1-side counterpart to the leaf bounds stays tighter than the wire.
- **header census:** `payload_size ≤ VFS_MAX_PAYLOAD_SIZE` on every
  request+response validate; `opcode` alphabet closed at 1..=18;
  `reserved` zero-checked on every request carrying the field;
  `result` alphabet closed *for errors* (the positive-code hole is
  F-VFSCORE-1-13).

## E. Reproduction notes

- **F-VFSCORE-1-3 (source-level):** `handle_create("/f")` → `driver.create`
  mints handle with `open_count(N)=0`; `handle_unlink("/f")` →
  `fs.unlink` reclaims N (open_count==0 arm); `handle_create("/g")` may
  reuse slot N; `handle_read(h1)` now reads `/g`'s data — all on the
  in-process transport, no out-of-band access needed.
- **F-VFSCORE-1-4 (host arithmetic):** register a region at
  `ptr=0x1000,len=0x1000`; `read_path(PathRef{ptr:0xFFFF_FFFF_FFFF_FFFF,
  len:0x2001,flags:0})` — `end` wraps to `0x2000`, `contains` true,
  `offset≈2⁶⁴` → panic in `region.data[…]`.
- **F-VFSCORE-1-6 (host-level):** `rename(norm("/a/bb/../c"),
  norm("/a/c"))` — `old==new` false (buf[4]='b' vs 0), `lookup("/a/c")`
  Ok → `Err(AlreadyExists)` where the self-rename shortcut should return
  `Ok(())`.
- **F-VFSCORE-1-1..2, 5, 8-15, 17-20 (source pins):** anchors asserted
  verbatim in `r_vfscore_audit1.rs`; no state change required.
- **F-VFSCORE-1-16 (source-level):** `claim_handle(HandleDeliveryId(999))`
  on `MockVfsTransport` returns `Ok` with a fresh handle where
  `VfsServer` returns `NotFound`.

## F. Pins

`kernel/tests/r01a-host/src/r_vfscore_audit1.rs` (+`pub mod
r_vfscore_audit1;` at lib.rs END) — code-verbatim live censuses: report
shape + verdict cells; `| audit-vfscore-1 |` ledger-END row + sidecar
fields; own-mod-LAST; the bound literals
(`VFS_MAX_PATH_LEN=4096`/`COMPONENTS=128`/`COMPONENT_LEN=255`,
`MAX_FD_COUNT=64`, `VFS_MAX_MOUNTS=32`/`VFS_MAX_GLOBAL_MOUNTS=64`,
`VFS_DIRENT_NAME_MAX=64`, `VFS_MOCK_*` real values `16/8/128/256/64/8`,
`VFS_MAX_HANDLE_DELIVERIES=128`, `VFS_MAX_PAYLOAD_SIZE=65536`,
opcode alphabet 1..=18); the conformant anchors (rights-narrowing
`contains(requested_rights)` ×3, `checked_add(1).ok_or(InternalError)`
id-mints, `reclaim_node` precondition, mount-validator strictness); and
the finding needles standing on the offending shapes verbatim
(`MountResolution`'s exact 3-field set, `remove_namespace`'s absent free,
`create`'s absent `open_node`, `contains`'s `wrapping_add` pair,
`set()`'s None-on-busy, `is_ok()`'s `>= 0`, the inprocess read/write
handler bypass, `required_dac_bit`'s catch-all, `strip_prefix`'s byte
slice, the OpenFlags `0x03FF` mask, `state.offset as u32`, the mock
claim fallthrough, block's missing flag field, client's `as` casts).

## G. Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test
  --manifest-path kernel/tests/r01a-host/Cargo.toml` — green at
  baseline and post-pins (counts in the sidecar).
- `tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  clean; **zero kernel/src bytes moved** (report + pins + ledger +
  sidecar only — audit lane).
- Verbatim tails in the sidecar
  `kernel/logs/solo-integration/audit_vfscore_1.cmd.txt`.
