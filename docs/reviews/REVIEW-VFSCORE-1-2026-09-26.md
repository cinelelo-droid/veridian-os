# REVIEW-VFSCORE-1 — adversarial review of the a-vfscore-corr corrective

Date: 2026-09-26. Branch `rev/vfscore-1` off `hoplite/parion-f1e092d0`
(head `d7cfaca3`, which carries the corrective merge `593ca55e` of lane
`a/vfscore-corr` = `b35d9394` "a-vfscore-corr: ×20"). Review lane —
findings filed, no code fixed (pin file + this report + ledger row +
sidecar only; zero kernel/src bytes moved).

Under review: the a-vfscore-corr corrective's claim list (doc
`docs/a-vfscore-corr.md`) — the 20-finding closure on
`crates/veridian-vfs-core` (16 files / ~46k LoC audit surface, the VFS
spine: ipc.rs wire, server.rs dispatch + MockFsDriver, mount.rs registry,
namespace.rs views, memory.rs region copier, fd_table.rs, security.rs,
client.rs, mock_transport.rs, inprocess_transport.rs, block_transport.rs,
fs_mock.rs).

Audit under closure: `docs/audit-vfscore-1.md`, verdict `findings-filed`
0c/4M/13m/3n.

Verdict: **REVISE** — `0c/0M/2m/2n` (0 critical / 0 major / 2 minor /
2 notes). Every claimed fix verifies in merged truth; the two minors are
the audited class surviving on paths the corrective did not reach.

| id | class | file:line | summary — evidence / reach | corrective scope |
|----|-------|-----------|---------------------------|------------------|
| R-VFSCORE-REV-1-1 | **minor** | `crates/veridian-vfs-core/src/server.rs:469-474` (`fs.truncate` / `fs.create_file`) vs the admission checks at `:484-495` inside `MockFsDriver::open` | **Mutations commit before the handle-admission checks — a refused `open` still mutates the fs.** The F-5 fix ordered the refcount leg correctly (all checks precede `fs.open_node` at :499 — the new comment at :481-483 states it verbatim) but left the *data* legs upstream: `flags.can_write() && flags.contains(TRUNC)` runs `fs.truncate(id)?` at :470 and the `!fs.exists(path) && CREATE` arm runs `fs.create_file(path, mode, b"", owner, group)?` at :474 — both before `next_handle == 0 → InternalError` (:484), the 64-slot scan → `TooManyOpenFilesGlobal` (:487-491), and `checked_add(1)` (:492-495). Reachable shape: `open(path, WRITE\|TRUNC)` with the driver's table full → typed `TooManyOpenFilesGlobal` returned AND the target file is already zeroed; `open(missing, CREATE)` on a full table → refused AND a node + dir-entry are minted. Diverges from the fd-allocates-first order (Linux `get_unused_fd` precedes `filp_open`) and from "a typed refusal implies no effect" — the same defect class the audit filed on `open_node` (`f5_open_ordering_no_leak` pins ordering vs `open_node` only; the mutation legs sit unbound — see R-VFSCORE-REV-1-4). Reach: `MockFsDriver::open` via `handle_open`/`handle_create` (driver.create forwards into `open` for the create legs — see :775+); mock-only surface but it is the reference driver other drivers copy. | Reserve the handle slot first (allocate `next_handle`/the slot before the `fs.exists` branch), or hoist the two admission checks above the mutation legs; `open_node` ordering then covers a handle that is already reserved. |
| R-VFSCORE-REV-1-2 | **minor** | `crates/veridian-vfs-core/src/namespace.rs:402-408` (`remove_namespace`) + `:222-223` (`NamespaceView::unmount`) | **F-2's leak class survives on the failure path.** `remove_namespace` `self.slots[idx].take()`s the view (:402) — removal committed — then runs `registry.free(*mount_id)?` per entry (:407): a mid-loop `MountNotFound` drops the view, leaks every remaining MountId, and returns `Err` on a removal that already happened (no retry possible — the view is gone). `NamespaceView::unmount` carries the sibling shape: `self.visible_mounts[idx] = None` (:222) clears visibility BEFORE `registry.free(mount_id)` (:223) — a failed free leaves the id allocated-but-invisible: `resolve_with` skips `None` slots so resolvers never see it, and `remove_namespace` skips `None` cells so teardown never re-frees it — a permanent MountId+entry leak under the F-2 umbrella. Both arms are reachable only when the documented ownership contract is broken (`free` is `pub`; "must not free an id still listed in `visible_mounts`" is a comment at mount.rs:452-458, not an enforcement — nothing stops an out-of-contract `free` or a double-`free` bug elsewhere). Latent under today's in-crate callers (grep census: only :205, :223, :407 call `free`); the ordering still matters once kernel-side callers exist — and it is exactly the *partial-failure* leg of claim 2's "check partial-failure paths mid-mount don't still leak". | `unmount`: `registry.free` first, clear the cell on `Ok` (or `let _ =` with an audit note like :205). `remove_namespace`: drain all entries best-effort (collect first `Err`, keep freeing the rest, report after) — never abort mid-take. |
| R-VFSCORE-REV-1-3 | note | `docs/a-vfscore-corr.md:9` vs `crates/veridian-vfs-core/src/ipc.rs:104-118` + `src/server.rs` | **Doc drift, not a hole**: the corrective claims "write/set_len through the sealed `mount_read_only`". No `set_len`/`truncate` op exists — the `VfsOpcode::from_raw` alphabet is 1..=18 with no SetLen/Truncate entry, `MockFsDriver` exposes no `set_len`, and the only truncation is `open(TRUNC\|WRITE)` — which IS RO-gated at :3944. The mechanism is closed; the doc names a phantom wire op. | Retitle the claim to `open(TRUNC)` / `write` (the two ops the sealed bit actually gates). |
| R-VFSCORE-REV-1-4 | note | `kernel/tests/r01a-host/src/r_mtcore_audit1.rs` (558 LoC on disk, merged `05b1ab31`) vs `kernel/tests/r01a-host/src/lib.rs` (last decl `pub mod r_wave5_corr;` :10117 — `grep -c r_mtcore lib.rs` = 0) | **Live hole in the pin-farm convention this lane relies on**: the audit-mtcore-1 lane landed its 558-line pin file but never declared `pub mod r_mtcore_audit1;` — its 11 pin tests have never compiled or run, despite the row's claimed `GREEN` gate tail. Nothing asserts "every `r_*.rs`/`p*.rs` under `src/` is declared in `lib.rs`", so a lane can land pins that never execute — the strongest property the farm sells (a revert can't land silently) holds only for *declared* files. Reach: org-wide convention, not vfscore-specific; discovered while enumerating this lane's re-aim surface. | Add a host-suite census pin (`src/` dir listing vs `lib.rs` `pub mod` set — every lane file declared exactly once), and declare the mtcore mod (a later lane can re-aim its internal END-pins). |

