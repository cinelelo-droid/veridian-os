# VFS-1C Hardening / Transport / Validation Boundary

## Untouched (proven: logs/v1c-invariants.*, TARGET-INVARIANTS.tsv)

- kernel/, bootloader/, init/, shared/, libveridian/, registry/, llm_agent/,
  vision_agent/, read_elf/ — 0 diff bytes between 90c3523 and VFS-1C-A
- .cargo/config.toml — 0 diff bytes
- all other crates/ (microtensor-*, veridian-validation-core,
  veridian-state-machine, veridian-fault-injection, veridian-trace) — 0 diff bytes
- hardening paths — 0 diff bytes
- validation paths (docs/integrations/validation-sandbox/**) — 0 diff bytes
- docs/ring0/, tools/, tests/, scripts/, .github/ — 0 diff bytes
- V8 — 0 changed paths (not present in this repository)
- V0, V1A and V1B evidence — 0 diff bytes
- root Cargo.toml / root Cargo.lock / crate Cargo.toml / ten prior canonical
  source files — blob-identical before/after

## Not imported / not implemented (verified absent at VFS-1C-A)

- `src/inprocess_transport.rs` — ABSENT (`git cat-file -e` fails); arrives in
  VFS-1D with the canonical full lib.rs
- real VeridianOS IPC transport / kernel IPC adapter — no implementation in
  the crate (symbol scan: 0 files). `mock_transport.rs` provides ONLY the
  `VfsTransport` trait and the in-crate `MockVfsTransport` used by the
  canonical all-target tests
- validation adapter/model/root tests — none
- V8 components — none

## Allowance status

Both temporary module-scoped allowances (security, fd_table) are REMOVED;
zero allowances remain anywhere in the crate; strict Clippy passes without
replacement (ALLOWANCE-RETIREMENT.md).

## Gating status (unchanged)

- Transport and kernel-sensitive phases remain SEPARATELY GATED.
- Validation Plane B remains BLOCKED until D1–D4 are re-audited.
- No validation model, root test, or V8 component imported.
- VFS-1D NOT STARTED. VFS-1C stopped exactly at the server/client/mock
  closure.
