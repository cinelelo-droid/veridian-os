# VFS-1B Target Invariants

Proven by `git diff f560b7acdf6a3417456d6e76ad03be668c26b3b6..34184060afb347f9ffee77ca9bfb4436b1d63dcc`
(VFS-1B-A against the VFS-1B baseline). Self-describing capture:
`logs/v1b-invariants.*` (exit 0).

## Functional delta — exactly the seven allowed paths

```
crates/veridian-vfs-core/src/lib.rs         | modified (generated VFS-1B shell, 23006a9d…)
crates/veridian-vfs-core/src/fd_table.rs    | new (canonical blob bf7ecff1)
crates/veridian-vfs-core/src/path.rs        | new (canonical blob fb15a750)
crates/veridian-vfs-core/src/memory.rs      | new (canonical blob 9407bdd4)
crates/veridian-vfs-core/src/mount.rs       | new (canonical blob 2aea224e)
crates/veridian-vfs-core/src/namespace.rs   | new (canonical blob e9966047)
crates/veridian-vfs-core/src/fs_mock.rs     | new (canonical blob 8076882b)
```

Paths outside the allowed seven: **0**.

## Explicitly verified UNCHANGED

| item | proof | result |
|---|---|---|
| root Cargo.toml | blob fc625b1d… both sides (sha256 142a3e4e…) | identical |
| root Cargo.lock | blob 54dae316… both sides (sha256 2f7fd7c1…) | identical |
| crate Cargo.toml | blob e4f0606b… both sides (sha256 867a36c6…) | identical |
| src/error.rs | blob 761edf69… both sides | identical |
| src/types.rs | blob b230fc12… both sides | identical |
| src/security.rs | blob 21345d99… both sides | identical |
| src/ipc.rs | blob f955166e… both sides | identical |
| .cargo/config.toml, kernel/, bootloader/, init/, shared/, libveridian/, registry/, llm_agent/, vision_agent/, read_elf/, all other crates/, tools/, tests/, scripts/, .github/, docs/ring0/, validation paths, V0 evidence, V1A evidence | combined diff bytes | **0** |
| V8 paths | changed-path scan | 0 (not present in repo) |
| server.rs / client.rs / inprocess_transport.rs / mock_transport.rs | `git cat-file -e 3418406:…` | all ABSENT (server remains unimported) |

Machine-readable: `TARGET-INVARIANTS.tsv`.