## Claim verification (all five — verified in merged truth)

**1. `MountFlags::READ_ONLY` plumbed; every mutating dispatch arm gated — VERIFIED.**
`MountResolution` carries `pub flags: MountFlags` (mount.rs:107) +
`is_read_only()` (:115-117); `resolve_with` populates flags from the
registry entry (:524/:338), the single resolution path for both
`MountTable::resolve` and `NamespaceView::resolve` (namespace.rs:262-264).
Complete `ns.resolve(` census (server.rs — the ONLY dispatch resolution
sites): open :3933→gate :3940; create :4405→gate :4411; mkdir
:4521→gate :4527; unlink :4599→gate :4605; rmdir :4698→gate :4704;
rename resolves BOTH operands :4790/:4794 then CrossDevice :4800 then
`old_res.is_read_only() || new_res.is_read_only()` :4807 — six resolve
sites, all gated, no ungated mutating resolution exists. Per-handle
mutations don't resolve paths: they use the sealed bit —
`OpenFileEntry.mount_read_only` stored at allocate (:4055 open arm,
:4477 create arm) and consulted in `handle_write` :4195 → `ReadOnly`
typed refusal, sealed through delegate (:1568) / copy-offer commit
(:2790→:2835) / move commit (:2327→:2330) — the bit survives every
handle-transfer arm, so a handle minted on an RO mount stays RO even
under claim/claim-boundary. The in-process twin enforces the same bit
(inprocess_transport.rs:340-346 `entry.mount_read_only → ReadOnly`)
and block transport refuses write intent before touching media
(block_transport.rs `send_write`: `!entry.writable → ReadOnly` then
`!open.flags.can_write() → PermissionDenied`). Typed refusal everywhere
(`VfsError::ReadOnly` = -11 in the wire alphabet, error.rs:91).
No remount op exists (mount flags set only at `mount` / `mount_in_namespace`
:3856-3865 → `ns.mount` → `registry.allocate`; `resolve_with` reads
flags fresh each call — no cached-resolution path can drop RO).

