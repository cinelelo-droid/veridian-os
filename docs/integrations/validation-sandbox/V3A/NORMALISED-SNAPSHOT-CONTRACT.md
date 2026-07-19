# D3 — Normalised Snapshot Contract Audit

## Result: FAIL

## Evidence

### Existing SnapshotDto

Found in `veridian-trace/src/schema.rs`:

```rust
pub struct SnapshotDto {
    pub processes: Vec<u64>,
    pub contexts: Vec<u64>,
    pub num_handles: usize,
    pub num_deliveries: usize,
    pub next_id: u64,
    pub process_contexts: BTreeMap<u64, u64>,
    pub context_epochs: BTreeMap<u64, u64>,
    pub process_creds: BTreeMap<u64, u32>,
    pub handles: BTreeMap<u64, Vec<HandleSnapshotDto>>,
    pub deliveries: BTreeMap<u64, DeliverySnapshotDto>,
}
```

### Missing Contract Elements

- [ ] included state definition
- [ ] excluded/non-observable state definition
- [ ] ordering rules
- [ ] canonical encoding specification
- [ ] process/actor scope rules
- [ ] handle/open-file identity representation rules
- [ ] rights representation rules
- [ ] delivery state representation rules
- [ ] generation/epoch representation rules
- [ ] error/terminal-state representation
- [ ] nondeterministic field treatment
- [ ] digest/version semantics

## Conclusion

`SnapshotDto` is a trace serialization DTO, not a live VFS normalisation contract.
It does not define how two semantically equivalent live-VFS states map to the same canonical snapshot.

A debug dump or model-only snapshot is insufficient for D3.

## D3 = FAIL
