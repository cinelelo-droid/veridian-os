# Ring 0 scope
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Separar mecanismo privilegiado de política e identificar migrações obrigatórias.

## Estado e âmbito

**Partially implemented.** O boot normal alcança MM, scheduler, syscalls e loader (`kernel/src/main.rs:263-405`). ACPI, PCI, IOMMU e hypervisor são condicionais (`kernel/src/main.rs:12-24`, `278-344`). “Ring 3” é destino arquitetural, não prova de migração.

| Subsistema | Ring 0 | Ring 3 | Estado atual | Estado pretendido | Migração necessária |
| --- | ---: | ---: | --- | --- | --- |
| Boot / CPU / GDT/TSS/IDT | Sim | Não | Partially implemented | Mecanismo no kernel | Nenhuma funcional |
| Interrupts / APIC / timers | Sim | Política não | Partially implemented | Mínimo genérico | Topologia/policy fora |
| PMM / VMM / TLB | Sim | Não | Partially implemented | Manter | Hardening SMP/TLB |
| Scheduler / SMP | Sim | Não | Experimental | Manter mecanismo | Remover limites fixos |
| Capabilities / IPC / syscalls | Sim | API | Partially implemented | Manter | Invariantes/testes |
| ELF / initramfs bootstrap | Mínimo | Sim | Partially implemented | Loader Ring 3 | Spawn/vspace cap |
| VMX / EPT / SVM / NPT | Mecanismo | Não | Experimental | Baixo nível | ABI vCPU/lifecycle |
| VM lifecycle | Parcial | Sim | Scaffold | VMM Ring 3 | Objetos VM/vCPU |
| Device emulation / Linux management | Temporário | Sim | Experimental | Ring 3 | Exit/event ABI |
| ACPI / PCIe | Parse mínimo | Política | Partially implemented | Serviço fora | PCI/MMIO caps |
| IOMMU / DMA | Programação mínima | Política | Experimental | Mecanismo mínimo | Domains/ownership |
| Drivers / framebuffer / serial | Bootstrap | Sim | Partially implemented | Ring 3 | I/O/MMIO caps |
| Logging / panic / hardening | Sim | Serviços | Experimental | Mínimo auditado | Threat model |

## Candidatos explícitos a migração

- Política Navi33: `kernel/src/pci/topology.rs:8-13`, símbolo `discover_gpu_candidates`.
- Framebuffer e serial: `kernel/src/framebuffer.rs:1-333`, `kernel/src/serial.rs:1-183`.
- Emulação UART/CMOS/PCI/ACPI PM guest: `vmx.rs:1930-2200` e `svm.rs:2046-2464`.
- Gestão payload Linux: `vmx.rs:1200-1608`, reutilizada por SVM em `svm.rs:1523-1555`.

## Limitações, decisões pendentes e atualização

Definir a capability de device/DMA e os exits que podem ser encaminhados a Ring 3. Atualizar ao mover código, adicionar driver ou alterar feature gate.

## Phase-39 status note — the Navi33 policy migrated (status tail only)

A linha "Política Navi33" acima regista o estado da baseline R0.0
auditada. Na Phase 39.7 (PLAN-PHASE39, DQ-39-5(a)) a política
saiu de `kernel/src/pci/topology.rs` para
`tools/navi33_candidates.py` — o kernel mantém só o mecanismo
(enumeracao BDF + claim surface). As outras linhas de candidatos
ficam verbatim; a Phase 39.4 tambem removeu a superficie de
emulacao guest referida nas linhas vmx.rs/svm.rs acima (o
registo da baseline fica).
