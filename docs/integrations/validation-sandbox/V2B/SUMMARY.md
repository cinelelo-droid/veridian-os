# V2B Summary

## Functional State

| Field | Value |
|---|---|
| V2B-A | `7e089a5d60822f31a552013a60b85174fc47d7ad` |
| Crate | `crates/veridian-fault-injection` |
| Files imported | 2 (byte-exact) |
| Edition | 2021 |
| BOM | `ef bb bf` preserved |
| Workspace member | `crates/veridian-fault-injection` added |
| Cargo.lock | Cargo-generated, single new entry |

## Gate Results

| Category | Result |
|---|---|
| Primary targeted gates | 8/8 PASS |
| Canonical test | `test_fault_controller` — 1 passed, 0 failed |
| Global fmt | exit 1 (pre-existing identical) |
| Global workspace check | exit 101 (pre-existing, 0 candidate-only errors) |

## Diagnostic Truth

- 7 diagnostic occurrences per log (baseline and candidate)
- 6 unique diagnostic records per set
- Candidate-only unique records: **0**
- Baseline unique set equals candidate unique set

## Evidence

All raw logs, exit files, normalized logs, diagnostic JSON/text, and comparison documents are committed under `docs/integrations/validation-sandbox/V2B/`. LOG_HASHES.sha256 provides relative-path SHA256 verification for all tracked log files.

## Remaining

- V2B-C: Fresh clean-room verification and evidence closure
- V2C: `veridian-trace` (not started)
