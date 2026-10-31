# R0.2B-I.3A — external KVM validation (WSL)

Status: **BLOCKED-EXTERNAL** (2026-07-16)

Host/implementation host and compile evidence for I.3A remain valid. This note
records the WSL2/QEMU/KVM attempt to close the remaining runtime matrix.

## Environment

| Item | Result |
|------|--------|
| Platform | WSL2 Ubuntu 26.04 on Microsoft Hyper-V (`Microsoft Hv`) |
| CPU | AMD Ryzen 5 7500F, flag `svm` |
| `/dev/kvm` | present, group `kvm`, `kvm-ok` success |
| modules | `kvm`, `kvm_amd` loaded |
| QEMU | 10.2.1; accelerators `tcg`, `mshv`, `kvm` |
| Host invtsc | CPUID `0x80000007.EDX.bit8 = 1` |
| Host frequency leaves | **absent**: max basic CPUID `0x0d` (no `0x15`/`0x16`) |

Persistent evidence package (logs, manifest, hashes):

```text
C:\Users\leo1l\veridian-evidence\r02bi3a-kvm
```

The `/tmp/veridian-r02bi3a-kvm.nGV8Qz` paths in the manifest are the original
WSL run paths. The copied package is authoritative; its three manifest
SHA-256 values match the persisted SMP=1, SMP=2, and SMP=4 serial logs.

### Handoff reproducibility note

The manifest's recorded commands use `-serial file:...` and omit
`-no-shutdown`, while the current reusable runner captures `-serial stdio` and
uses `-no-shutdown`. This is a runner-version metadata mismatch, not a result
mismatch: the manifest commands and hashes remain the authoritative record for
the completed runs. A future unblock run must record the runner revision and
the exact generated QEMU command together.

## What KVM proved

1. Nested KVM under WSL is usable (`-accel kvm`).
2. Default `-cpu host` **masks** invtsc (migratable host model) → guest sees
   `MissingInvariantTsc`.
3. `-cpu host,migratable=off` (or `+invtsc`) **unmasks the real host invtsc** →
   detection advances past invtsc.
4. Frequency derivation still fails with `MissingFrequency` because Hyper-V
   does not advertise CPUID leaves `0x15`/`0x16` to this guest.
5. Contractual pre-INIT path is correct: BSP-only, zero
   `[R02BI2] AP attempt published`, no INIT/SIPI deadlines, Success verifier
   fails, PreInitFallback verifier passes on `-smp 1/2/4`.

## What remains blocked

I.3A Success requires a validated architectural frequency. Without CPUID
`0x15`/`0x16` (or an equivalent architectural source already in the contract),
the guest cannot select `BootstrapClock::InvariantTsc`. Therefore:

- Success matrix `-smp 1/2/4 × 3` cannot pass
- Post-INIT fault injections cannot arm INIT
- Measured deadline / AP-online evidence cannot be produced on this host

TCG was not used as normative evidence. No contract change, no invtsc forge,
no frequency leaf synthesis, no production kernel edit.

## Runners added (environment only)

- `tools/run-r02bi3a-kvm.sh` — temporary ESP/OVMF under `RUN_ROOT`,
  `-accel kvm -cpu host,migratable=off -machine q35`
- `tools/verify-r02bi3a-log.sh` — bash port of `tools/verify-r02bi3a-log.ps1`

## Unblock path for Codex

Re-run the Success matrix on a host that simultaneously provides:

1. Working KVM (or bare-metal equivalent)
2. Guest-visible invtsc (`CPUID.80000007H:EDX[8]`)
3. Guest-visible TSC frequency via CPUID `0x15` and/or `0x16`

Bare-metal Linux on a CPU that fills those leaves, or a hypervisor that
pass-throughs them without synthesis, is sufficient. Do not advance I.3B
until Success + post-INIT FI + regressions pass under that profile.
