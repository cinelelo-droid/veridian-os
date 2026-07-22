# VFS-1A Source Provenance

## Frozen source identities (re-verified before import)

| item | value | verified |
|---|---|---|
| canonical source-freeze commit | `c04034e238a4b1acb800988eaacff9fd91543059` | yes (both the reconstructed repo and the proto-sandbox repo resolve it) |
| freeze parent | `8babec2548a9662358a0795f1be2ffddafffb9c9` | yes |
| freeze tree | `3a350c5bd48b3025d849ce2c6793c30bebeafbb3` | yes (identical in both repos) |
| approved source bundle SHA256 | `ab8838c356676e8b5dc906795de6a921b2ffdd5a246fe40c0c844aa8a8a37c40` (274,561 B) | restated from V0.R2/R3 evidence; container not present on disk; source authenticity rests on the git source-freeze objects, which ARE present and verified |
| approved reconstructed package SHA256 | `f7b2d47032a6461200d955efe8e57b879d168857f3c5edc1f1dd454e34c39d8b` (253,172 B) | restated as above |
| approved selected-layout feasibility package SHA256 | `dcc28782e9235a125d18c4e66dfb9e5c5523d16dbf375483678bd8e6caabebfd` (240,215 B) | located BY SHA256 (two verified copies); the generated stage-1 `Cargo.toml` and `src/lib.rs` were extracted from it |

## Canonical Rust bytes

Sourced from the git source-freeze `c04034e…` (preferred source per mandate),
via `git show c04034e:<path>` — NOT from any unverified dirty worktree.
Extracted bytes were verified three ways before and after import:

1. `git rev-parse c04034e:<path>` equals the required Git blob;
2. `sha256sum` of the extracted file equals the required SHA256;
3. after `git add`, `git ls-files -s` shows the SAME blob id staged with mode
   100644, and `sha256sum` of the worktree file still matches.

| file | Git blob (required = actual) | SHA256 (required = actual) |
|---|---|---|
| src/error.rs | `761edf6937f9f3c4f43ffda19c3c3afd229b40a7` | `6e26f18a8c1f18e98eaea9582e64012daef333b1dc4391340dadabb606a2cd75` |
| src/types.rs | `b230fc12b6f52ca753f48e3b914dde54ae6d7895` | `03d2edf91d2fb2019504c64a42efbf22db720d9d0c3d5f87f72b843667319975` |
| src/security.rs | `21345d99ab182af8c804b36804416e1386d5d837` | `b357c6c7d2cbce9930472de9d11fed891c1d114e0c14fb2deeb9a9ee4ed2b871` |
| src/ipc.rs | `f955166ef62e35320463322f362f61f4542a3657` | `a0dff2f58e316858e6cb85dd9d2db8917147417a74722940889a34192b74ba73` |

No line-ending conversion (bytes straight from `git show`), no `cargo fmt`
run (only `--check`, in the clean room), no visibility edit, no source-level
lint attribute added. Machine-readable: `IMPORT-MANIFEST.tsv`.
