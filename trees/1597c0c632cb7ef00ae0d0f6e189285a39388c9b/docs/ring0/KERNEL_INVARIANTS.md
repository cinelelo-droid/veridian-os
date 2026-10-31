# Kernel invariants
> Escopo: baseline documental R0.0 do checkout auditado. Evidencia: codigo, feature gates, testes, scripts, logs e commits atuais. Limitacoes e decisoes pendentes sao explicitas neste documento. Atualizar quando a responsabilidade privilegiada, a evidencia ou o contrato referido mudar.

## Objetivo

Transformar pressupostos do kernel em contratos testáveis com IDs estáveis.

## Estado e âmbito

**Scaffold.** Referências atuais: `cap/space.rs:758-885`, `ipc/endpoint.rs:248-302`, `sched/scheduler.rs:1038-1172` e `mm/tlb.rs:75-112`. A presença de código não prova todos os invariantes.

| ID | Invariante | Código relacionado | Teste atual | Lacuna |
| --- | --- | --- | --- | --- |
| CAP-001 | Rights nunca aumentam por derivação | `capability.rs:220-257` | self-test gated | teste concorrente |
| CAP-002 | Revoke invalida descendentes e slots | `cdt.rs:112-174`, `space.rs:846-885` | self-test gated | object destruction |
| CAP-003 | Handle stale não resolve autoridade | CSpace lookup | parcial | generation/lifetime |
| IPC-001 | Endpoint exige capability autorizada | `syscall/mod.rs:47-123` | bringup gated | adversarial |
| IPC-002 | Sender/receiver não ficam inconsistentes | `endpoint.rs:248-302` | bringup gated | SMP/timeout |
| IPC-003 | Cap transfer valida rights/tamanho | `syscall/mod.rs:64-110` | parcial | fuzzing |
| SCHED-001 | Thread executa numa CPU | `scheduler.rs:973-1172` | nenhum | stress SMP |
| SCHED-002 | Thread não ocupa duas run queues | `scheduler.rs:1382-1447` | nenhum | migração concorrente |
| MM-001 | User não mapeia kernel; W^X | `loader/elf.rs:54-222` | build | negative tests |
| MM-002 | Unmap notifica TLB ativo | `mm/tlb.rs:75-112` | nenhum | acknowledgments |
| VIRT-001 | VMCS/VMCB pertence a vCPU | `vmx.rs:2458-2532`, `svm.rs:1523-1555` | histórico | modelo vCPU |
| VIRT-002 | Unknown exit termina seguro | handlers VMX/SVM | parcial | hardware atual |
| DMA-001 | DMA requer domínio válido | `iommu/mod.rs:221-289` | static | map/unmap real |
| DMA-002 | Ownership precede passthrough | ausente | nenhum | design/implementação |

## Decisões pendentes, limitações e atualização

Formalizar handles generation-safe, lock ordering, cleanup idempotente e shootdowns com ack. Atualizar cada ID quando código, teste ou garantia mudar.
