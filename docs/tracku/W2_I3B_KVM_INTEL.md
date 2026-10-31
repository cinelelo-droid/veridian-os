# W2-I3B-KVM-INTEL — KI-7: the I.3B re-attempt's Intel half, run

Mission: produce the parked KI-7 leg — *"I.3B multi-AP KVM matrix
(WS4-CANON-1 + T1 storm)"* (kernel/logs/r41-k/NOTES.md Intel column,
roadmap-41.4 verbatim; carrier: "`-smp` multi-vCPU KVM on vmx silicon —
the fixture shape is the R0.2B R2 baseline's, verbatim"). This box is
nested-VMX KVM on Intel Xeon Platinum 8559C (`kvm_intel nested=Y`,
`/dev/kvm` rw, `grep -c vmx /proc/cpuinfo` = 16, QEMU 6.2.0 + OVMF 4M +
mtools). Runner: `tools/run-w2-i3b-kvm.sh` (clone of
`tools/run-r02bi3ar2-kvm.sh`, svm→vmx gate swapped; `--cpu` records the
carrier verbatim in every cmd.txt sidecar).

All serial logs are committed under `kernel/logs/w2-i3b-kvm-intel/` —
verbatim captures, none trimmed.

## Carrier disclosure (read first)

The WS4-CANON-1 carrier `-cpu host,migratable=off` cannot produce a
usable frequency contract on this host: QEMU 6.2 under nested VMX takes
the L1 host's CPUID leaves verbatim, and this host exposes leaf 0x15 as
`eax=0 ebx=0 ecx=0` and leaf 0x16 as all-zero (both present-but-zeroed —
zero-hypervisor camouflage). The kernel's designed fail-closed posture
rejects a corrupt-present leaf 0x15 as `ZeroDenominator` (only a
fully-absent leaf routes to `MissingFrequency` → the F.0E HPET
temp-enable calibration fallback), so every canonical-shape boot
deterministically lands `bootstrap clock unavailable error=
ZeroDenominator; BSP-only before INIT`. Recorded verbatim at
`env-gate/smp{2,4}-run01.log`.

The leg was therefore run on the closest accommodation that still runs
on real vmx silicon under KVM: `-cpu Icelake-Server-v5,+invtsc` — a
named Intel model whose leaf table QEMU synthesizes itself (leaf 0x15
absent → `MissingFrequency` → the designed HPET-calibration path fires:
`frequency source selected source=hpet-calibrated`), with `+invtsc`
unmasking the real invariant-TSC bit the named model leaves masked.
Evidence class: **KVM-Intel (named-model carrier Icelake-Server-v5,
+invtsc)** — real multi-vCPU contention on vmx silicon; recorded
verbatim, never rounded to "host".

## Verdicts

| Leg | Shape | Reps | Result |
|---|---|---|---|
| env-gate (canonical carrier) | `-cpu host,migratable=off`, `r02b-i3ar2-linearizable` | smp2×1 + smp4×1 | deterministic `ZeroDenominator` → BSP-only (no panic, no AP online) — env bound, not a kernel failure |
| KI-7 multi-AP | `Icelake-Server-v5,+invtsc`, `r02b-i3ar2-linearizable` | **smp2×5** | 5/5 `PASS: R2 Success aps=1 mask=0x3` (strict verifier) |
| KI-7 multi-AP | same carrier | **smp4×5** | 5/5 `PASS: R2 Success aps=3 mask=0xf` (strict verifier) |
| T1 storm | same carrier, `+bringup-self-tests,r01s-alloc-storm` | **smp4×5** | 5/5 `[R01S] alloc storm: PASS cpus=4 claims=32 all distinct` + `mask=0xf` + deadline protocol passed — then deterministic KERNEL PANIC (d-W2I3B-2 below) |

