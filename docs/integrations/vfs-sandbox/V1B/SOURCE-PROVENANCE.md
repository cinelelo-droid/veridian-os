# VFS-1B Source Provenance

## Frozen source identities (re-verified before import)

| item | value | verified |
|---|---|---|
| canonical source-freeze commit | `c04034e238a4b1acb800988eaacff9fd91543059` | ✓ |
| freeze tree | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | ✓ |
| approved source bundle SHA256 | `ab8838c356676e8b5dc906795de6a921b2ffdd5a246fe40c0c844aa8a8a37c40` (274,561 B) | restated from V0.R2/R3 evidence (container not on disk) |
| approved reconstructed package SHA256 | `f7b2d47032a6461200d955efe8e57b879d168857f3c5edc1f1dd454e34c39d8b` (253,172 B) | restated as above |

Canonical bytes sourced via `git show c04034e:<path>` from the verified
reconstructed repository — NOT from a dirty worktree. Each file was verified
against blob id, SHA256, byte count, LF line count and `#[test]` count before
import, and by blob id + mode 100644 after `git add`.

## Six canonical files

| file | Git blob (required = actual) | SHA256 (actual) | bytes | LF lines | #[test] |
|---|---|---|---|---|---|
| src/fd_table.rs | bf7ecff1912b6b4c0205443ca743dc140e8f063f | 8d05be0ef95c5ff14da95a89e01b0507b7909a61dd890ba4a35dad8bc48a94a7 | 41476 | 1232 | 38 |
| src/path.rs | fb15a75001cf43a8a01d240cd87ed7e28e42de1f | 64b192ad7cf3ad54a6bc2c47a65636241e075cb19f5eae074b1cfa3747723091 | 20369 | 688 | 34 |
| src/memory.rs | 9407bdd421ebff1510ebf9582972f1038cd7f72d | c820583673adf6926c12d01a8fe0f5cf6bcedd2e91ef87c1274ff6b446d96028 | 17404 | 519 | 22 |
| src/mount.rs | 2aea224e1ff8ac5c2f3806d908927a73907defff | bf6e1d04961c6e40fe0e82d4e6b6de49dd4287a3bf366dd920cda6967a6a1f2a | 24781 | 794 | 19 |
| src/namespace.rs | e9966047101d7ab357ade65de90a966da6ebc6d6 | 768d79eb3d90542d1c358987dc1e9503dd75edfebcef12ee054085f39b3b1d1b | 29460 | 921 | 29 |
| src/fs_mock.rs | 8076882b6265d480c122b8061af1329be88475a5 | 66dfac582a31a4b0e63e6911c4cd86dc43e0f755518b69b021aae9ecc3af5b47 | 86612 | 2804 | 78 |

New canonical tests: 38+34+22+19+29+78 = **220**; staged total 326+220 =
**546** (confirmed by clean-room `cargo test`: 546 passed).

All six: Git mode 100644, no BOM, LF line endings. No formatting, rewriting,
visibility change or source-level lint attribute was applied. Machine-readable:
`IMPORT-MANIFEST.tsv`.
