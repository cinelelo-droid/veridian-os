# Hardware support policy

## R0.2A MADT policy

MADT parsing is Tier 3 evidence: it describes firmware topology safely but does
not establish generic APIC, x2APIC, IOAPIC, timer or SMP hardware support. The
current fixed AP bootstrap still assumes IDs 1--3. Hardware support cannot be
promoted from a shadow parse or from QEMU alone.

## R0.2B planned xAPIC bootstrap profile

R0.2B does not promote any SMP hardware tier. Its proposed 1.0 profile is
UEFI/ACPI with valid MADT, a BSP executing in xAPIC mode, and up to four
enabled type-0 Local APIC records whose IDs fit the xAPIC 8-bit ICR destination.
Sparse IDs are expected through an explicit logical-to-APIC map; contiguous IDs
are not required. Type-9/x2APIC, IDs above 255, BSP x2APIC mode, hotplug, NUMA
and changed routing are unsupported and select BSP-only rather than a partial
SMP claim.

QEMU `-smp 1/2/4` is planned evidence for this bounded profile only. Tier
promotion requires documented real UEFI/ACPI xAPIC hardware, firmware settings,
reproducible MADT identity/epoch logs and failure behaviour. x2APIC needs a
separate design, implementation and hardware matrix.
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir suporte global como matriz de evidência, não como o computador de desenvolvimento.

## Estado e âmbito

**Experimental.** Perfil desejado: x86-64, UEFI, ACPI, PCIe, Intel VMX/EPT, AMD SVM/NPT, Intel VT-d, AMD-Vi, APIC, futuro x2APIC, MSI/MSI-X e SMP.

| Tier | Significado | Critério |
| --- | --- | --- |
| 1 | Hardware real testado regularmente | Boot, stress e regressão documentados |
| 2 | Esperado compatível | Código/gates compatíveis, sem matriz completa |
| 3 | Experimental ou não suportado | Apenas build, parsing ou log histórico |

## Evidência atual

- Desenvolvimento: AMD Ryzen 5 7500F em Windows; SVM tem log histórico, não reprodução atual.
- VMX não é testável nessa CPU AMD; hardware Intel é **Unknown**.
- `kernel/src/acpi/mod.rs` implementa MADT, HPET (F.0) e FADT/PM Timer (F.0W); SRAT ainda ausente.
- AP bootstrap assume CPUs 1–3 e trampoline `0x8000`: `kernel/src/arch/x86_64/smp.rs:250-347`.
- x2APIC, MSI/MSI-X e interrupt remapping são Missing.
- Boot sem IOMMU pode existir; passthrough continua desativado.

## Critérios Tier 1

Exigir hardware identificado, firmware/configuração, comando reproduzível, log de sucesso, regressão, comportamento de falha e cobertura SMP.

## Decisões pendentes, limitações e atualização

Definir perfis mínimos Intel/AMD antes de prometer suporte. Atualizar por run de hardware; não promover Tier por compilar ou existir QEMU.

## R0.2B-I.3A pre-IF deadline evidence

The selected result remains an invariant TSC. CPUID 0x15/0x16 are preferred;
where both leaves are absent, I.3A-F may calibrate that same invariant TSC
against a temporary HPET enable and publish no HPET clock. TCG in the local
QEMU 10.2 build explicitly reports that it cannot
provide CPUID.80000007H.EDX.invtsc, so its `-smp 1/2/4` boots are evidence for
the safe BSP-only preflight path, not an SMP promotion. The available WHPX
backend faults in OVMF before the kernel. PIT remains unsupported as a
calibration source. HPET is a **read-only F.0 calibration prerequisite**
(see `R0_2B_I3AF0_HPET_PREREQUISITE_CONTRACT.md`): discovery, narrow MMIO,
firmware-enabled counter observation. It is not yet a TSC frequency claim.
ACPI PM Timer is a **read-only F.0W watchdog** (`R0_2B_I3AF0W_PM_TIMER_WATCHDOG_CONTRACT.md`)
with fixed frequency 3 579 545 Hz; required before any temporary HPET enable.
F.0E may temporarily set ENABLE_CNF under that watchdog and must restore the
exact configuration snapshot before INIT (`R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md`).

External WSL/KVM evidence confirms KVM and guest-visible invtsc with
`-cpu host,migratable=off`, while the Microsoft Hyper-V guest exposes no CPUID
0x15/0x16 frequency leaves. The CPUID-only profile is therefore still
**BLOCKED-EXTERNAL** on this backend. I.3A is nevertheless **CLOSED via
I.3A-F on this backend**, because the accepted calibrated invariant-TSC path
has separately passed its full close-out matrix. This does not reclassify the
CPUID-only evidence or the independent historical legacy-deadline regression.
See `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`.
### R0.2B-I.3A-F
**CLOSED.** Invariant TSC required. CPUID 0x15/0x16 preferred; HPET temporary
enable only when both frequency leaves are absent. No HpetClock.