Every passing rep carries the full ordered quadruple per AP
(`AP Online arbitration won` → `Online commit completed` → `online mask
updated` → `AP deadline honored`) with per-AP attempt epochs, the
`[R02BI3AF] calibration samples stable … median_hz≈2.40e9` F.0E
transaction (temp-enable → calibrate → restore →
`HPET configuration restore verified` before first INIT), and the
`architectural deadline protocol passed` line. Exit 124 = EXPECTED
idle-boot terminal (timeout 90s, canonical).

## REAL findings

**d-W2I3B-1 — FIXED: `pci::ecam::install_door_mcfg` called without the
`pci` feature gate** (`kernel/src/main.rs`). Base head built a broken
`r02a1-topology-reconcile`-family profile: `mod pci` is
`#[cfg(feature = "pci")]`-gated but the A-32-4 Phase-32.1 mcfg persist
call (commit 6cd8d32c) was unconditional — E0433 on any feature set
without `pci`. One-line fix: `#[cfg(feature = "pci")]` on the `if let`
(the `collect_endpoint_irq_probes`/`collect_endpoint_bar_probes` gating
convention). Pinned: `defect_d_w2i3b1_mcfg_pci_gate`.

**d-W2I3B-2 — DISCLOSED (not fixed): bringup-self-test suite exhausts
the bootstrap untyped budget.** Deterministic on all 5 storm reps and —
isolated — on `bringup-self-tests` *without* the storm
(`isolation/run01.log`, same panic): after `[SOLO] deferred proofs (T6,
T8b, usercopy hygiene): PASS`, `cspace_dispatch_self_test`'s
`create_process_root_cspace()` fails:

```
╔══════════════════════════════════════════════════╗
║            KERNEL PANIC                          ║
╠══════════════════════════════════════════════════╣
║ Location: kernel/src/syscall/mod.rs:7519: 57
║ Message:  self-test CSpace root allocation: "failed to allocate bootstrap untyped memory"
╚══════════════════════════════════════════════════╝
```

Every SystemManager root allocates ~7 order-10 (4 MiB) buddy blocks
(1 bootstrap + 1 frame + 5 agent-mem untypeds, cap/space.rs:2191);
sibling self-tests earlier in `run_bringup_self_tests` consume the pool,
so the 6th member's root allocation fails. The storm is exonerated:
verdict prints (`claims=32 all distinct`) before the panic, and the
panic reproduces identically without `r01s-alloc-storm`. This is a
latent suite defect — the `bringup-self-tests` + `r01s-alloc-storm`
combo was authored but unreachable on TCG (invtsc gate), so this leg is
its first execution anywhere. Not fixed on this lane: the failure lives
in self-test resource accounting outside the leg's subject machinery
(smp/deadline/storm), and touching cap accounting to make the suite fit
would perturb exactly the surface these tests pin. Strict verifier
output recorded verbatim in `storm-smp4/runNN.verify.txt`
(`FAIL: forbidden: KERNEL PANIC` — accurate for the run's terminal
state; the leg's verdict markers precede the panic).

**d-W2I3B-3 — DISCLOSED environment bound (not a kernel defect)**: the
canonical `-cpu host,migratable=off` carrier cannot expose a valid leaf
0x15/0x16 on QEMU 6.2 nested VMX against this host (`tsc-frequency=`
does not synthesize leaf 0x15 under `-cpu host`; named models don't
gain invtsc from `tsc-frequency` alone — `+invtsc` required). The
fail-closed `ZeroDenominator`/`BSP-only before INIT` contract observed
on `env-gate/` runs is the designed posture, recorded verbatim.

## HOLD posture

The I.3B HOLD trails the evidence per the authored rule: the multi-AP
machinery (INIT/SIPI arbitration → online commit → deadline honored)
passes 10/10 on real Intel KVM multi-vCPU contention, and the T1 storm
passes 5/5 with all four CPUs claiming disjointly. The canonical-carrier
env bound (d-W2I3B-3) and the self-test panic (d-W2I3B-2) are disclosed
verbatim; reclassification is the integrator's call.
