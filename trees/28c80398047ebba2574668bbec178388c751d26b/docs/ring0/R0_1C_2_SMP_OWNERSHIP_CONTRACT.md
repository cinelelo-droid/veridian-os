# R0.1C.2 — Ownership de TCB, wakeups e migração

**Estado:** em progresso. Este documento reconstrói o caminho real antes de a
fase introduzir uma prova runtime com TCBs legítimos.

**Baseline (2026-07-12):** `HEAD`
`3ae589a72a9840afc1d9a826518db761cafd1cb3`; `Cargo.lock` object
`5149b7970df5edac241e01e4471823c911858c56`; SHA-1
`d291d35ef35e085433ab5c6cdf1d147ab817bc6f`.

## Limites atuais

Há quatro `CoreQueue`, 256 TCB slots e mailboxes `Q8` de capacidade oito. Estes
limites não são alterados por R0.1C.2. `PUSH_MAILBOXES` e `PULL_REQUESTS`
transportam atualmente apenas `usize`; portanto uma mensagem não traz geração,
source, destination ou checksum. Um slot TCB removido e reutilizado pode ser
confundido com uma entrega antiga. Esta identidade é insuficiente para provar
rejeição de stale no runtime; R0.1D continua proibida até que a fase escolha e
cubra uma identidade de mensagem compatível em todos os resolvedores.

## Caminhos atuais de migração

| Passo | Símbolo | Lock/atomic | Estado antes | Estado depois | Falha possível |
| --- | --- | --- | --- | --- | --- |
| Pedido por affinity | `set_affinity` | `THREADS[idx]`, source `CoreQueue` | `Ready`, owner source | remove source, altera owner, enqueue remoto | mailbox cheia restaura affinity/owner/source queue |
| Admissão remota | `enqueue_remote_ready` | MPMC atómica | TCB removido da source | índice na `PUSH_MAILBOXES[target]` | full retorna `false` |
| Consumo remoto | `drain_push_mailbox` | MPMC, `THREADS[idx]`, target `CoreQueue` | índice no mailbox | ready queue destino | entry inválida é descartada; sem geração não distingue stale |
| Migração directa | `migrate_thread_core` | ambas `CoreQueue` por índice, depois `THREADS[idx]` | `Ready` ou outro estado | move directamente source→target | não usa mailbox; timeout apenas no caminho de thread activa remota |
| Work stealing | `handle_pull_task_ipi` | `PULL_REQUESTS`, source `CoreQueue`, `THREADS[idx]` | candidate `Ready` | altera owner e tenta `enqueue_remote_ready` | full restaura owner/source queue |
| Destruição | `delete_thread` | `CoreQueue`, `THREADS[idx]`, CSpace cleanup | slot registado | `THREADS[idx]=None` | não consulta `PUSH_MAILBOXES`; entrega tardia só observa slot ausente |

## Contracto de ownership a impor

Um TCB está em exactamente um dos estados: `Created`, `Runnable(cpu)`,
`Running(cpu)`, `Blocked`, `MigrationRequested(src,dst)`,
`InTransit(src,dst)`, `QueuedAtDestination(dst)` ou `Destroyed`. Não pode estar
simultaneamente queued/running, em duas queues, blocked/runnable, ou destroyed
e enfileirado. Wakeup aceite é uma transição única `Blocked → Runnable`; repetir
o mesmo evento tem de ser rejeitado ou no-op sem segunda inserção.

O modelo host `SmpOwnershipModel` em `sched/placement.rs` representa essas
transições e usa `MigrationMessage { message_id, tcb_id, source_cpu,
destination_cpu, sequence, checksum }`. `message_id` inclui o TCB e uma
sequência local para não colidir entre migrações opostas. É uma regressão de
política, não substitui o scheduler, a mailbox ou QEMU.

## Ordem de locks observada

O scheduler bloqueia `CoreQueue` por índice ascendente em
`migrate_thread_core`; `set_affinity` bloqueia `THREADS` para snapshot, depois
source queue e novamente `THREADS`; `drain_push_mailbox` bloqueia target queue
e cada TCB. Nenhum caminho deve esperar por destination mantendo source queue.
Chamadas de wakeup ou cleanup não podem reter um `THREADS` guard enquanto
adquirem o lock que volta a tocar no mesmo TCB.

## Próximo corte de implementação

Antes de runtime, substituir a mensagem de migração de produção por uma
identidade verificável e tornar `migrate_thread_core` seguir o mesmo caminho
transaccional da mailbox, com rollback para a source se a admissão falhar. A
migração de TCB bloqueado deve ser rejeitada sem mutação enquanto não existir
contrato de wait-state transportável.
