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

## R0.1A host evidence (2026-07-11)

The deterministic host harness is `kernel/tests/r01a-host`. It imports the
production capability, CDT, IPC endpoint, scheduler placement, and TLB target
modules by path; its mutex and TCB facades only replace freestanding runtime
dependencies. Run it outside the workspace configuration directory:

`cargo test --manifest-path C:\\Users\\leo1l\\.gemini\\antigravity\\scratch\\veridian-os\\kernel\\tests\\r01a-host\\Cargo.toml -- --test-threads=1`

| ID | R0.1A evidence | Boundary still not proven |
| --- | --- | --- |
| CAP-001 | `Capability::mint` denies non-GRANT parents and masks requested rights. | Concurrent CSpace operations. |
| CAP-002 | `CapDerivationTree::revoke` invalidates a child and grandchild; stale derivation is rejected. | Object destruction and CSpace slot cleanup. |
| CAP-003 | Revoked CDT nodes no longer derive authority. | Generation-safe external handles. |
| IPC-001 | Endpoint rendezvous preserves the supplied kernel badge in direct delivery. | Syscall capability lookup/authorization. |
| IPC-002 | FIFO send/receive queue removal leaves no stale intrusive links. | SMP races, cancellation and timeout paths. |
| IPC-003 | Not exercised in this harness. | Syscall cap-transfer validation, bounds and rollback. |
| SCHED-001 | Production placement policy rejects simultaneous queued and running locations. | Actual multicore scheduling execution. |
| SCHED-002 | Production placement policy rejects invalid run-queue CPU locations. | Concurrent migration and duplicate queue detection. |
| MM-002 | Production target selector excludes local CPU and affinity bits beyond the tracked registry. | IPI delivery, acknowledgement and reclamation ordering. |
