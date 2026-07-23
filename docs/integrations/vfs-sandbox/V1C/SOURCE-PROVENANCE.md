# VFS-1C Source Provenance

## Frozen source identities (re-verified before import)

| item | value | verified |
|---|---|---|
| canonical source-freeze commit | `c04034e238a4b1acb800988eaacff9fd91543059` | ✓ |
| freeze tree | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | ✓ |
| approved source bundle SHA256 | `ab8838c356676e8b5dc906795de6a921b2ffdd5a246fe40c0c844aa8a8a37c40` (274,561 B) | restated from V0.R2/R3 evidence |
| approved reconstructed package SHA256 | `f7b2d47032a6461200d955efe8e57b879d168857f3c5edc1f1dd454e34c39d8b` (253,172 B) | restated as above |

Canonical bytes sourced via `git show c04034e:<path>` from the verified
reconstructed repository — NOT from a dirty worktree. Each file was verified
against blob id, SHA256, byte count, LF line count and `#[test]` count before
import, and by blob id + mode 100644 after `git add`.

## Three canonical files

| file | Git blob | SHA256 | bytes | LF lines | #[test] |
|---|---|---|---|---|---|
| src/server.rs | c89d35a66252a179202e4bed944a83c14c2ebdd2 | 038565d8f1765daf68a9e6f51db68e5d105d15e9adca3bbfe81fdff28d79c3d9 | 676,934 | 19,195 | 367 |
| src/client.rs | adf40f863b15b1f734ed11c8ad8895f2028e8275 | 3190b678da2500ca0fb58baacdce6741f31914d6060cf879c8639dca9bbf3672 | 117,511 | 3,274 | 128 |
| src/mock_transport.rs | 77fe99d961ce5cb6c3e3e1b41b3a78147d377c28 | a19841537fb79f3177a981a676dff40d191c209546457bfb4caf17e02cf01994 | 73,267 | 2,089 | 41 |

New canonical tests: 367+128+41 = **536**; staged total 546+536 = **1,082**
(confirmed by clean-room `cargo test`: 1,082 passed; 0 failed; 0 ignored;
0 doctests).

All three: Git mode 100644, no BOM, LF line endings. No formatting,
rewriting, visibility change or source-level lint attribute was applied.
The canonical full `src/lib.rs` (freeze blob `c9b06a32…`) is NOT imported —
it also declares `inprocess_transport`, which is deferred to VFS-1D.

Machine-readable: `IMPORT-MANIFEST.tsv`.
