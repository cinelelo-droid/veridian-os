# IPC-FASE4: bound notifications e bits autenticados — signal via badge da capability

- **Data:** 2026-09-30
- **Estado:** RATIFICADO — quinta fase do programa de evolução IPC.
- **Âmbito:** `shared/src/syscall_abi.rs` (row 92
  `SYS_TCB_BIND_NOTIFICATION` + erro `MAX-27` + re-aim da row 34
  `SYS_SIGNAL`), `kernel/src/syscall/abi.rs` (twin),
  `kernel/src/syscall/mod.rs` (arm novo + arm `SYS_SIGNAL` re-escrito
  + consulta bound no `SYS_RECV`), `kernel/src/ipc/notification.rs`
  (`bound_tcb` + consulta de entrega), `kernel/src/cap/space.rs`
  (`signal_notification_deliver` + `bind_notification_to_tcb` +
  `consume_bound_notification_word` + sweeps de destroy/delete),
  `kernel/src/sched/tcb.rs` (`bound_notification` + `ipc_notified`),
  `kernel/src/sched/scheduler.rs` (clears no teardown),
  `kernel/tests/ipc-model/` (`bound_notif`/`bound_tcb`/`notified` +
  `Action::BindNotif`/`UnbindNotif` + `Signal{bits}` com
  `SignalRefused` + `I9`), `kernel/tests/r01a-host/src/r_ipc_fase4.rs`,
  contrato `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, emenda §13 de
  `docs/ring0/ABI-FREEZE-1.0.md`, manifest rebaked.
- **Row 92:** primeira row livre acima de 91 (87
  `SYS_TCB_SET_IPC_BUFFER`, 88 `SYS_IRQ_CONTROL`, 89/90
  `SYS_NBSEND`/`SYS_NBRECV`, 91 `SYS_REPLY`) — escolhida pela regra do
  brief do programa.
- **Erro novo:** `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX - 27` —
  o primeiro valor livre abaixo de `SYS_ERR_IPC_REPLY_LOST`
  (`MAX - 26`); passa a ser o novo `LAPSE_BAND_FLOOR`.

## Problema

A Fase 0 construiu a notification como um bit-word descartável —
`SYS_SIGNAL` recebia `bits` no RSI e o kernel ORava o valor de quem
ligou, sem autenticação: qualquer detentor de uma capability com
`WRITE` podia escrever QUALQUER word na notification. Duas lacunas
de estrutura seguiam:

1. **O word da notification não é autenticado.** `signal(cptr,
   bits)` deixa o caller declarar bits arbitrários — a fonte do
   sinal é indistinguível no receptor (a badge das capabilities
   existia nos endpoints desde a Fase 0; as notifications ficaram
   sem análogo). SeL4 resolve isto exactamente assim: o kernel ORa
   a badge da capability usada — nunca um valor do caller.

2. **Nenhuma forma de "acordar-me quando um sinal chegar" sem
   consumir a fila do endpoint.** Um servidor em `SYS_RECV` bloqueado
   num endpoint não pode ser simultaneamente sensível a uma
   notification — um waiter pertence a UMA fila (invariante I3 do
   modelo da Fase 0). A alternativa destruída é o wait-set
   (bloquear em vários objectos ao mesmo tempo), que parte esse
   invariante. O mecanismo canónico é a **bound notification**: um
   TCB liga-se a UM notification object; um sinal que chega enquanto
   esse TCB está bloqueado num RECV remove-o da fila do endpoint e
   entrega-lhe o word em vez de uma mensagem.

## Decisão

### Decisão A — bits autenticados (as cinco regras do programa)

1. **`SYS_SIGNAL` deixa de receber `bits`.** O registo RSI passa a
   ser ignored na row 34; o kernel ORa `cap.badge` — a badge da
   capability usada para signal — dentro de `notification.word`.
   Uma capability de notification com `badge == 0` falha com o erro
   tipado novo `SYS_ERR_NOTIFICATION_UNBADGED`.

2. **A capability unbadged continua válida** para `SYS_WAIT`,
   `SYS_CNODE_MINT`/`SYS_CNODE_COPY`, e `SYS_TCB_BIND_NOTIFICATION`
   — só `SYS_SIGNAL` a recusa. A badge zero é "cap que não sinaliza",
   não "cap inválida".

3. **`SYS_CNODE_MINT` com `badge == 0` produz uma capability
   unbadged** — mint não é um escape implícito: o contrato declara
   que `mint(..., badge=0)` e a original de retype são a mesma
   classe para `SYS_SIGNAL` (ambas falham `UNBADGED`).

4. **O caminho IRQ tem a badge definida no bind** — nenhum caminho
   do kernel pode ORar bits arbitrários. `SYS_INTERRUPT_BIND`/
   `SYS_IRQ_CONTROL` já carregam a badge no argumento e recusam 0
   (`SYS_ERR_IRQ_BADGE`, pré-existente); o ISR entrega só esse badge
   registado (`BoundInterrupt.badge` → `signal_and_consume`). A
   excepção única fica registada aqui: o sinal interno de falha de
   domínio (P37) ORa `reason | (domain_id << 32)` no IRQ-leg —
   dados estruturados do kernel, não bits de utilizador; o caminho é
   kernel-internal (não atravessa a row 34) e fica como excepção
   declarada à regra 4.

5. **Utilizadores simples fazem mint de uma capability badge-1 no
   setup.** O padrão "doorbell" migra para uma cópia `WRITE` com
   `badge = 1` instalada pelo provisionador. Para protocolos com
   vários bits de evento, o setup minta uma janela de cópias —
   uma por bit de evento (`badge = 1 << i`) — e cada site sinaliza
   a cópia do seu evento. Valores dinâmicos exigem `GRANT` na
   capability (mint-scratch-signal-revoke) — os doorbells dos
   domínios ficam deliberadamente sem `GRANT` (door-8-r1 mantido).

### Decisão B — bound notification

6. **`SYS_TCB_BIND_NOTIFICATION` (row 92):** `RDI` = cptr de TCB
   (`WRITE`), `RSI` = cptr de Notification (`READ`); `RSI == 0`
   é o unbind. Segue o padrão `SYS_TCB_SET_IPC_BUFFER` verbatim:
   lookup tipado → `bound_tcb_thread_idx` → handle da root do
   alvo → `ensure_tcb_target_isolation` → UM hold
   `CAP_SPACE → THREADS[target]` onde a geração é re-chequeada e a
   ligação instala-se nos dois lados de forma atómica —
   `Notification.bound_tcb = Some((idx, generation))` +
   `Tcb.bound_notification = Some(handle)`. Recusa (mesmo código
   de erro do SET_IPC_BUFFER, `u64::MAX`) quando: o alvo tem
   `blocked_on.is_some()` (nunca se liga a um TCB já em espera —
   bind é setup, não steering), `dying`, `Suspended`, já bound a
   outra notification, ou a notification já bound a outro TCB
   (a ligação é 1:1 nos dois sentidos). Unbind limpa os dois lados
   se o pairing ainda coincidir.

7. **Sinal enquanto o TCB bound está bloqueado em RECV:** a consulta
   de entrega corre dentro do MESMO hold `CAP_SPACE` que ORa o word
   (`signal_notification_deliver`): se `bound_tcb` nomeia uma thread
   viva cuja `generation` ainda coincide, cujo estado é
   `BlockedOnReceive` com `reply_thread.is_none()` e flags de erro
   limpos, e cujo `blocked_on` é `Endpoint(_)`, a thread é removida
   da fila desse endpoint pela maquinaria existente
   (`IpcEndpoint::remove_thread` — splice por identidade, gates de
   `ipc_block_seq`/geração intactos) e acorda com a marca
   `ipc_notified` + `notification_bits = word` + `ipc_deadline = 0`.
   Prioridade do consult: bound-TCB-bloqueado-em-endpoint ANTES de
   `pop_wait` da fila da notification (ordem seL4). Se o bound TCB
   está runnable, em send-queue, reply-bound ou suspenso → a consulta
   falha e a entrega cai para a fila da notification / acumula no
   word — exactamente como seL4.

8. **O receptor distingue sinal de mensagem na saída do RECV:** a
   marca `ipc_notified` no TCB é consumida no resume (e no caminho
   de entrada que consulta a bound notification antes de enfileirar)
   e produz `RecvOutput` com `out_sender_tid = u64::MAX` (sentinela
   — nenhum thread enviou), `out_badge = word` (os bits
   autenticados), `out_label = 0`, `out_length = 1`,
   `out_words[0] = word`, `out_extra_caps_count = 0`; `RAX = word`
   — a mesma shape de retorno de `SYS_WAIT`. O sinal NUNCA deposita
   capabilities.

9. **Consulta de entrada do RECV:** antes de `SYS_RECV` se
   enfileirar no endpoint, o kernel consulta `tcb.bound_notification`
   — se a notification bound existe e tem `word != 0`, o word é
   consumido (word→0) e a chamada retorna a saída de sinal sem
   bloquear. O consume é um hold `CAP_SPACE` separado ANTES da
   operação do endpoint (a order lock `CAP_SPACE → THREADS` é
   respeitada; não há hold encadeado). O `ipc_notified` marca a
   classe e é consumido pelo mesmo caminho do resume — uma flag
   pendurada nunca entra numa nova espera (limpa com
   `notification_bits` nos clears de wait-instance).

10. **Sem wait-sets.** A consulta bound cobre exactamente "TCB
    bloqueado em RECV sensível a sinais" — a única combinação que
    o programa pede. Um TCB bloqueado numa fila de SEND, em
    reply-wait, ou em wait de notification NÃO-bound não é tocado
    por este caminho — a sua fila normal continua a governar.
    (seL4 entrega bound notifications também a send-blocked e
    reply-blocked threads; este ADR escolhe o subconjunto RECV —
    a extensão é uma fase futura se aparecer consumidor real.)

11. **Teardown bidirecional:** destruir a notification limpa
    `bound_tcb` E o `tcb.bound_notification` do TCB nomeado (mesmo
    hold do drain de waiters); apagar o TCB limpa
    `bound_notification` E o `bound_tcb` de todas as notifications
    (`clear_bound_notification_for_thread`, sweep idêntico ao de
    `remove_thread_from_ipc_queues` mas só sobre o emparelhamento —
    o suspend NÃO desfaz a ligação; o delete sim). Suspend cancela
    a espera corrente mas preserva a binding — a ligação é estado
    do TCB, não da instância de espera.

## Alternativas rejeitadas

- **Wait-sets / epoll-style multi-object block:** partiriam o
  invariante "um waiter pertence a uma só fila" (I3 do modelo) —
  qualquer push passaria a escrever links em várias filas e a
  disciplina de identidade `blocked_on` (que assume uma fila)
  deixava de ser checkável por comparação simples. Rejeitado pelo
  programa.
- **Notification bound a vários TCBs:** quebra a leitura seL4 e
  exige um segundo registo de donos por notification; um TCB só
  pode consumir uma ligação, logo a cardinalidade 1:1 basta.
- **Badge implícita por mint do IRQ path:** já era a forma — a row
  34 fica alinhada com ela em vez de o IRQ voltar a aceitar bits.
- **Entregar o sinal pela pending_ipc:** reutilizar
  `take_pending_ipc` para a classe sinal misturava sender-tid
  verdadeiro com a sentinela — o campo separado `ipc_notified`
  mantém o invariante "pending_ipc ⇒ sender real" intacto.
- **Unbind implícito no primeiro sinal consumido:** torna a
  ligação one-shot — escondia bugs de setup (um domínio que espera
  dois sinais perderia o segundo). Ligação persistente até unbind
  ou teardown, como seL4.

## ABI

| Row | Nome | RDI | RSI | RDX | R10/R8/R9/R12 | RAX |
|-----|------|-----|-----|-----|---------------|-----|
| 92 | `SYS_TCB_BIND_NOTIFICATION` | tcb_cptr (WRITE) | notif_cptr (READ); 0 = unbind | — | — | 0 / MAX |
| 34 (re-aim) | `SYS_SIGNAL` | notif_cptr (WRITE) | ~~bits~~ ignored | — | — | 0 / `SYS_ERR_NOTIFICATION_UNBADGED` |

Erro novo na lapse band: `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX - 27`
(novo `LAPSE_BAND_FLOOR`). Semântica de sinal na saída do RECV:
`out_sender_tid = u64::MAX`, `out_badge = word`, `out_label = 0`,
`out_length = 1`, `out_words[0] = word`, `RAX = word`.

## Invariantes

Nenhum invariante enfraquecido. A remoção do bound TCB da fila do
endpoint usa `remove_thread` — a mesma splice por identidade que
governa purge/destroy (o nó só sai da fila se `blocked_on` ainda
nomear aquele endpoint; `ipc_block_seq` continua a governar purgas
deferred). O modelo da Fase 0 ganha o invariante `I9` (simetria do
emparelhamento bound ↔ bound_tcb) e o evento `SignalRefused` para
o arm UNBADGED — a cobertura de interleavings passa a incluir
bind/unbind/signal sob holds `CAP_SPACE → THREADS[t]`.
