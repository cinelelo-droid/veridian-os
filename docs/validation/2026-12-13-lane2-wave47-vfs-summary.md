# Lane 2 wave47: VFS serve-path coverage — freeze summary

Branch `orch47/lane2`, base `b7e0cbf0c` (wave46 tip), tip `02a3666c3`
before this doc. Status: TESTED only, nothing BOOTED. All work is in
one file, `crates/veridian-vfs-core/src/wire_transport.rs`
(+1655 lines, 0 deletions vs base).

## Commits (9)

| Commit | Coverage added (all via `serve_frame` + `QueueServeTransport`) |
|---|---|
| `51202804b` | Write on closed handle / RDONLY refused, double Close, zero mutation |
| `61872cbfd` | Negative seeks (Set/Cur/End) refused, seek beyond EOF, Seek/Stat on closed handle |
| `183f92819` | Stale handle after close+reopen refused on every op, no aliasing (monotonic handle values) |
| `2d51e1d96` | Directory lifecycle: mkdir duplicate, create in missing parent, readdir to exhaustion, rename two-path, rmdir non-empty |
| `219710260` | Path traversal clamped at root (`..` never escapes), duplicate slashes, relatives vs root, malformed paths `InvalidPath` |
| `5431ddffb` | Rename edges: onto existing (file/dir combos), dir into own subtree, missing source/parent, malformed, cross-dir ok |
| `a8136845d` | Unlink/rmdir while open (deferred reclaim, recreate same name no alias), type confusion both ways |
| `cb3675db2` | Capacity caps (8 dir entries, 8 data slots, 4096 B/file, 14 nodes): `NoSpace`/`FileTooLarge`, atomic, recovery without leak |
| `02a3666c3` | Malformed wire frames fail-closed: unknown opcode, oversized `path_len`, lying `frame_count`, unbound pid, trailer/aux0 mismatch, lying trailer `total_len`; recovery after |

## Production vs test-only

- Commits 1–8: test-only. No production code changed; no production
  defect found — serve behaviour was already correct in every family.
- Commit 9 (`02a3666c3`): one non-test change, in the test harness
  itself. The `QueueServeTransport` pump read `frame_count` from the
  header unbounded and sized its reassembly buffer with it (hostile
  `u32::MAX` → 256 GiB resize attempt), diverging from the guest
  production door loop (`init/src/main.rs`, `VFS_SERVER_MAX_FRAMES =
  130`). The pump now mirrors that bound and refuses
  `InvalidMessageSize` before the resize. Guest production code is
  untouched.

## Census flip for the integrator

- vfs-core (`veridian-vfs-proto --lib`): **1430 → 1439** (+9, one test
  per commit).
- Full suite re-run at freeze (scratch copy outside the workspace
  `.cargo/config.toml` because of the E0152 build-std trap,
  `CARGO_BUILD_JOBS=2`, `RUSTUP_TOOLCHAIN=nightly-2026-09-02`,
  `RUSTUP_AUTO_INSTALL=0`): **1439 passed; 0 failed; 0 ignored**,
  finished in 2.11s, exit 0. Scratch deleted after.
- `rustfmt --check` on `wire_transport.rs` shows only pre-existing
  diffs; none in wave47 lines.

## Notes

- Root unlink/rmdir at serve level answer `IsDirectory`/`Busy`
  (mount point), differing from the fs_mock `InvalidPath` guard;
  pinned as current behaviour, not a defect.
- No Truncate opcode exists on the wire (opcodes 1–18); nothing to pin.
- Runtime legs remain guest-unobserved until the first TCG boot.
