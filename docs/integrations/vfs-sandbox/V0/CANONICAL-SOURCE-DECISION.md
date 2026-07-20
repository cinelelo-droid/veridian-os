# Canonical Source Decision

## Outcome: A — Exact clean Git source recovered

The expected Stage 7G.R1 final commit object exists and is clean:

```
path (authoritative worktree) =
/mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-authoritative

source repository =
/mnt/c/Users/leo1l/veridian-vfs-proto-sandbox

commit =
8babec2548a9662358a0795f1be2ffddafffb9c9

parent =
d98681a1fe956576161b600a0df7943e6f6b8869 (phase-4g-complete)

tag =
phase-4h-complete

subject =
phase 4H: add attenuated capability delegation
```

## Authentication

- The commit object `8babec25…` is present and its full hash matches the
  expected value exactly.
- The parent chain is intact (parent = d98681a1, phase-4g-complete).
- The source repository working tree is DIRTY (5 modified files), so it was
  NOT used as source. Instead a fresh detached authoritative worktree was
  created from the clean commit object at
  `/mnt/c/Users/leo1l/veridian-vfs-stage7g-r1-authoritative`, which is CLEAN.
- No rejected/dirty descendant is substituted.

## Consequence

```
canonical source = exact Git object/worktree
VFS-1 may be authorized after compatibility audit
```

## Note on the final audit ZIP

The expected final audit ZIP
(`veridian-vfs-stage7g-r1-documentation-reconciliation-v1-final-audit.zip`,
expected SHA256 `666cde20…`) was NOT FOUND at the checked locations. An
extracted audit directory with the same name prefix exists. Because the exact
Git source was recovered independently, the missing ZIP does not block V0; it
is recorded as NOT FOUND and not synthesized.
