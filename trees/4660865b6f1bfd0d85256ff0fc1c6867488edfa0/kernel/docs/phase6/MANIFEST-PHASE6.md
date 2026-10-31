# MANIFEST-PHASE6.md — Phase 6 evidence manifest

Evidence artifacts for the Phase 6 closure, with content hashes at
closure time (branch `solo-integration`):

| Artifact | What it proves |
|---|---|
| `kernel/logs/solo-integration/roottask-boot.cmd.txt` | S4-tail: first real component boot (pin, spawn, ring-3 liveness, granted-untyped authority) + PMM deadlock diagnosis |
| `kernel/logs/solo-integration/provider-swap-boot.cmd.txt` | S6-close: two-frame collection, provider-swap (manifest-pure provider set), atomicity before/after |
| `kernel/logs/solo-integration/phase6-validator.cmd.txt` | S7: twin validator output (13 PASS + 2 BLOCKED-on-host), fuzz totality numbers |
| `kernel/logs/solo-integration/storm-tcg-attempts.cmd.txt` | T1/WS4-CANON-1: TCG cannot expose invtsc; R2 fails safe BSP-only (KVM-only gate) |
| `tools/validate_phase6.sh` + `tools/validate_phase6.ps1` | Twin validators (byte-identical contract; bash executed natively here) |
| `kernel/tests/phase5-component-manifest/src/consumer_fuzz.rs` | S7 consumer fuzz harness |
| `kernel/payloads/roottask/` | The pinned RootTask ELF + its manifest |
| `kernel/payloads/provider_svc/` | The second pinned component + two-frame manifest |
| `kernel/docs/phase6/COMPONENT-ABI.md` | S5: the documented component ABI (UNSTABLE) |

Host-gated evidence NOT yet producible in the sandbox (no waiver; run on
the user's host and append here):

- WS4-CANON-1 23/23 matrix (KVM): `tools/run-r02bi3ar2-kvm.sh` with
  `--features r02b-i3ar2-linearizable,bringup-self-tests,r01s-alloc-storm
  --smp 4` expecting `[R01S] alloc storm: PASS cpus=4 claims=32 all
  distinct` (3×smp1 + 10×smp2 + 10×smp4).
- PS1 twin native execution + `cmp` against the bash output
  (PowerShell 5.1, Windows/WSL host).
