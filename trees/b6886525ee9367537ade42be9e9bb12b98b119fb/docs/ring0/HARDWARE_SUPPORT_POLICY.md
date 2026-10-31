# Hardware support policy

## R0.2A MADT policy

MADT parsing is Tier 3 evidence: it describes firmware topology safely but does
not establish generic APIC, x2APIC, IOAPIC, timer or SMP hardware support. The
current fixed AP bootstrap still assumes IDs 1--3. Hardware support cannot be
promoted from a shadow parse or from QEMU alone.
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
- `kernel/src/acpi/mod.rs:1-88` não implementa MADT/FADT/HPET/SRAT.
- AP bootstrap assume CPUs 1–3 e trampoline `0x8000`: `kernel/src/arch/x86_64/smp.rs:250-347`.
- x2APIC, MSI/MSI-X e interrupt remapping são Missing.
- Boot sem IOMMU pode existir; passthrough continua desativado.

## Critérios Tier 1

Exigir hardware identificado, firmware/configuração, comando reproduzível, log de sucesso, regressão, comportamento de falha e cobertura SMP.

## Decisões pendentes, limitações e atualização

Definir perfis mínimos Intel/AMD antes de prometer suporte. Atualizar por run de hardware; não promover Tier por compilar ou existir QEMU.