**2. `remove_namespace` frees `visible_mounts`/MountIds — VERIFIED (happy
path; failure path is R-VFSCORE-REV-1-2).**
namespace.rs:392-411: `take()`s the view, frees every `visible_mounts`
id via `registry.free` (:407); mount-time allocate
`MountRegistry::allocate` is checked_add-bounded (:425-437) and the
mount rollback `let _ = registry.free(mount_id)` (:205) covers the
table-full mid-mount abort. Teardown census: a mount allocates exactly
one registry id + one `visible_mounts` cell — both freed; driver/fs
resources are per-driver, not per-mount (pool-owned), and open handles
outlive their namespace by design (POSIX-analogous — resolves fail
`NamespaceNotFound`, handles keep working on the driver mount).
`free` is `pub` with a comment contract (:452-458) — in-crate callers
limited to :205/:223/:407, all reviewed; the contract-violation path
is filed as R-VFSCORE-REV-1-2.

**3. `MockFsDriver::create` calls `fs.open_node` — VERIFIED.**
`create` at :704-795 ends `fs.open_node(node_id)?` (:775) after
`fs.create_file` — the returned handle is a real open node; the F-3
"two handles sharing a node_id with independent open_count" aliasing is
dead. Mint census — every `DriverHandle::new` in production code:
`open` :496→`open_node` :499; `duplicate_handle` :726→`open_node` :727;
`create` :773→`open_node` :775. Three mints, three `open_node`s — no
synthetic handles remain (test-only `DriverHandle::new(k)` literals
below :5366 build handles for test fixtures, exempt).

**4. `Region::contains` uses checked arithmetic — VERIFIED.**
memory.rs:88-99: `size == 0 → false`, `checked_add` on both `addr+size`
and `ptr+len` → `false` on overflow — the wrap→panic arm is dead.
Sibling geometry census: `read_path` :201-202's subtraction is guarded
by `contains` (proven `addr >= ptr`, `end <= region_end`, `len ≤ 4096`
wired length); `read_bytes`/`write_bytes` :257-283 use `saturating_sub`
+ `min`; `write_path` offsets bound through `contains`. No `wrapping_`
remains in region math. (MockFsDriver's cursor `wrapping_add` at
:575/:593 is a different surface — latent-dead: fs bounds refuse the
offsets that could wrap — not filed.)

**5. Minor/nit dispositions — spot-checked all eight, all verified:**
unlink-mount-root stays `IsDirectory` (server.rs:4612
`relative_path.is_empty()` guard — doc's self-defended order; POSIX-1
parity documented); `delivery_id == 0` refused client-side only
(client.rs:417/:506/:521/:612/:645 — wire stays valid, server :3105/:3118
`Ok` on unresolvable deliveries is parity); `VfsDirEntry::validate`
keeps `name_len == 0` legal with `validate_eof` carrying the EOF arm
(ipc.rs — bodies byte-identical as documented); inprocess read/write
stay inline with `req.validate()` floor (:230/:310); `seed_move_delivery`
tail-inserts via `rposition` (mock_transport.rs:271);
`PathRef` meta `flags != 0 → InvalidFlags` (path.rs:312-327);
`required_dac_bit` `Option`-typed fail-closed with `(Traverse,false)=>None`
(security.rs); `is_ok() == 0` closed alphabet (error.rs:27);
`VfsReplyHeader::validate` rejects out-of-alphabet codes (ipc.rs:347-352);
`OpenFlags` mask `0x07FF` (DIRECTORY in-mask); `SeekWhence #[repr(u8)]`;
`FileStat::validate` reserved+pad; `set()`→`VfsResult`/`Busy` and
`close()` catch-all (fd_table.rs); `read`/`readdir`/`write` client bounds
(`rsp.bytes > buffer.len → InvalidInput`, `u32::try_from`,
`u64::try_from`); `handle_readdir` `u32::try_from(state.offset)`;
`seek` `HandleKind`-discriminating `i128`; mock honesty battery
(claim/cancel/ack full-identity, per-handle seek cursor,
`MOCK_STAT_SIZE`-anchored End, `MOCK_READDIR_DONE`, real 64-slot table,
`unregister_driver` `Busy` on open_count>0 :933-939);
duplicate mounts `AlreadyExists` at both entries (:208-214/:245-251);
`NormalizedPath` manual `PartialEq` on `as_bytes()` (path.rs:125-135);
`strip_prefix` component-wise (:256-287); checked mints everywhere;
dead `checked_add(0)` gone (survives only as prose :2940).

