# V2C Source Audit

## File Inventory

| File | Git Blob | SHA256 | Bytes | Lines | BOM | Mode |
|---|---|---|---|---|---|---|
| Cargo.toml | 89388aa0 | 16fe4204... | 223 | 9 | none | 100644 |
| src/io.rs | 526decc5 | 6aeba1e3... | 11386 | 330 | none | 100644 |
| src/lib.rs | 26a75c6d | 7fc3c8ad... | 63 | 5 | none | 100644 |
| src/schema.rs | 328bd4d3 | 130edff7... | 4696 | 161 | utf8-bom | 100644 |

## Package

- Name: veridian-trace
- Version: 0.1.0
- Edition: 2021
- Crate type: lib

## Dependencies

```toml
[dependencies]
veridian-validation-core = { path = "../veridian-validation-core" }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
```

Classification: **A** (direct versioned serde/serde_json) — preserve canonical manifest exactly.

## std/no_std Boundary

- Uses `std::io`, `std::collections`, `std::string`, `std::vec`, `std::fmt`
- Host-side std crate
- Must not be pulled into kernel/no_std crates

## Public API

- `TraceWriter<W: Write>` — trace file writer
- `TraceReader<R: Read>` — trace file reader
- `replay_and_compare()` — full replay library API
- `shrink_trace()` — trace shrinker
- Schema types: TraceHeader, TraceStep, TraceEntry, SnapshotDto, etc.
- `DIGEST_ALGORITHM` constant
- `compute_digest()` function

## Schema Version Handling

- Schema version: 1
- `read_header()` rejects schema_version != 1
- `replay_and_compare()` rejects schema_version != 1

## Unknown Version Handling

- Returns `std::io::Error` with `InvalidData` kind
- Error messages: "Unknown schema version", "bad schema"

## Serialization Format

- JSON Lines (newline-delimited JSON)
- Uses serde_json

## Tests

- Unit tests: 0
- Doctests: 0
- Assertion sites: 0
- Ignored tests: 0

## Unsafe / Panic / Todo

- unsafe: none
- panic!: none
- todo!: none
- unimplemented!: none

## VFS/Root-test Dependencies

- None found ✓
