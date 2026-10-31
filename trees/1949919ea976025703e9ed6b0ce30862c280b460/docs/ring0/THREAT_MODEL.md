# Ring 0 threat model
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Definir assets, adversários e fronteiras que o Ring 0 deve proteger.

## Estado e âmbito

**Scaffold documental.** Não há verificação formal nem equivalência a seL4. Abrange kernel, processos Ring 3, guests e devices; não afirma que propriedades já estão comprovadas.

## Assets e adversários

Assets: memória kernel, page tables, capability graph, scheduler/IPC, memória de processos e guests, EPT/NPT, tabelas IOMMU, estado device e registos privilegiados.

Adversários potenciais: processo/driver/VMM Ring 3, Linux guest e aplicações guest, device DMA, ACPI/PCIe malformado, syscall/mensagem IPC malformada, interrupção adversarial, guest state inválido e CPU com errata.

## Trust boundaries

| Fronteira | Mecanismo atual | Evidência | Lacuna |
| --- | --- | --- | --- |
| Ring 3 → syscall | CPtr/usercopy | `kernel/src/syscall/mod.rs:24-3052` | auditoria adversarial |
| Processo → IPC | endpoint/capability | `ipc/endpoint.rs:248-302` | timeouts e PI |
| Capability → object | CSpace/CDT | `cap/space.rs:758-885` | destruction/lifecycle |
| Driver → MMIO/DMA | sem cap DMA | `iommu/mod.rs:251-289` | ownership/map-unmap |
| Guest → VM-exit | handlers VMX/SVM | `vmx.rs:2881`, `svm.rs:2649` | ABI Ring 3 |
| Firmware → ACPI | checksum/parse | `acpi/mod.rs:45-140` | MADT/FADT/HPET |
| AP → estado partilhado | atomics/mutex/IPI | `smp.rs:250-347` | topologia/stress |

## Propriedades pretendidas

Integridade, isolamento, não escalada de autoridade, revogação, cleanup, deny-by-default e contenção de falhas. DMA não pode atingir memória fora do domínio; guest não pode atingir memória host.

## Limitações, decisões pendentes e atualização

Faltam ownership de device, interrupt remapping, lifecycle vCPU e fault injection. Atualizar antes de cada capability privilegiada, device model ou alteração ABI.
