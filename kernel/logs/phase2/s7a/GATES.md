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
