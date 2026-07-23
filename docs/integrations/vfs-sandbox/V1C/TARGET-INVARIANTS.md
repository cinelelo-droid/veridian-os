# VFS-1C Target Invariants

Proven by `git diff 90c3523e6da94e0e2c25109ed8790df9540932e7..5077710dd7701cc60efd1788a3257be0a58a5b64`
(VFS-1C-A against the VFS-1C baseline). Self-describing capture:
`logs/v1c-invariants.*` (exit 0).

## Functional delta — exactly the four allowed paths

```
crates/veridian-vfs-core/src/lib.rs            | modified (generated VFS-1C shell, d13d396a…)
crates/veridian-vfs-core/src/server.rs         | new (canonical blob c89d35a6)
crates/veridian-vfs-core/src/client.rs         | new (canonical blob adf40f86)
crates/veridian-vfs-core/src/mock_transport.rs | new (canonical blob 77fe99d9)
```

Paths outside the allowed four: **0**.

## Explicitly verified UNCHANGED

| item | proof | result |
|---|---|---|
| root Cargo.toml | blob fc625b1d… both sides (sha256 142a3e4e…) | identical |
| root Cargo.lock | blob 54dae316… both sides (sha256 2f7fd7c1…) | identical |
| crate Cargo.toml | blob e4f0606b… both sides (sha256 867a36c6…) | identical |
| ten prior canonical VFS files (error/types/security/ipc/fd_table/path/memory/mount/namespace/fs_mock) | blob equality per file (761edf69/b230fc12/21345d99/f955166e/bf7ecff1/fb15a750/9407bdd4/2aea224e/e9966047/8076882b) | all identical |
| .cargo/config.toml, kernel/, bootloader/, init/, shared/, libveridian/, registry/, llm_agent/, vision_agent/, read_elf/, all other crates/, tools/, tests/, scripts/, .github/, docs/ring0/, validation paths, V0/V1A/V1B evidence | combined diff bytes | **0** |
| V8 paths | changed-path scan | 0 (not present in repo) |

## Explicitly verified ABSENT at VFS-1C-A

| item | proof | result |
|---|---|---|
| src/inprocess_transport.rs | `git cat-file -e 5077710:crates/veridian-vfs-core/src/inprocess_transport.rs` | absent |
| real/kernel transport implementation | grep for kernel-IPC-adapter/real-transport symbols in the crate at VFS-1C-A | 0 files |

Machine-readable: `TARGET-INVARIANTS.tsv`.
