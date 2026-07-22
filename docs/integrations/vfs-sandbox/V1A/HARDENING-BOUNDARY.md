# VFS-1A Hardening / Transport / Validation Boundary

## Untouched (proven, see TARGET-INVARIANTS.tsv + logs/v1a-invariants.*)

- kernel/ — 0 diff bytes between 60e1376 and VFS-1A-A
- bootloader/, init/, shared/, libveridian/ — 0 diff bytes
- .cargo/config.toml — blob identical (cc819711…)
- all other crates/ — 0 diff bytes
- hardening paths — 0 diff bytes (included in the protected-path proof)
- validation paths (docs/integrations/validation-sandbox/**) — 0 diff bytes
- docs/ring0/, tools/, tests/, scripts/, .github/ — 0 diff bytes
- V8 — 0 changed paths matching v8/V8 (V8 is not present in this repository)
- V0 evidence (docs/integrations/vfs-sandbox/V0/**) — 0 diff bytes

## Not implemented (per VFS-1A mandate)

- fd table, path/mount/namespace state
- server, client
- transport (in-process or otherwise)
- kernel IPC adapter
- validation adapter, normalized snapshot, ID mapping
- V8 components

## Gating status (unchanged by VFS-1A)

- Transport and kernel-sensitive phases remain SEPARATELY GATED.
- Validation Plane B remains BLOCKED until D1–D4 are re-audited
  (see V0 LIVE-MODEL-FIELD-COMPATIBILITY.tsv: D2/D3/D4 blocked rows).
- No validation model, root test, or V8 component was imported.
- The module-scoped `#[allow(dead_code)]` in the generated stage-1 shell is
  NOT a boundary claim; it self-retires when VFS-1B adds server.rs to the
  SAME crate.

## VFS-1B status

NOT STARTED. VFS-1A stopped exactly at the foundation slice.