## Phase 37 — the emulated-VT-d containment promotion (2026-09-22, PLAN-PHASE37 37.5 — status text only)

This section records exactly what ran. Phase 37 promoted the IOMMU
containment path on the **emulated-VT-d** backend only — QEMU 6.2 TCG
`intel-iommu` (no KVM, no silicon): a guest-shaped out-of-bounds DMA
armed on the live-attached domain faulted at the emulated IOMMU and the
full verdict chain executed verbatim — FRCD record → door-boundary
drain **delivered** → `Quarantined` + `containment_confirmed=true` →
`SYS_DMA_DOMAIN_GETFAULT` typed record → A-16-5 reclaim eligibility
(`kernel/logs/solo-integration/r37-2-tcg.cmd.txt`, evidence
`kernel/logs/r37-2/ptvblk-ir1/`). No runtime AMD-Vi leg ran — the
`amd_vi` backend's per-device DTE / event-log / `IntRemapEn` half stays
the F-15 gap.

**No silicon tier claim.** Nothing here promotes any hardware tier:
no bare-metal boot ran and no AMD-Vi evidence exists, so the table
above gains no row — `containment_confirmed` reports the emulated-VT-d
proof only (DQ-35-5(a)/P37-R4). The roadmap's Phase-37 bare-metal AMD
campaign (legs 37.1–37.5) is recorded **run-ready — never executed** —
at `kernel/logs/r37-hw/NOTES.md` (with the carried K inventory in
`kernel/logs/r37-k/NOTES.md`), parked per the roadmap row's own clause:
"If hardware is unavailable, the phase is **parked, not skipped**, and
38 proceeds on the emulated leg only." Roadmap step 37.6's
promote-exactly-what-ran policy applies when that campaign executes —
one board, one firmware version, one device, and no tier claim beyond
exactly that.

## Phase 38 — the Navi-33 policy row question, resolved (2026-09-22, PLAN-PHASE38 38.7, DQ-38-7(a) — status text only)

The roadmap's 38.3 names a "HARDWARE_SUPPORT_POLICY Navi-33 policy
row". **No literal Navi-33 policy row exists** in this file — the
matrix above carries no AMD GPU row, and Phase 38 ran no silicon
leg, so no row is added or promoted. DQ-38-7 resolved **(a)**:
record the honest "Navi-33 row" — what actually exists is:

- **The kernel's candidate-discovery policy surface** —
  `kernel/src/pci/topology.rs`: `NAVI33_DEVICE_IDS` (0x7480, 0x7481,
  0x7483, 0x7487, 0x7489, 0x7490, 0x7491, 0x7493 — the Navi 33 DID
  family, RX 7600 class), `AMD_VENDOR_ID` 0x1002 + display class
  0x03 matching, `discover_gpu_candidates` producing
  `GpuCandidate{bdf, vendor_id, device_id, class, confidence}` over
  `GpuConfidence::{ExactNavi33, AmdDisplayController,
  AssociatedFunction, UnknownAmdDevice}` bounded at
  `MAX_GPU_CANDIDATES=16`. It is a *candidate discovery* policy —
  it names which AMD functions the kernel treats as GPU-class for
  the claim arc; it is not a support-tier claim.
- **The reset rule** — "no FLR-less re-provision claims": the
  kernel authors no FLR for a GPU-class endpoint, so a
  teardown/re-provision ends at the honest terminal —
  `Failed`-needs-hardware-reset (the verbatim refusal standing
  since 35.3) — **never** a claim that an FLR-less reset
  re-provisioned the device. Verbatim record at
  `kernel/logs/r38-hw/NOTES.md` 38-HW-4.

**No silicon tier claim.** Nothing ran on the RX 7600 — the
bare-metal campaign (38-HW-1..4: full GPU + xHCI passthrough,
`amdgpu` in the guest, physical-monitor display, the reset
proviso) is recorded **run-ready — never executed** at
`kernel/logs/r38-hw/NOTES.md`, cross-referenced to `r37-hw`'s
campaign (the RX 7600 is its named subject) with the P38-R6
provisioning flag: the campaign box's single RX 7600 is the
owner's boot GPU — a run needs a sacrificial dGPU, a USB-attached
adapter, or the xHCI-only subset. Phase 38's evidence is TCG-class
(the 38.2 ptgpu milestone on the emulated `intel-iommu` backend)
and host-pin class (`r38_1`/`r38_3`); the table above gains no
row.

