# R0.1F — Thread lifetime, switch handoff and teardown quiescence

**Estado:** implementado no ramo `solo-integration` (base `e34950b`), com
evidência host determinística e um ciclo de boot TCG. A matriz SMP em
hardware/KVM não foi executada neste host (sem `/dev/kvm`).

**Âmbito:** TCB, stack de kernel, contexto guardado, VSpace, CSpace, filas de
IPC/notificação, timers, reply state, mailbox de migração e registo de saída.
Não altera a ABI pública nem as políticas de scheduling.

## 1. Máquina de estados

| Estado | Significado | Pode ser reclamado? | Pode ser destruído? |
|---|---|---|---|
| `Inactive` | nunca correu, suspenso para sempre ou saída concluída | não | sim (se `dying` ou explícito) |
| `Ready` | está numa run queue e o contexto já está guardado | sim (Ready→Running) | sim |
| `Running` | executa exclusivamente no CPU indicado por `active_on_cpu` | — | não |
| `SwitchingOut` | decisão de handoff tomada; contexto ainda a ser guardado | não | não |
| `BlockedOnSend/Receive/Notification/Faulted/BlockedOnException` | parqueado; pode receber wake | não | sim (fila é purgada) |
| `Suspended` | parqueado sem wake admissível | não | sim |

Invariantes:

1. `Running` e `SwitchingOut` implicam `active_on_cpu = Some(cpu)`.
2. `Ready` implica `active_on_cpu = None` e contexto guardado.
3. `SwitchingOut` nunca está em run queue nem em mailbox; o slot, a stack e o
   `switch_ctx` continuam propriedade do CPU de origem.
4. `dying` é publicado antes da remoção das filas. Nenhuma fila re-enfileira um
   TCB `dying`.
5. `users != 0` (lease transitório) impede a erasure do slot.

## 2. Switch handoff

### Slow path (`execute_switch`)

| Passo | Símbolo | Linearização | Estado |
|---|---|---|---|
| 1 | `begin_switch_out_locked` | TCB lock: `Running → SwitchingOut`; regista `SwitchOut { target, wake_pending, epoch }` e mantém `active_on_cpu` | outgoing não reclamável |
| 2 | `claim_next_inner` | queue lock + TCB lock: `Ready → Running`, remove da fila | incoming reclamável apenas por este CPU |
| 3 | `do_switch_inner` | valida `Running/active/assigned_cpu`; fixa raw pointers para `switch_ctx` | ambos os slots pinados pelo estado |
| 4 | assembly `switch_to` | guarda callee-saved + RSP no slot outgoing; muda RSP | contexto outgoing guardado |
| 5 | `complete_switch_out_record` | no contexto incoming: valida `(idx, generation, epoch)`, limpa `active_on_cpu`, publica `target` (ou `Ready` se `wake_pending`) | outgoing quiescente |
| 6 | `enqueue_ready_identity` / `migrate_thread_core_identity` | queue lock: valida identidade e estado antes de enfileirar | único placement runnable |

A janela AUD-055 deixa de existir porque entre (1) e (5) o TCB **não** está em
`Ready`, não está em nenhuma fila e `delete_thread_identified` recusa
`Running/SwitchingOut`. O contexto só é escrito em armazenamento cujo slot não
pode ser apagado nem reutilizado; a completion transporta a geração e o epoch,
pelo que um registo atrasado não publica um switch posterior nem outra
ocupante do slot.

### Fastpath IPC (`try_fastpath_lookup`)

O caminho directo de `SYS_CALL`/`SYS_REPLY_RECV` usa o mesmo fence:
`begin_switch_out_locked` no servidor/cliente que sai, `claim_blocked_handoff`
no peer (Bloqueado→Running) e `SwitchCompletion` publicado em
`FASTPATH_SWITCH[cpu]`. A assembly chama `complete_fastpath_switch` **depois**
de instalar CR3 e RSP do incoming; essa função publica o VSpace activo
(`synchronize_current_vspace`), actualiza a afinidade e completa o outgoing.
O ramo "servidor continua a correr" não cria completion e mantém o servidor
`Running`.

### Idle

Os TCBs 0–3 são contextos de fallback por CPU; não são reclamáveis, migráveis
nem entram nas filas. Uma transição para idle não produz completion record.
Idle transporta o PML4 do kernel, pelo que a troca para idle recarrega CR3.

### Falhas e rollback

- `claim_next_inner` valida sob o TCB lock; se o candidato mudou de estado,
  remove-o e continua. Um candidato reclamado mas nunca executado é devolvido
  com `release_unentered_claim`.
- `do_switch_inner` cancela o `switch_out` se não houver switch efectivo.
- `execute_switch` recusa executar com CPU inválido e desfaz o fence/claim.
- Mailbox cheia restaura a única placement source; uma entrega tardia é
  rejeitada por `(tcb_id, tcb_generation, sequence)` e checksum.

## 3. Referências assíncronas (ABA)

