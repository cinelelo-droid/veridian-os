# D4 — ID Mapping Contract Audit (R3 Final)

## Result: FAIL

## R3 Evidence (self-describing command triplets)

| Evidence | Command file | Raw log | Exit |
|---|---|---|---|
| Target search | logs/r3-d4-target.command.txt | logs/r3-d4-target.raw.log | 1 (no matches) |
| Canonical search | logs/r3-d4-canonical.command.txt | logs/r3-d4-canonical.raw.log | 0 |

Classification: D4-RESULTS.tsv

## Findings

- No IdMapping/IdMap/map_*_id/model_to_real/real_to_model/normalize_id/
  canonical_id symbols in the target source.
- The canonical veridian-vfs-model defines model-internal typed IDs
  (ProcessId, SecurityContextId, HandleDeliveryId) as newtype wrappers.
- No mapping between model IDs and live VFS IDs exists.

## Conclusion

```
model-internal ID types exist;
no complete deterministic model/live mapping contract exists.
```

## D4 = FAIL
