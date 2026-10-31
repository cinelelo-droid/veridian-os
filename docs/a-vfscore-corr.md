# a-vfscore-corr — corrective wave for audit-vfscore-1

Base: `origin/hoplite/parion-f1e092d0` (post `audit/vfscore-1` + `rev/wave-5` merges).
Branch: `a/vfscore-corr`. Scope: `crates/veridian-vfs-core` (16 files), zero `kernel/src` bytes.
Verdict: **findings-closed — 20/20 applied**, no silent skips; defended dispositions listed below.

## Majors

- **F-VFSCORE-1-1 — READ_ONLY dropped at resolution: CLOSED.** `MountResolution` now carries `pub flags: MountFlags` + `pub fn is_read_only(&self)`. Every mutating dispatch consults it with a typed `VfsError::ReadOnly` refusal: `handle_open` (write-intent flags), `handle_create`, `handle_mkdir`, `handle_unlink`, `handle_rmdir`, `handle_rename` (both arms — `old_res || new_res`), `open(TRUNC)` (truncation rides `open(TRUNC|WRITE)` — the wire alphabet has no `set_len`/`truncate` op, so the `handle_open` resolution gate covers it), and `write` through the sealed `OpenFileEntry.mount_read_only` field (populated from `resolution.is_read_only()` at allocate; consulted in `handle_write`). `inprocess_transport::send_write` applies the same sealed-bit gate — the inline impl can no longer bypass it. `block_transport` inherits the check through its own write gate.
- **F-VFSCORE-1-2 — remove_namespace mount-id leak: CLOSED.** `remove_namespace` now `take()`s the view and `registry.free(*mount_id)?`s every live `visible_mounts` entry. Ownership rule documented on `MountRegistry::free`: a minted `MountId` is owned by exactly one `NamespaceView` slot; freeing happens via view `unmount` or `remove_namespace`, never via `free` while any view references it. Sibling mint went to `checked_add(1)` → `Busy` on exhaustion (F-20).
- **F-VFSCORE-1-3 — MockFsDriver::create never opens the node: CLOSED.** `create` now runs slot-reserve → `checked_add` handle mint → `fs.create_file(..)?` → `fs.open_node(node_id)?` → install. Sibling census: `open`/`create` both mint real handles now; `close` decrements via `fs.close_node`.
- **F-VFSCORE-1-4 — Region::contains wrapping_add: CLOSED.** Both bounds now `checked_add` with `return false` on overflow — a crafted `PathRef`/`BufferRef` near `u64::MAX` is refused, never panics `read_path`/`read_bytes`/`write_bytes`.

## Minors (all applied)

