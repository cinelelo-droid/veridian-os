# VFS-1B Baseline

Preflight captured OUTSIDE the repository (before any VFS-1B file was
created): `/mnt/c/Users/leo1l/veridian-vfs-v1b-preflight/`.

| requirement | value | result |
|---|---|---|
| worktree | /mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree | ✓ |
| branch | vfs-integration | ✓ exact |
| HEAD | f560b7acdf6a3417456d6e76ad03be668c26b3b6 | ✓ exact |
| required parent | 9812fd3e339c3b8cffbfe93188bb7d4c43c6fefa (f560b7a^ is 9812fd3…'s child: chain f560b7a → 9812fd3 → 60e1376) | ✓ |
| status | empty | ✓ clean |

No divergence, no unrelated dirt.

## Commits produced

| commit | subject | scope |
|---|---|---|
| VFS-1B-A | feat(vfs): import bounded VFS state substrate | 7 paths: src/lib.rs (replaced) + six new canonical sources |
| VFS-1B-B | docs(vfs): close VFS-1B exact state evidence | docs/integrations/vfs-sandbox/V1B/** |

Note on VFS-1B-A: the commit was amended ONCE before the evidence commit to
carry the user-approved generated-shell correction (fd_table module-scoped
allowance; see GENERATED-SHELL-CONTRACT.md). Final VFS-1B-A hash:
`34184060afb347f9ffee77ca9bfb4436b1d63dcc`; parent
`f560b7acdf6a3417456d6e76ad03be668c26b3b6`. No amend occurred after the
evidence commit.
