# D4 — ID Mapping Contract Audit

## Result: FAIL

## Evidence

### Search Results

```bash
grep -rn 'IdMapping|id.*mapping|map.*id' "$WT" --include="*.rs"
```

Result: Only unrelated memory mapping code found (bootloader paging, init frame mapping).

**No validation-model to live-VFS ID mapping contract found.**

### Required ID Classes (Missing)

- [ ] process/actor IDs
- [ ] security-context IDs
- [ ] file/object IDs
- [ ] open-file-description IDs
- [ ] handle/descriptor IDs
- [ ] delivery IDs
- [ ] request IDs
- [ ] generation/epoch IDs
- [ ] fault-point IDs

### Required Per-Class Rules (Missing)

- [ ] source domain
- [ ] target domain
- [ ] creation/allocation rule
- [ ] lifetime
- [ ] reuse rule
- [ ] generation/stale protection
- [ ] collision rule
- [ ] canonical serialization
- [ ] error on missing/stale mapping

## Conclusion

No ID mapping contract exists between validation-model IDs and live VFS IDs.

An ad-hoc cast or positional index assumption is insufficient for D4.

## D4 = FAIL