## Axis dispositions (verified, not findings)

- **Gate ordering**: the RO gate runs BEFORE credential resolution and
  DAC in every mutating handler (gate :3940 vs creds :3949+). A
  non-privileged caller learns "mount is RO" from the refusal code —
  a mount-level fact, not a path-level disclosure; the order can't be
  bypassed because every mutation arm flows through the same single
  `resolve` site. Deliberate, defensible — disposition.
- **Flag provenance**: no remount op exists; flags set only at
  `mount()`/`mount_in_namespace`; `resolve_with` reads the registry
  entry fresh (no stale/copy path). `MountTable::resolve` and
  `NamespaceView::resolve` both populate `flags`.
- **Teardown ordering**: `resolve_with` skips `None` slots — a freed id
  left in a stale `visible_mounts` cell is invisible to resolvers
  (graceful skip, never a dangling dereference).
- **Pin vacuity (`r_vfscore_corr.rs`, 25 pins — all mechanism-bound,
  none vacuous), but two binding-strength weaknesses recorded**:
  `f1_read_only_plumbed_and_gated` asserts
  `count(".is_read_only()") >= 6` — a floor; one dispatch arm dropping
  its gate while an unrelated `is_read_only` appears elsewhere still
  passes. `f20_checked_mints` or's `mount.checked_add ||
  ns.checked_add` — a cross-file disjunct: one file's regression is
  masked by the other's survival. Both are now bound stronger in this
  lane's own pin file (per-handler sliced gates; per-file counts).
  Additionally `f5_open_ordering_no_leak` pins only the
  checks-`open_node` ordering — the truncate/create legs sit earlier
  and unbound, which is exactly where R-VFSCORE-REV-1-1 landed.
  (`f5`'s wording — "a driver-side check now runs before open_node" —
  stays true; the bound it doesn't cover is the class R-1 files.)

## Conformance anchors re-derived (merged truth `d7cfaca3`)

- `VfsOpcode::from_raw` alphabet 1..=18, no set_len/truncate op
  (ipc.rs:104-118); `_pad0`/`_pad1` zero-checked at :238/:352.
- `MountFlags::READ_ONLY = 1`, `from_bits` rejects unknown bits;
  `MountRegistry` 64-slot array + `find_free`/`checked_add` mint.
- `fd_table`: `set()` → `VfsResult` + `Busy` on Reserved/in-flight;
  `close()` consumes every entry-carrying state; `len()` counts
  in-flight (documented).
- `client.rs`: `rsp.validate()` on open/read/write/seek;
  `rsp.bytes`/`rsp.offset`/`rsp.handle` bounds;
  `delivery_id == 0` refusals ×5.
- `mock_transport.rs`: honest claim/cancel/ack lifecycle
  (NotFound/PermissionDenied/full-identity/retired→Ok parity);
  `send_seek` i128 cursor clamp; `send_readdir` EOF cursor.
- `block_transport.rs`: write-intent `PermissionDenied` after the
  `writable` gate — ADR-0008 write-in-place preserved.
- ipc: `ReadDirResponse::validate` error-vs-live-entry discrimination;
  all 7 `validate_path_ref_meta` call sites armed.

## Re-aim markers

`/* Re-aim (vfscore-rev) */` admits `|| <var>.starts_with("| vfscore-rev-1 |")`
(for U-ledger last-row and rows-after-mine pins) or
`|| <var>.trim() == "pub mod r_vfscore_rev1;"` (for lib.rs last-mod pins)
into every pin tripped by this lane's END placements — suite-driven,
one file per failure; own-row predicates untouched; admits land before
the cond-ending `,`.

## Verdict — REVISE `0c/0M/2m/2n`

All five claims verify in merged truth; no majors reopened. Two minors
in the audited class (mutation-before-admission inside `MockFsDriver::open`;
teardown `free` ordering on the contract-violation path) plus two notes
(doc drift; dead pin file in the farm). Next corrective should take
R-1 + R-2; the notes are one-line each.
