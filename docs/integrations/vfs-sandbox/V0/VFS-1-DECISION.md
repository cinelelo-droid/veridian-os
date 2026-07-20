# VFS-1 Authorization Decision (V0.R1 — REPLACES V0 decision)

## Checklist

```
final reconstructed source matches the package content  = PASS (23/23 bytes)
patch provenance is exact                               = PASS (8e7cbdc4)
semantic/test inventories use final source              = PASS (18 opcodes, 1169 tests)
target compatibility backed by raw evidence             = PASS (path/blob excerpts)
first slice is exact and no-kernel                      = PASS
no hardening path modified (for authorized slice)       = PASS
validation/V8/root tests untouched                      = PASS
```

## Decision

```
VFS-1A = AUTHORIZED   (final wire/identity/protocol exact import, no-kernel)
later transport/kernel-sensitive phases = SEPARATELY GATED (not authorized)
```

Only the first exact no-kernel slice is authorized. Later phases are NOT
automatically authorized.

## ZIP container caveat

The exact ZIP container (666cde20…) was NOT FOUND; the package CONTENT was
recovered and the reconstructed source matches it byte-for-byte. Source
authenticity rests on that byte-for-byte verification. See
CANONICAL-SOURCE-DECISION.md.
