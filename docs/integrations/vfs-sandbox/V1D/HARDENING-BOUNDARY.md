# VFS-1D Hardening Boundary

VFS-1D imports ONLY the canonical in-process transport and completes the
canonical crate file set. It is a byte-exact import round with a ZERO
functional delta beyond the four canonical files.

## Not implemented and not modified in VFS-1D

- real VeridianOS IPC transport — NOT integrated;
- kernel IPC adapter — NOT integrated;
- service startup integration — NOT integrated;
- libveridian transport adapter — NOT integrated;
- validation adapter / validation model / root tests — untouched
  (`docs/integrations/validation-sandbox/` 0 diff bytes);
- V8 — untouched;
- hardening paths — untouched;
- root `Cargo.toml` / `Cargo.lock` / `.cargo/config.toml` — byte-identical;
- the fourteen files of the crate that pre-date VFS-1D: 13 modules
  byte-unchanged; lib.rs replaced by its canonical full form (also
  freeze-byte-identical).

## Transport status after VFS-1D

| transport | status |
|---|---|
| `MockVfsTransport` (test mock) | integrated since VFS-1C (canonical, unchanged) |
| `InProcessVfsTransport` (in-process) | integrated by VFS-1D (canonical, byte-exact) |
| real VeridianOS IPC transport | NOT integrated — separately gated future phase |
| kernel IPC adapter | NOT integrated — separately gated future phase |

Transport and kernel-sensitive phases remain SEPARATELY GATED. No
hardening, V8, validation-model or root-test path changed (see
TARGET-INVARIANTS.tsv).