- **F-5** `MockFsDriver::open`: slot-exhaustion + `next_handle==0` InternalError checks now run BEFORE `fs.open_node` — exhaustion never leaks the node refcount.
- **F-6** `NormalizedPath`: `PartialEq` is now manual on `as_bytes()` (the `len`-bound live region only) — padded-buffer residue can no longer make equal paths unequal; `fs_mock::rename`'s self-rename shortcut fires correctly.
- **F-7** `strip_prefix`: component-wise now — skips `prefix.components().count()` and rejoins, never byte-slices a relative prefix off an absolute path.
- **F-8** `unregister_driver`: refuses `VfsError::Busy` while `open_count() > 0` — live OFT entries can always close.
- **F-9** `mount`/`mount_at_free_slot`: refuse `VfsError::AlreadyExists` on duplicate `mount_point` (no stacking); `free` ownership rule documented (F-2).
- **F-10** `fd_table`: `set()` → `VfsResult<Option<FdEntry>>` with `Err(Busy)` on `Reserved`/in-flight states (never silent-drop); `close()` consumes every entry-carrying state (`.. , _ => return None` tail).
- **F-11** `security.rs`: `required_dac_bit` → `Option<FileMode>`; meaningless op/kind combos (data ops on dirs, Traverse on files, Remove*/Create* mismatches) return `None` = fail closed; catch-all tail removed. `compute_granted_open_rights` now grants metadata rights only when `check_access(.., ReadMetadata/WriteMetadata)` actually passes; the stale "DAC re-checked per call" doc line removed.
- **F-12** `ipc.rs` census: `VFS_FLAG_RESERVED_MASK` dead constant removed; every `PathRef`-carrying request runs `path.validate()` then `crate::path::validate_path_ref_meta(..)` (7 callers); `ReadDirResponse::validate` rewritten — error replies require empty payload + no entry + `validate_eof`; success replies bound `payload_size`, `has_entry`/`end_of_dir ∈ {0,1}`, and `has_entry` selects `entry.validate()` vs `entry.validate_eof()`.
- **F-13** `VfsResultCode::is_ok()` = `self.0 == 0` — positive out-of-alphabet codes are errors.
- **F-14** `inprocess_transport::send_read`/`send_write` start with `req.validate()` (the ops stay inline — `handle_read`/`handle_write` are server-level and take typed arguments the wire request can't carry; the wire-hygiene floor is what was missing). `send_write` additionally enforces the sealed `mount_read_only` bit.
- **F-15** `readdir`: `state.offset` → `u32::try_from(..).map_err(|_| InvalidInput)?`, cursor advances saturating; `seek` discriminates `HandleKind::{File,Directory}` with `i128` math — a directory no longer seeks against file-size policy.
- **F-16** `mock_transport` honesty: `send_claim_handle` refuses `NotFound` on unknown `delivery_id`; `send_cancel_handle` requires `record.source_pid == req.header.pid`; `send_seek` uses `MOCK_STAT_SIZE`-based `i128` math per whence (End anchored at 65535), out-of-range → `InvalidInput` carrying the current offset; `send_readdir` consumes the handle's cursor (`MOCK_READDIR_DONE`) so a second call EOFs (`end_of_dir=1`); `send_acknowledge_handle_move` matches the full record identity (`delivery_id && source_pid && source_handle`) inside `position` and answers retired receipts idempotently `Ok`. Open handles are a real 64-slot table (`MockOpenHandle = (u64, i64)` — handle + seek/readdir cursor) with `TooManyOpenFiles`/`BadHandle` discipline; seeded test records (`seed_move_delivery`, `seed_open_handle`) are `#[cfg(test)]` and insert at the TAIL of `move_deliveries` so real offers always win id collisions.
- **F-17** `block_transport`: `OpenFile` grew `flags: OpenFlags`; `send_write` refuses `PermissionDenied` when `!open.flags.can_write()` after the device `writable` check — RDONLY-opened block handles can't write.

## Notes (F-VFSCORE-1-18, F-VFSCORE-1-19, F-VFSCORE-1-20 — all applied)

- **F-18** client.rs wire hygiene: `read`/`write` bound `rsp.bytes > buffer.len → InvalidInput` + `u32::try_from`; `seek` refuses negative `rsp.offset` + `u64::try_from`; `open` refuses `!rsp.handle.is_valid()`; claim/cancel `delivery_id == 0` → `InvalidInput` (enforced in client, kept wire-valid in the request validators — see dispositions).
- **F-19** types.rs: `OpenFlags::from` mask `0x03FF → 0x07FF` (DIRECTORY `0x400` now in-mask); `SeekWhence` gained `#[repr(u8)]` inside the `repr(C)` wire struct; `FileStat::validate` checks `self._pad != [0; 7]` AND `self.reserved != 0` with the corrected doc.
- **F-20** policy drift: namespace/mount mints unified on `checked_add` + `Busy` (no `unwrap_or` reuse, no `wrapping_add`); `handle_unlink` mount-root arm (`relative_path.is_empty()`) now refuses typed `VfsError::IsDirectory`; dead `checked_add(0)` in security.rs reduced to a comment; stale fs_mock doc table corrected to the real bounds (16 nodes / 256-byte files); swallowed `driver.close` in teardown stays `let _ =` by design (documented — teardown has no error path to report into).

## Defended dispositions (deltas from the fix sketches)

1. **F-20 unlink-root verdict is `IsDirectory`, not `Busy`.** The report's own sibling note flags rmdir's `Busy` as the divergent arm; a mount root is directory-shaped, so unlink names it `IsDirectory` (POSIX `EISDIR` for unlink on dir), matching the crate's typed-refusal grammar. Both are typed refusals; the audit required *a* guard, not this specific errno.
2. **`delivery_id == 0` stays wire-valid in `ClaimHandleRequest::validate`/`CancelHandleRequest::validate`.** Request validators encode the wire contract (what a remote may legally put on the wire); 0 is a well-formed field value the SERVER must tolerate seeing — the asymmetry the audit flagged was the missing refusal, which now lives in `VfsClient::claim_handle`/`cancel_handle` (`InvalidInput`). Client-side enforcement is the symmetric fix to F-13's closed-alphabet discipline.
3. **`VfsDirEntry::validate` keeps `name_len == 0` legal; `validate_eof` is the dedicated EOF arm.** `ReadDirResponse::validate` dispatches on `has_entry`: live entries run `validate()` (name bounded + trailing-zero + `_pad` zero), EOF replies run `validate_eof()` (all-zero). A `has_entry=1, name_len=0` reply is wire-legal-but-dead — the server never mints it — tightening the shared validator would conflate the two arms.
4. **inprocess send_read/send_write stay inline** (they can't route to `handle_read`/`handle_write` — those take already-decoded typed args). The fix mounts `req.validate()` + the read-only gate at the top, restoring wire parity without re-architecting the transport.
5. **`PathRef` meta errors report `InvalidFlags`** (meta invalidity) after `path.validate()` reports `InvalidReservedField` (flags out of alphabet) — two distinct typed verdicts, in that order.
6. **`seed_move_delivery` inserts at the tail** of `move_deliveries` (not the first free slot) — a real offer minting an already-seeded `delivery_id` must find the live record first; seeds are fallbacks, never shadowers.
7. **`let _ = driver.close(..)` kept in teardown** — documented disposition: teardown has no error path to escalate into; the close is best-effort resource hygiene.

## Size discipline

`test_vfs_client_not_excessive` caps `VfsClient<MockVfsTransport>` at 12 KiB. The honest handle table was packed as `(u64, i64)` sentinels (1024 B) rather than `Option<struct>` (1536 B) — landed at under the cap.

## Re-aims

All 20 tripped `r_vfscore_audit1.rs` finding pins rewritten to assert the FIXED shapes with `// Re-aim (a-vfscore-corr):` markers (the anti-pins are trip-on-revert sentinels — they now bind the fix's mechanism: the `flags` field plumbed + consulted, the `registry.free` inside `remove_namespace`, `fs.open_node` inside `create`, `checked_add` bounds, etc.). END placements land `pub mod r_vfscore_corr;` + `| a-vfscore-corr |` at the respective ENDs with `||`-disjunct admits on every tripped last-mod/last-row pin — suite-driven, one file per failure.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib   → GREEN
bash tools/check-abi-freeze.sh                                                                          → PASS
cargo check -p veridian-kernel                                                                          → clean
```

Commit: `a-vfscore-corr: ×20` — one commit, finding ids F-VFSCORE-1-1..20.
Sidecar: `kernel/logs/solo-integration/a_vfscore_corr.cmd.txt`.
Pins: `kernel/tests/r01a-host/src/r_vfscore_corr.rs`.
Ledger: `| a-vfscore-corr |` at `## U-ledger` END.