**The policy's relocation is not this phase's.** `topology.rs`'s
Navi33 surface is machine-specific policy living in kernel code —
`docs/ring0/RING0_SCOPE.md` lists it under the explicit migration
candidates; moving it out of the kernel is **Phase-39 / R0.11
territory** (PLAN-PHASE38 DQ-38-7(a) verbatim), never silently
folded into 38.

## Phase 39 — the Navi-33 policy relocates out of Ring 0 (2026-09-22, PLAN-PHASE39 39.7, DQ-39-5(a) — status text only)

Phase 38 recorded what existed: the Navi-33 candidate-discovery
policy lived at `kernel/src/pci/topology.rs` and its relocation was
named Phase-39/R0.11 territory. DQ-39-5 resolved **(a)** — the
policy relocates to the non-Ring-0 edge:

- **The new home** — `tools/navi33_candidates.py` carries the
  verbatim surface: `NAVI33_DEVICE_IDS` = {0x7480, 0x7481, 0x7483,
  0x7487, 0x7489, 0x7490, 0x7491, 0x7493} (the Navi 33 DID family,
  RX 7600 class), `AMD_VENDOR_ID=0x1002` + display class `0x03`,
  `GpuConfidence::{ExactNavi33, AmdDisplayController,
  AssociatedFunction, UnknownAmdDevice}`, `MAX_GPU_CANDIDATES=16`,
  dedup-by-BDF and the storage-full truncation verdict. The tool
  reproduces the candidate verdict from the kernel's kept
  mechanism print (`[PCI] device bdf=… vendor=… device=…
  class=…`) over a captured boot log or harness dump.
- **The named consumer** — the r38-hw bench campaign's
  GPU-selection step: 38-HW-1..4 must name the sacrificial-dGPU
  candidate set on the RX 7600 box, and
  `kernel/logs/r38-hw/NOTES.md` records `discover_gpu_candidates`/
  `GpuConfidence` as that campaign's candidate-resolution surface.
  A live consumer exists, so relocation — not DQ-39-5(b)'s
  deletion — is the verdict.
- **The kernel keeps mechanism only** — `kernel/src/pci/topology.rs`
  is BDF enumeration storage (`MAX_PCI_DEVICES=64`,
  `PciTopology.devices`, `truncated_devices`); gone with the
  policy: `gpu_candidates`, `GpuCandidate`, `has_candidate`, the
  `[GPU]` candidate prints, the `gpu_candidates={}` /
  `gpu_blocked={}` log tokens, `IommuProgramReport`
  `gpu_candidates_blocked`, the per-candidate forced-block loop
  (candidates ⊆ already-blocked devices — no domain stops being
  programmed), `log_gpu_coverage`/`coverage_for_bdf`, and the
  `gpu-discovery` feature flag (`iommu-smoke` now chains `iommu`
  only). `covers`/`IommuCoverage`/`UnitScope::covers` moved under
  the `#[cfg(all(test, not(feature = "iommu-program")))]` harness
  gate that `quiesce_domain_devices` already carries — the
  production resolver (`resolve_covering`/`CoveringResolution`)
  is untouched.

**No silicon-tier claim.** Nothing ran on the RX 7600 — the
bare-metal campaign stays **run-ready — never executed** at
`kernel/logs/r38-hw/NOTES.md` (P38-R6 provisioning; the ids stay
verbatim for the bench). The relocation changes *where the policy
lives*, never the evidence class — the table above gains no row.

## Phase 40 — the ABI/wire freeze lands (2026-09-22, PLAN-PHASE40 40.6 — status text only)

Phase 40 executed the R0.12 freeze: `docs/ring0/ABI-FREEZE-1.0.md`
pins the served set verbatim (74 implemented rows; reserved
dispositions 67–69 typed-refusal, 72/78/79 `u64::MAX`; A-30-1 /
A-37-1 named-not-consumed; the VB1/ASSIST/D3_VFS/D3_FS/D3_CON/
DDENV wires in their negotiated windows) and the Phase-40.4 guard
(`tools/check-abi-freeze.sh` + the committed manifest + the CI
workflow) fails any drift without an amendment marker — effective
from the 40.5 sign-off (`31dd2a84` — R0.12 CLOSED).

**No tier claim flips.** The freeze is an ABI-surface property,
not a silicon one (P40-R5, DQ-40-7): every hardware-support row
keeps its evidence class verbatim, the support table gains no
row, and **zero ABI rows were consumed** this phase. The
bare-metal campaign stays **run-ready — never executed** at
`kernel/logs/r38-hw/NOTES.md` (38-HW-1..4; the P38-R6
provisioning flag stands); the emulated-VT-d posture and every
Tier cell are unchanged. The matrix's multi-vendor claims are
Phase-41's subject (`PLAN-PHASE41.md` — a silicon claim requires
both vendors on HW).

