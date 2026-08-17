# S7a gates record (2026-08-16)

G1 host suite (sealed C-3 invocation, neutral CWD): 515 passed / 0 failed / 1 ignored
  (514 prior + 1 new PMM reservation/double-allocation synthetic test).
G2 builds: kernel x86_64-unknown-none default + r02b-i3ar2-linearizable rc=0;
  bootloader x86_64-unknown-uefi rc=0; cargo fmt --check rc=0.
G3 WS4-CANON-1 spot-check (boot-g34/): 1x smp1 + 1x smp2 + 1x smp4 all GREEN —
  smp1 CLASSIFICATION=BspOnly; smp2 PASS R2 Success aps=1 mask=0x3;
  smp4 PASS R2 Success aps=3 mask=0xf; every run: PMM reservation self-test
  passed (17 ranges), [PHASE2] platform manifest frozen marker with golden
  mask 0x1/0x3/0xf installed=true, #PF count = 0, exit 124 (expected idle
  terminal), full sidecars with ws4_* fields (WS4-CANON-1 env strings).
G4 S7 end-to-end with genuine install(): same boots — install=true marker +
  Phase 1 golden masks intact + verifier PASS.

Notes: two WSL VM restarts during gate execution destroyed session-local
/tmp artifacts mid-run (EVIDENCE-LOSS-1 pattern); all committed logs are from
complete wrapper-supervised re-runs on the durable run-root — no derived or
fabricated fields anywhere in the committed sidecars.

## G2 correction (S14 reviewer finding F-1)

The G2 line above ("… cargo fmt --check rc=0") was **red at S7a commit time**:
`cargo fmt --check` was rc=1 with exactly one diff site at
`bootloader/src/main.rs:188` — a single-line `log::info!` call (introduced at
`acb61ac`, S7a-2) that rustfmt 1.10.0-nightly (11177f2235) requires split,
still unformatted when `b37de80` (S7a-5) recorded "ALL GATES GREEN". No
behavior/build/boot/test evidence is affected (all independently re-verified
green), but a green-recorded gate must reproduce — no self-waiver.

Repaired at S14 correction commit
`f78183b11d6439326e8058f077625cdad3161bf2` (single-site `cargo fmt`; see
LEDGER-PHASE2.md `FMT-REGRESSION-1`). Corrected status re-asserted:
`cargo fmt --check` rc=0 tree-wide; kernel `x86_64-unknown-none` default +
`r02b-i3ar2-linearizable` rc=0; bootloader `x86_64-unknown-uefi` rc=0.
Original G2 text left unmodified above for traceability.