| Referência | Identidade transportada | Validação |
|---|---|---|
| Endpoint `PoppedPeer` | `(index, generation)` | antes de depositar caps, instalar `pending_ipc` e acordar |
| `Notification` waiter | `(index, generation)` | antes de consumir o word e acordar |
| `TimerEvent` | `(index, generation, deadline)` | geração actual e `ipc_deadline == deadline` |
| `MigrationMessage` | `(tcb_id, tcb_generation, sequence, checksum)` | source/estado/owner/sequence/geração |
| `reply_thread` | `(index, generation)` em `reply_generation` | antes de cada frame write e wake |
| `PendingIpc.sender_idx` | `sender_generation` | antes de retomar SYS_CALL/SEND |
| `PENDING_EXIT_VSPACES` | `TcbIdentity` + claim bit | uma única reaper claim |
| TCB object binding | `TcbIdentity` | resolve só contra a geração actual |
| `LAST_SWITCHED_OUT` / `FASTPATH_SWITCH` | `(index, generation, epoch)` | completion idempotente |

Eventos obsoletos são descartados sem tocar na nova ocupante. Um evento aceite
é uma transição única: wake/timeout/cancel passam pelo mesmo TCB lock; o
primeiro publica `Ready`, os seguintes observam `Ready`/`wake_pending` e são
duplicados. Uma entrega IPC com `pending_ipc` instalado ganha ao timeout
(o timer vê a entrega e não publica timeout).

## 4. Teardown exactamente uma vez

`delete_thread_identified`:

1. TCB lock: valida `(index, generation)`, recusa `Running/SwitchingOut`,
   `active_on_cpu != None` e `users != 0`; publica `dying` + `Inactive`.
2. Sem locks de scheduler: remove o TCB de todas as filas endpoint/notificação
   sob `CAP_SPACE`.
3. Queue lock + TCB lock: remove links, revalida `users == 0`, apaga o slot
   (`*slot = None`) e liberta a stack provisionada **só depois** do unmap com
   ACK. `NotMapped`/timeout não devolvem a frame ao PMM.
4. Fora de locks: desliga TCB objects com a mesma identidade.

`TcbLease` (`try_lease_tcb`) é usado numa entrega IPC multi-passo. Enquanto
existir, a erasure devolve `busy`; o lease é libertado por `Drop` sem esperar
por locks de scheduler.

Reaper de processo:

- O registo `PendingExit` é reclamado uma vez (`claimed`), com geração.
- `destroy_vspace_for_owner` exige: registo `CREATED_VSPACES` presente e não
  `destroying`, `thread_admissions == 0`, nenhum CPU com o root em
  `ACTIVE_VSPACES`/`PENDING_VSPACES`, e nenhum TCB vivo a referir o root
  (excepto o owner já `Inactive+dying+quiescente`).
- O registo é marcado `destroying` antes do scan; criações de threads usam
  `vspace_thread_admission_begin/end`, pelo que não podem instalar um TCB
  concorrentemente com o teardown.
- A metade user é pré-validada (huge leaves) antes de qualquer free; o free é
  feito uma vez e a entrada de registo é removida. `PMM::is_free_frame` evita
  um segundo free quando um untyped A2 e um leaf A1 cobrem a mesma frame.
- Após sucesso (ou erro permanente), o reaper chama
  `delete_thread_identified_after_vspace_destroy`, que não tenta desmapear a
  stack outra vez.

## 5. Ordem de locks

- `CAP_SPACE → CDT`, `CAP_SPACE → THREADS`.
- `CORE_QUEUES[cpu] → THREADS[idx]` nas filas e no claim.
- Nunca se mantêm `THREADS`/`CORE_QUEUES` durante edições VMM/TLB.
- Teardown VSpace: `VSPACE_DESTROY` (via `destroying`) → `THREADS` (scan
  individual) → PMM; nunca o inverso.
- Os caminhos fastpath usam `try_lock` para `CAP_SPACE`/`CORE_QUEUES` e
  desistem para o slow path, evitando ciclos com `CAP_SPACE → THREADS` e
  `CORE_QUEUES → THREADS`.

## 6. Observabilidade

`kernel::sched::scheduler::lifetime_stats()` expõe:

- `switches_completed`
- `deferred_wakes`
- `delete_busy`
- `stale_tcb_events`
- `stale_completions`

O caminho A3 imprime uma linha `[AUD055] lifetime: ...` apenas quando a
conservação de PMM/registries passa. Não há logging por evento nos caminhos
críticos.

## 7. Evidência e limites

- Reprodução determinística pré-fix:
  `kernel/logs/solo-integration/aud055-repro-pre-fix.cmd.txt`
  (`claim=true delete=true late_write=true`).
- `r01a-host`: 944/0/19 (12 testes AUD-055, incluindo barreiras e seeds).
- Builds: default, `component-manifest,bringup-self-tests`, `storage-d1`,
  `r01c2-smp-migration`, `r02b-i3ar2-linearizable`.
- QEMU TCG (`component-manifest,bringup-self-tests`, `-smp 1`): três ciclos
  spawn/run/exit com `[CM] booted 1 component(s)`,
  `[A3] process exit: PASS pmm=19942/19943 registries restored
  (leaf_frames=6, table_frames=8)` e `[AUD055] lifetime: switches=1 ...`.
  Nenhum `[RX] exit RETURNED`, `#PF`, `#GP`, `#UD` ou panic.
- **Não executado como prova:** matriz SMP em hardware/KVM. `-smp 4` em TCG
  não é prova de segurança multicore; a evidência multicore continua
  dependente de KVM/hardware.
- PCID/INVPCID, hotplug de CPU e tabelas partilhadas fora do contrato R0.1D
  permanecem fora de âmbito.
