# Lane-02 evidence — D3 file mutation ops (CREATE / DELETE)

Scope: extend the D3 wire protocol and the storage-d2 evidence chain
with file creation and deletion, end-to-end from the virtio-blk
driver's client through `vfs_server` into the mounted VRD1FS image.

## Wire additions (shared/src/d3_contract.rs)

- `D3_VFS_CREATE = 0x4B` — request `[op, name0..3, byte_len]` (6 words);
  the byte_len field at message word5 is gated on the received length
  (`out[2] >= 6`), the same convention as OPEN's optional flags word.
  Success replies ONE 8-word tagged message
  `[D3_VFS_CREATE, 1, byte_len, file_type, writable, 0,0,0]` — the STAT
  reply shape, op-tagged so the payload can never alias ERR/DONE.
- `D3_VFS_DELETE = 0x4C` — request `[op, name0..3]` (5 words, the STAT
  request shape). Success replies `[D3_VFS_DELETE, 1, byte_len,
  file_type, writable, 0,0,0]` reporting the removed entry's former
  attributes.
- `D3_VFS_CREATE_MAX_BYTES = D3_VFS_STAGE_BYTES (2048)` — the create
  length bound, pinned to the write-stage geometry so a create→write
  round always fits one commit stream.
- The `opcodes_are_distinct` contract test now covers both ops.

## Transport (crates/veridian-vfs-core/src/block_transport.rs)

- `D1_CREATE_MAX_BYTES = D3_MAX_STREAM_SECTORS * D1_SECTOR_SIZE` (2048).
- `next_free_lba()` — monotone tail allocation; the fixed layout has no
  free-space map, so delete-abandoned extents are never reused and a
  minted extent can never overlap a live entry or sector 0.
- `persist_entries()` — serializes a CANDIDATE table into a fresh
  superblock (magic, entry_count, re-derived writable mask, zero tail)
  and writes it through the sector writer BEFORE the live table
  commits: a failed device write leaves both sides untouched.
- `create_entry(name, byte_len)` — validates the name (non-empty,
  <=64B, ASCII, no '/'), bounds the length (1..=D1_CREATE_MAX_BYTES),
  rejects duplicates and a full six-entry table, zero-fills the minted
  extent through the writer in <=3-sector batches (a 2048-byte write
  would leave its tail past the provider stage's 2016-byte whole-chunk
  coverage — the batched split keeps every zero byte honest), then
  persists + commits. Created entries are writable by construction
  (create implies write intent).
- `delete_entry(name)` — refuses a live handle on the victim (Busy),
  compacts the table in superblock order, persists the candidate
  before commit, re-indexes handles on later entries, returns the
  victim's (byte_len, writable) for the tagged reply.

## Server (vfs_server/src/main.rs)

- `D3_VFS_CREATE` / `D3_VFS_DELETE` serve-loop arms behind the same
  mounted gate as every file op (unmounted → ERR); length gates reject
  truncated requests before the name/length fields are read; both reply
  with the op-tagged 8-word message on success and D3_OP_ERR otherwise.
- `client.rs`: `transport_mut()` ungated from cfg(test) — the mutation
  arms are a production consumer (a mutation op mints no fd; the
  transport itself enforces handle safety).

## Driver client chain (crates/virtio-blk-driver/src/main.rs)

- `vfs_create` / `vfs_delete` request helpers; `vfs_write_file` /
  `vfs_read_file` one-handle write and read rounds; `IMAGE_ENTRIES`
  ground truth; `list_matches` — a shared LIST walk that parses the
  record stream and requires exactly the expected (name, size) set.
- `mutation_ops(vfs_ep)` runs after `navigation_ops` and before the
  terminal park (the chain has no separate mount_churn phase — the
  persistence round-trip already covered unmount/remount; this ordering
  keeps every mount cycle starting from the image's four-entry table):
    create created.bin (512B, tagged reply checks created/len/type/
    writable) -> duplicate-create answers ERR -> write 48B
    CREATED_PATTERN -> readback: pattern + zero-fill + canary intact ->
    LIST matches the grown five-entry table (PASS files=5) ->
    delete (tagged reply reports former attributes) -> repeat delete is
    a clean ERR -> LIST back to four + STAT miss (PASS files=4).

## Serial markers (additive — appended at END of storage-d2 profile)

    '[D3] client create via server: PASS files=5',
    '[D3] client delete via server: PASS files=4'

The existing 32-marker storage-d2 sequence is byte-identical; the two
new entries are markers 33 and 34.

## Verification

- `cargo check -p veridian-shared|-p veridian-vfs-proto|-p vfs_server
  --target x86_64-unknown-none` and `-p virtio-blk-driver --features
  storage-d1` — all clean (see cargo-check-mutation.txt).
- Host wire tests (run from a neutral dir, not under the worktree's
  build-std config):
  `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
   --release d3_mount_chain` — 40 passed / 0 failed (was 33;
  host-d3-mount-chain.txt).
- vfs-core unit tests (crate copied outside the worktree to escape the
  build-std lang-item clash; RUST_MIN_STACK=16777216): `cargo test
  --release` — 1195 passed / 0 failed; block_transport subset 26/26
  (vfs-core-block-transport.txt).

## Gate

- `tools/ci-boot-smoke.ps1 -Profile storage-d2` NOT run on this host:
  qemu-system-x86_64 is not installed (PATH, Program Files, and scoop
  locations all empty) — live serial evidence requires a QEMU host.
  The profile list was extended additively so the next QEMU run
  exercises the new phase.
