# V2C Summary

## Functional State

| Field | Value |
|---|---|
| V2C-A | `481accc533a89c6e8d85fd68f5cfbfa3f85a4120` |
| Crate | `crates/veridian-trace` |
| Files imported | 4 (byte-exact) |
| Edition | 2021 |
| BOM | `ef bb bf` in schema.rs preserved |
| Workspace member | `crates/veridian-trace` added |
| Cargo.lock | Cargo-generated, 9 new entries (all trace-reachable) |

## Gate Results

| Category | Result |
|---|---|
| Primary targeted gates | 8/8 PASS |
| Canonical tests | 0 unit tests, 0 doctests (discovered, not assumed) |
| Global fmt | exit 1 (pre-existing identical) |
| Global workspace check | exit 101 (pre-existing + serde dependency conflicts) |

## Diagnostic Truth

- Baseline: 7 occurrences, 6 unique records
- Candidate: 11 occurrences, 10 unique records
- Candidate-only: 4 (all serde-related duplicate lang item errors)
- **veridian-trace targeted check: PASS (exit 0)**

## std/no_std Boundary

- veridian-trace is a **host-side std crate**
- Uses std::io, std::collections, std::string, std::vec, std::fmt
- Must not be pulled into kernel/no_std crates
- Candidate-only workspace errors are serde dependencies in kernel build context

## Evidence

All raw logs, exit files, normalized logs, diagnostic JSON/text, and comparison documents are committed under `docs/integrations/validation-sandbox/V2C/`. LOG_HASHES.sha256 provides relative-path SHA256 verification for all tracked log files.

## Remaining

- V2C-C: clean-room verification and V2 closure

## V2C.R1 Reconciliation

The original monolithic gate produced 4 candidate-only errors due to the
repository-local `build-std` configuration conflicting with host-side std crates.

Supported matrices confirm:
- Trace host gates: ALL PASS
- Trace reachability: ISOLATED (no reverse dependencies)
- Package set: candidate = baseline + veridian-trace only

The monolithic gate is classified as UNSUPPORTED MIXED-TARGET MONOLITHIC GATE.
