# R0.1C.2 — Ownership de TCB, wakeups e migração

**Estado:** em progresso. Este documento reconstrói o caminho real antes de a
fase introduzir uma prova runtime com TCBs legítimos.

**Baseline (2026-07-12):** `HEAD`
`3ae589a72a9840afc1d9a826518db761cafd1cb3`; `Cargo.lock` object
`5149b7970df5edac241e01e4471823c911858c56`; SHA-1
`d291d35ef35e085433ab5c6cdf1d147ab817bc6f`.

## R0.1C.2 completion evidence (2026-07-13)

R0.1C.2 is complete. Three normal loader-created Ring 3 TCBs proved real
wakeup, duplicate containment, BSP-to-AP3 and AP3-to-BSP migration,
bidirectional contention, and timeout rollback in three temporary QEMU `-smp
4` boots. All seven required markers were present and no `#PF`, `#UD`, or
panic occurred. `tools/verify-r01c2-log.ps1` fails on a missing marker or
runtime fault.

A running TCB records self-migration and reaches the mailbox only at its next
scheduler handoff. Delivery and timeout rollback serialize migration metadata
under the TCB lock. The feature-only fault point withholds destination
acceptance for one legitimate RX AP3-to-AP2 message; it does not fabricate a
TCB or inspect MPMC storage directly. This is finite evidence, not a TLB-ack,
generic-topology, or formal proof.

## Limites atuais

Há quatro `CoreQueue`, 256 TCB slots e mailboxes `Q8` de capacidade oito. Estes
limites não são alterados por R0.1C.2. `PULL_REQUESTS` continua a transportar
`usize`, mas `PUSH_MAILBOXES` transporta `MigrationMessage { message_id,
tcb_id, source_cpu, destination_cpu, sequence, checksum }`. A sequência de
produção é monotónica por TCB, incluindo depois de rollback; por isso uma
entrega tardia não coincide com uma migração posterior do mesmo slot.

## Caminhos atuais de migração

| Passo | Símbolo | Lock/atomic | Estado antes | Estado depois | Falha possível |
| --- | --- | --- | --- | --- | --- |
| Pedido por affinity | `set_affinity` | `THREADS[idx]`, source `CoreQueue` | `Ready`, owner source | remove source, marca em migração, enqueue remoto | mailbox cheia restaura affinity/source queue |
| Admissão remota | `enqueue_remote_ready` | MPMC atómica | TCB removido da source | índice na `PUSH_MAILBOXES[target]` | full retorna `false` |
| Consumo remoto | `drain_push_mailbox` | MPMC, `THREADS[idx]`, target `CoreQueue` | mensagem no mailbox | ready queue destino e owner destino | checksum, source, sequence e estado inválidos são descartados |
| Migração directa | `migrate_thread_core` | source `CoreQueue`, `THREADS[idx]` | `Ready` não activa | remove source, marca, enqueue remoto | full restaura a única placement source |
| Work stealing | `handle_pull_task_ipi` | `PULL_REQUESTS`, source `CoreQueue`, `THREADS[idx]` | candidate `Ready` | mesma mensagem transaccional | full restaura source queue e metadados |
| Destruição | `delete_thread` | `CoreQueue`, `THREADS[idx]`, CSpace cleanup | slot registado | `THREADS[idx]=None` | entrega tardia falha validação sem reinserção |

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

## Estado da prova runtime

A feature `r01c2-smp-migration` usa exclusivamente os três TCBs Ring 3
criados pelo loader normal. O respetivo `init` tem de ser construído com
`r01c2-runtime`; `tools/create-disk.ps1` e o runner R0.2B-I.3A-F aplicam essa
composição automaticamente.

No perfil composto R0.2B-I.3A-F, a RX chega legitimamente a AP3 durante a
contenção e emite exatamente uma migração feature-only AP3→AP2. O kernel retém
essa mensagem, executa o rollback bounded para a placement de origem e emite
os marcadores de rollback. O estímulo não é executado por timer, IPI ou
handler de bootstrap; é uma syscall normal da RX depois do handoff para AP3.
`R01C2_CONTENTION_TIMEOUT_ISSUED` impede que uma retoma tardia do TCB crie uma
segunda tentativa.

A evidência composta R2 `-smp 4` contém todos os sete marcadores obrigatórios
e passa `tools/verify-r01c2-log.ps1`, sem `#PF`, `#UD` ou panic. R0.1C.2 está,
portanto, fechada como regressão runtime; R0.1D não fica bloqueada por esta
fase.
