# VFS-1B Hardening / Transport / Validation Boundary

## Untouched (proven: logs/v1b-invariants.*, TARGET-INVARIANTS.tsv)

- kernel/, bootloader/, init/, shared/, libveridian/, registry/, llm_agent/,
  vision_agent/, read_elf/ — 0 diff bytes between f560b7a and VFS-1B-A
- .cargo/config.toml — 0 diff bytes
- all other crates/ (microtensor-*, veridian-validation-core,
  veridian-state-machine, veridian-fault-injection, veridian-trace) — 0 diff bytes
- hardening paths — 0 diff bytes
- validation paths (docs/integrations/validation-sandbox/**) — 0 diff bytes
- docs/ring0/, tools/, tests/, scripts/, .github/ — 0 diff bytes
- V8 — 0 changed paths (not present in this repository)
- V0 evidence and V1A evidence — 0 diff bytes
- root Cargo.toml / root Cargo.lock / crate Cargo.toml / four VFS-1A source
  files — blob-identical before/after

## Not imported (per VFS-1B mandate; verified absent at VFS-1B-A)

- src/server.rs — ABSENT (server remains unimported until VFS-1C)
- src/client.rs — ABSENT
- src/inprocess_transport.rs — ABSENT
- src/mock_transport.rs — ABSENT
- kernel IPC adapter, validation adapter/model/tests, V8 — none

## Module-scoped allowance status

The `#[allow(dead_code)]` allowances on `pub mod security;` and
`pub mod fd_table;` are module-scoped (crate-level form prohibited and
absent) and remain until VFS-1C, where server.rs/client.rs join the SAME
crate and the allowances are removed (GENERATED-SHELL-CONTRACT.md).

## Gating status (unchanged)

- Transport and kernel-sensitive phases remain SEPARATELY GATED.
- Validation Plane B remains BLOCKED until D1–D4 are re-audited.
- No validation model, root test, or V8 component imported.
- VFS-1C NOT STARTED. VFS-1B stopped exactly at the state substrate.
