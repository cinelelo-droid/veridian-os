# D2 — RealVfsAdapter Contract Audit (R3 Final)

## Result: FAIL

## R3 Evidence (self-describing command triplets)

| Evidence | Command file | Raw log | Exit |
|---|---|---|---|
| Target search | logs/r3-d2-target.command.txt | logs/r3-d2-target.raw.log | 1 (no matches) |
| Canonical search | logs/r3-d2-canonical.command.txt | logs/r3-d2-canonical.raw.log | 0 |
| Adapter blob | logs/r3-d2-adapter-blob.command.txt | logs/r3-d2-adapter-blob.raw.log | 0 |
| Adapter SHA256 | logs/r3-d2-adapter-sha.command.txt | logs/r3-d2-adapter-sha.raw.log | 0 |

## Canonical adapter identity

```
path =
crates/veridian-adapters/src/lib.rs

Git blob =
49ae52c84d87a3acea5ce63d4123a7026cdb80f8

SHA256 =
61b213da9b4a910cf209cef9e3a1e399f30bb9490355b71b6f26a85cfbc4bb58
```

## Findings

- The canonical source defines a generic `SystemAdapter` trait with
  `map_operation`, `map_outcome`, `map_snapshot`, `ignored_fields`.
- `RealVfsAdapterContract` is declared as `pub trait RealVfsAdapterContract:
  SystemAdapter {}` — a marker trait with no VFS-specific surface.
- The target worktree contains no adapter (veridian-adapters is not imported).

## Conclusion

```
RealVfsAdapterContract is a marker trait;
the exact live-VFS semantic contract does not exist.
```

## D2 = FAIL
