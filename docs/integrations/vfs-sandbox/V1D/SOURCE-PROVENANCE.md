# VFS-1D Source Provenance

## Frozen source identities (re-verified before import)

| item | value | verified |
|---|---|---|
| canonical source-freeze commit | `c04034e238a4b1acb800988eaacff9fd91543059` | ✓ |
| freeze tree | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | ✓ (`logs/v1d-source-tree`) |
| verified reconstructed repository | `/mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-reconstructed` (HEAD = freeze commit, status clean; `logs/v1d-source-status`) | ✓ |
| approved source bundle SHA256 | `ab8838c356676e8b5dc906795de6a921b2ffdd5a246fe40c0c844aa8a8a37c40` (274,561 B) | restated from V0.R2/R3 evidence |
| approved reconstructed package SHA256 | `f7b2d47032a6461200d955efe8e57b879d168857f3c5edc1f1dd454e34c39d8b` (253,172 B) | restated as above |

Canonical bytes sourced via `git show c04034e:<path>` from the verified
reconstructed repository — NOT from a dirty worktree (status 0 bytes at
capture time). Each file was verified against blob id, SHA256, byte count,
LF line count and (for inprocess_transport) `#[test]` count before import
(`logs/v1d-source-blob-*`, preflight `staged-files.sha256`), and by blob id
+ mode 100644 after `git add`.

## Four canonical files imported by VFS-1D

| file | Git blob | SHA256 | bytes | LF lines | #[test] |
|---|---|---|---|---|---|
| src/inprocess_transport.rs | 4a4cc22663adbd1cff4dbf7675bbea8cdb09f9f9 | 92ece44d137408ff881b573d7acc5656fab787ce46292bc2d89afedf159d7aa2 | 165,871 | 4,584 | 87 |
| src/lib.rs (canonical full) | c9b06a32dfb3a6284fdd7ed2f1798f83d6520bbd | c7cd2d406f860d4a31ca6e1b63f56961928c7bac120af984120321cc55c218d5 | 7,199 | 142 | 0 |
| Cargo.toml (canonical full) | e74f0c2f562bbeaa896908b0aea3bc4b105d5a41 | 6472c521d7b2e06d533945649a79f271bdaff609f8668639be76a6ecd3ceb41f | 534 | 20 | 0 |
| examples/sizes.rs | c58a1c3f24cb9a1487f9e85ba61ac04cf7e5d524 | 57b3aee6a2ced4e4442960353f41c074701d76847355f87f26d542aa6c694f04 | 76 | 3 | 0 |

All four: Git mode 100644, no BOM, LF line endings. No formatting,
rewriting, visibility change or source-level lint attribute was applied.

## Canonical lib.rs verification

- declares `pub mod inprocess_transport;` (line 88);
- contains all canonical public re-exports (client, error, fd_table,
  fs_mock, `inprocess_transport::InProcessVfsTransport`, ipc, memory,
  mock_transport, mount, namespace, path, security, server, types);
- contains ZERO `dead_code` allowances (grep count 0);
- preserves the canonical crate documentation and the canonical doctest
  (one ```` ```rust ```` block in the crate docs — the single doctest).

## Canonical Cargo.toml verification

The canonical manifest replaces the generated stage-1 manifest (sha256
`867a36c6fd357955cfa895966ab7305560b56f10faea8944f1c0fd867dfe87c6`,
verified present at baseline). Relative to it, the canonical manifest adds
only canonical comments and the `[[example]] name = "sizes"` section. It
retains: dependencies = none, `default = []` features, package name
`veridian-vfs-proto`.

## New canonical tests

inprocess_transport.rs contributes **87** `#[test]` functions; staged total
1,082 + 87 = **1,169** unit tests (confirmed by clean-room `cargo test`:
1,169 passed; 0 failed; 0 ignored) plus the canonical doctest (1 passed).

Machine-readable: `IMPORT-MANIFEST.tsv`, `CANONICAL-CRATE-CLOSURE.tsv`.
