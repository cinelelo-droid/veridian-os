# VFS Integration V0.R1 Summary (REPLACES V0)

## Outcome

- Final Stage 7G.R1 source: RECONSTRUCTED and AUTHENTICATED (base 8babec2 +
  final patch 8e7cbdc4, byte-for-byte equal to recovered package content).
- 8babec reclassified as BASE, not final.
- VFS-1A (final wire/identity/protocol, no-kernel): AUTHORIZED.
- Later transport/kernel phases: SEPARATELY GATED (not authorized).
- Validation Plane B: remains BLOCKED (D2-D4 re-audit after D1).

## Key corrected facts

| Item | V0 (wrong) | V0.R1 (correct) |
|---|---|---|
| source | 8babec = final | 8babec = base; final = base+patch |
| opcodes | 12 (POSIX-only) | 18 (incl. 6 handle-delivery) |
| tests | 825 | 1169 |
| handle delivery | absent | present |
| modified files | - | 8 functional (client/fd_table/inprocess_transport/ipc/lib/mock_transport/security/server) |
| source-freeze | - | c04034e2 (local provenance commit) |

## ZIP container caveat

Exact ZIP (666cde20…) NOT FOUND; package CONTENT recovered and verified
byte-for-byte (23/23). Source authenticity rests on that verification.

## No-go compliance

No source copied to target, no Cargo/kernel/libveridian change, no
validation-model/root-test/V8 import, VFS-1 not started.
