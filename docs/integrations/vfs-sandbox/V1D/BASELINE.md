# VFS-1D Baseline

Preflight captured OUTSIDE the repository (before any VFS-1D file was
created): `/mnt/c/Users/leo1l/veridian-vfs-v1d-preflight/` (logs
`v1d-preflight-*`, `v1d-source-*`).

| requirement | value | result |
|---|---|---|
| worktree | /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree | ✓ |
| branch | vfs-integration | ✓ exact |
| HEAD | f2c7e7b009d6bb0a9089a386dd197b6aa684cec8 | ✓ exact |
| required parent | fde527d8e08eca0ee94ff508f84a819e791caefa | ✓ (f2c7e7b^) |
| status | empty | ✓ clean |
| diff --check | 0 lines | ✓ |
| root Cargo.toml baseline sha256 | 142a3e4e363df659750e92d2826d04715faa87e310bcb205c11c8745af8dab0d | recorded at preflight (`root-manifests.sha256`); verified identical post-import |
| root Cargo.lock baseline sha256 | 2f7fd7c11df85df6d4017756a882e96644726f1011c9e55bd5de53f93c0ba360 | recorded at preflight; verified identical post-import |

No divergence, no unrelated dirt.

## Commits produced

| commit | hash | subject | scope |
|---|---|---|---|
| VFS-1D-A | a7da5b579e62968cfdafbd7d48bc24e7f9c8a210 | feat(vfs): complete canonical VFS crate with in-process transport | exactly 4 paths: Cargo.toml (replaced), src/lib.rs (replaced), src/inprocess_transport.rs (new), examples/sizes.rs (new) |
| VFS-1D-B | (see SUMMARY.md) | docs(vfs): close VFS-1D canonical crate evidence | docs/integrations/vfs-sandbox/V1D/** |

Parent chain: VFS-1D-B → VFS-1D-A (a7da5b5) → f2c7e7b (VFS-1C.R1). No
earlier commit was amended.