## Phase 41 — the platform matrix publishes; Tier rows written from the matrix only (2026-09-22, PLAN-PHASE41 41.5 — status text only)

Phase 41 published `docs/ring0/R0_13_PLATFORM_MATRIX.md` — the
mechanism-fidelity matrix: the 41.1 code census's row set × the five
evidence-classed columns {TCG-SVM, KVM-AMD, KVM-Intel, HW-AMD,
HW-Intel}, every cell evidenced (log/pin cited) or named
`not run — gated on X` verbatim. The roadmap's exit text is quoted
in that document's header; the Tier rows below are written **from
the matrix only** — a claim reads a column's cells, never an
adjacent column's (P41-R3).

**No Tier 1 claim without both vendors on HW** — verbatim. Today
zero silicon cell is evidenced: every KVM-AMD, KVM-Intel, HW-AMD and
HW-Intel cell reads `not run — gated on …` (the parked legs live
run-ready at `kernel/logs/r41-k/NOTES.md` — never evidence per
P41-R1). The table below therefore carries **no Tier 1 row** and no
claim the matrix does not carry.

| Subject | Tier | Matrix basis (cells cited, not paraphrased) | Bound |
| --- | --- | --- | --- |
| AMD SVM/NPT mechanism | **2 — esperado compatível (bounded)** | TCG-SVM column live: the r41-3 mechanism grid (`pt`/`ptvblk`/`ptgpu` × `intremap`{0,1}, marker chains in order) + the vmentry-gate family (the typed refusal `[VM] SYS_VCPU_RUN: nrips` → `SYS_ERR_VM_UNSUPPORTED` IS the TCG vmentry verdict — no guest executes, DQ-29-1) + host pins (r41_1 census, r29_4 total decode) | Emulated-TCG evidence only. Every silicon cell: `not run — gated on the K-AMD box` / `the RX-7600 campaign box`. |
| Intel VMX/EPT mechanism | **3 — experimental** | The H placeholder only: decode-contract parity pinned host-side (`r41_2` — total `vmx_exit_reason_to_vmexit`, descriptor/intercept/leaf coverage parity); every K-Intel cell still `not run — gated on Intel silicon` | P41-R4's bound verbatim: contract parity never proves VMX executes, never a vmlaunch, never the K-Intel column's substitute. Zero execution anywhere. |
| Intel VT-d (emulated backend) | **2 — esperado compatível (bounded)** | The r41-3 `ir1` cells + the Phase-37 containment chain (fault→`Quarantined`→`containment_confirmed`) on QEMU's `intel-iommu` device | Emulated backend only — a QEMU device model, not silicon remapping. 36-K3 / HWI-2 gated. |
| AMD-Vi | **3 — experimental** | The F-15 gap stands verbatim — per-device DTE programming / event log / `IntRemapEn` absent (F-15-2/F-15-12) | No runtime AMD-Vi leg has ever run. |
| MSI/MSI-X delivery | **2 — esperado compatível (bounded)** | The emulated authored-IRTE path evidenced TCG (the 36.3/37.x authored-IRTE + MSI-X table-write marker chains, ir1 cells) | Silicon delivery is 36-K2/38-K-3's subject — `not run — gated` on both HW columns. |
| SMP / multi-AP | **3 — experimental** | The I.3B HOLD stands — TCG `-smp` unreachable + `MissingInvariantTsc`; re-attempt named on both vendors at 41.4 (I.3B-AMD + KI-7), K-parked | No multi-AP evidence exists; the HOLD trails evidence, never precedes it. |
| x2APIC | **3 / não suportado** | Unchanged — no matrix column evidences it | The R0.2B profile's bound stands verbatim. |

**A Tier row never outlives its matrix.** If a silicon leg lands,
the promotion moves exactly the cells that ran — the matrix's own
cells, cited — and a Tier-1 promotion still requires both vendors
evidenced on HW (the roadmap's verbatim rule, P41-R3).

## Phase 42 — the 1.0 boundary record lands (2026-09-23, PLAN-PHASE42 42.6 — status text only)

`docs/ring0/R0_14_BOUNDARY_1.0.md` is the user-facing 1.0 contract
this policy feeds — its three lists land verbatim: **6 supported
under-emulation / 15 gated / 6 refused** (P42-R6: "supported" means
TCG-proven only; zero Tier-1 hardware claim — the roadmap's "no Tier
1 claim without both vendors on HW" survives intact). This policy's
Tier rows stand unchanged: every silicon cell still reads
`not run — gated on X` — the matrix's own verdicts, user-owned
provisioning per DQ-RM-6 (the parked legs live run-ready at
`kernel/logs/r41-k/NOTES.md`). No gate/tier flips this phase; no
silicon evidence exists to move one. The phase-history's last row
stays `pending-signoff` on the roadmap until the architect signs
42-rev.
