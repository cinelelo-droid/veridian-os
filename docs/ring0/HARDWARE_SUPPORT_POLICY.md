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
