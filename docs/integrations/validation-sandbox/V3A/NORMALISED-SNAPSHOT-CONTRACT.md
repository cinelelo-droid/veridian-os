# D3 — Normalised Snapshot Contract Audit (R3 Final)

## Result: FAIL

## R3 Evidence (self-describing command triplets)

| Evidence | Command file | Raw log | Exit |
|---|---|---|---|
| Target search | logs/r3-d3-target.command.txt | logs/r3-d3-target.raw.log | 0 |
| Canonical search | logs/r3-d3-canonical.command.txt | logs/r3-d3-canonical.raw.log | 0 |
| Schema blob | logs/r3-d3-schema-blob.command.txt | logs/r3-d3-schema-blob.raw.log | 0 |
| Schema SHA256 | logs/r3-d3-schema-sha.command.txt | logs/r3-d3-schema-sha.raw.log | 0 |

## Canonical trace schema identity

```
trace schema blob =
328bd4d305d048cf720ef2fab7f810d7793013ea

SHA256 =
130edff7192dd0b426a3c52e015e4b9fa512bbb053beffd22d4b8f0dc1a12a16
```

## Match classification

- `SnapshotDto`, `HandleSnapshotDto`, `DeliverySnapshotDto` = trace
  serialization DTOs (veridian-trace/src/schema.rs).
- Model snapshot types exist only inside veridian-vfs-model.
- No live-VFS normalized snapshot contract exists.

## Conclusion

```
SnapshotDto is a serialization DTO;
no authoritative normalized live-VFS snapshot contract exists.
```

## D3 = FAIL
