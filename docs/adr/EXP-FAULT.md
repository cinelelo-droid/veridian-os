# EXP-FAULT: entrega tipada de faults a userland (fault notifications ao estilo seL4)

- **Data:** 2026-09-30
- **Estado:** RATIFICADO for this lane (gate-green; hostile review
  `docs/reviews/REVIEW_EXP_FAULT.md` after landing, per wave protocol).
- **Base:** `origin/wave1/integration` @ `4a50e8145`; branch `exp/fault-endpoints`.
- **Wire surface:** `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs`
  (row **91** `SYS_TCB_SET_FAULT_NOTIFICATION`, the `SYS_ERR_FAULT_*` band
  `MAX-26..28`, `EXIT_REASON_FAULT_LOOP` = 3, `EXIT_REASON_FAULT_UNDELIVERABLE`
  = 4, `LAPSE_BAND_FLOOR` re-point), `kernel/src/syscall/mod.rs` (one new
  dispatch arm). §8 amendment `docs/ring0/decisions/A-EXP-FAULT-1-FAULT-NOTIFICATION.md`.
- **Mechanism (kernel-internal):** `kernel/src/sched/fault_route.rs` (pure
  policy + leaf delivery queue — host-mounted), `kernel/src/sched/tcb.rs`
  (three TCB fields), `kernel/src/arch/x86_64/interrupts.rs`
  (`handle_user_fault` route leg), `kernel/src/sched/scheduler.rs`
  (drain + kill legs, `fault_inflight` clears), `kernel/src/syscall/abi.rs`
  (drain hook inside `drain_pending_irq_deliveries`).
- **Scope discipline:** no new drivers, no Linux code, no new CapType, no
  new ThreadState. Rows 26/27/28 (`SYS_TCB_SET_FAULT_HANDLER`,
  `SYS_TCB_FAULT_REPLY`, `SYS_TCB_FAULT_GET_SNAPSHOT`) stay byte-identical
  on the wire.

## Problema

A thread de ring 3 que faz fault hoje tem dois destinos
(`interrupts.rs::handle_user_fault`):

1. **Sem handler** → `park_faulted`: `FAULTED` exit-status + park em
   `ThreadState::Faulted`. Ninguém é avisado; o supervisor só descobre se
   fizer polling de `SYS_TCB_EXIT_STATUS` (row 80) ou do snapshot (row 28).
2. **Handler endpoint (row 26)** → `ep.send` síncrono **dentro do contexto
   de exceção**, sob `CAP_SPACE`. Três defeitos estruturais:
   - **Notice perdido** (F-IPC-1-7 residue): sem receiver à espera, o
     `SendResult::Blocked` é desfeito (`remove_thread_from_ipc_queues`) e a
     vítima faz park em `Faulted` sem que nenhum aviso chegue ao handler —
     e sem exit-status registado (ao contrário de `park_faulted`).
   - **Janela reply-antes-do-park:** o receiver é acordado *antes* de a
     vítima estar em `Faulted` (`unblock_thread` corre antes de
     `block_current(Faulted)`); um handler noutro CPU que faça
     `SYS_TCB_FAULT_REPLY` nessa janela recebe `"thread is not faulted"` e a
     vítima fica parked para sempre.
   - **Sem prevenção de fault-loop e sem política para handler morto** além
     de "cap morto → park". Um handler que faz fault sobre a sua própria
     rota encrava o sistema em silêncio.
3. O contrato §6 ainda diz "**fail-closed halt** in this phase" — texto
   stale desde F-ARCH-1-4 (o código faz park em `Faulted`, não halt).

## Decisão

### D1. Forma do binding — door dedicada, row 91 `SYS_TCB_SET_FAULT_NOTIFICATION`

```
RDI = victim_tcb_cptr   Tcb + WRITE, bound, isolation rule of row 26
                        (same root, or REVOKE on the TCB cap).
RSI = notification_cptr Notification + WRITE (signal authority, as rows 32/77/88),
                        or 0 = clear the victim's fault route.
RDX = badge             nonzero iff RSI != 0 — stamped at bind (kernel-
                        authoritative; the delivery ORs only the recorded badge).
R10, R8, R9, R12        reserved, must be 0.
RAX out                 0 / SYS_ERR_FAULT_DENIED / SYS_ERR_FAULT_BADGE /
                        SYS_ERR_FAULT_LOOP.
```

O **handler** é a thread que chama a door — `(caller_idx, caller_gen)`
fica gravado na rota (`FaultRoute{notification, badge, handler_idx,
handler_gen}`), com a geração capturada sob o hold de `THREADS`. É esta
identidade que torna decidíveis a prevenção de loop (D4) e o fallback de
handler morto (D5) sem nenhuma consulta a `CAP_SPACE` no caminho de
exceção.

Precedência na exceção: rota de notification (row 91) → rota endpoint
legada (row 26, inalterada) → `park_faulted`. Row 26 fica congelada; a
row 91 é a forma recomendada.

### D2. Canal de entrega — badge de notification + registo tipado via row 28

A entrega é um `signal_and_consume(badge)` na notification da rota — a
mesma perna `F-20-7` usada por `SYS_SIGNAL` e pela drain de IRQ. É
**não-bloqueante por construção**: o sinal faz OR dos bits e acorda no
máximo um waiter; se não houver waiter, os bits acumulam na palavra (um
fault *nunca* se perde, ao contrário do `SendResult::Blocked` da row 26).

A carga tipada (vector, CR2/`fault_addr`, RIP, error code, RSP, RFLAGS,
RAX) já está em `FaultSnapshot`, escrita no TCB da vítima *antes* do
enqueue e lida pelo handler com `SYS_TCB_FAULT_GET_SNAPSHOT` (row 28,
`FaultSnapshotAbi` inalterado). O badge identifica a vítima (um badge
por vítima; badges distintos num mesmo objeto notification multiplexam N
vítimas num só handler).

**Diferida, nunca no contexto de exceção:** a exceção só faz
`queue_pending_fault_delivery` numa fila leaf (`PENDING_FAULT_DELIVERIES`,
spin `Mutex` + flag `AtomicBool` publicada depois do push — o molde
`PendingIrqDelivery` de F-EXPIRQ-REV-3). A perna `signal_and_consume`
(`CAP_SPACE` → `THREADS[waiter]`) corre em `drain_pending_fault_deliveries`,
chamada no topo de `drain_pending_irq_deliveries` — portanto em todos os
drain points já existentes: topo de `dispatch()`, reclaim round,
`ap_idle_loop`, BSP idle loop e `reap_dead_bound_interrupts`.

### D3. Estado da vítima — suspensa até ao reply (seL4-style)

A vítima faz park em `ThreadState::Faulted` (sem novo estado) até o
handler responder com `SYS_TCB_FAULT_REPLY` (row 27, ações
RESTART/RESUME/RESTART_AT/PATCH_CONTEXT inalteradas). Nenhum exit-status
é registado no caminho de entrega — a vítima está viva e resumível;
`FAULTED`/`KILLED` só se registam nos caminhos terminais (D4/D5), o que
mantém *first-terminal-wins* (ADR-0013) honesto.

**Janela reply-antes-do-park fechada:** a drain só sinaliza quando a
vítima já publicou `Faulted` (lido sob `THREADS[v]`). Se a vítima ainda
está `Running` com o mesmo `fault_seq` e `fault_inflight` — ou seja, está
entre o enqueue e o `block_current(Faulted)` no seu CPU — a entrada é
**re-enfileirada** (`Defer`) para o próximo drain point. Nunca há sinal
antes do park.

### D4. Prevenção de fault-loop (obrigatório)

Três campos novos no TCB: `fault_route: Option<FaultRoute>`,
`fault_seq: u64` (incrementado em cada fault de ring 3, sob
`THREADS[cur]`), `fault_inflight: bool` (true entre o enqueue e o fim do
fault — limpo por `fault_reply_thread` em todas as ações, por
`suspend_thread` no mapeamento `Faulted → Suspended` *e* no braço
`Running → Suspended` (uma marca que aterra na janela enqueue→park ganha
o park — `block_current` honra `Suspended` — e a entrada fica obsoleta),
e pelos caminhos de kill). corr-exp-fault (F-EXPFAULT-REV-3): a marca só é
armada no segundo hold se esse hold ainda vê o mesmo `fault_seq` e o
estado `Running` (um suspend que ganhou a janela resolve o fault — sem
entrega, o park honra `Suspended`), e `resume_thread` limpa
`fault_inflight` (um resume resolve sempre o fault — o re-fault é novo,
nunca um kill L1). O kill em exceção (L1/L2/D5) grava o registo `KILLED`
dentro do hold de `park_current_killed` (F-EXPFAULT-REV-5), a mesma forma
de commit de `fault_kill_parked`.

Regras (`fault_route::classify_fault`, pura, host-executável):

- **L1 — fault durante a entrega:** uma thread que faz fault com
  `fault_inflight == true` (a entrega/resposta do fault anterior ainda não
  terminou) é **morta imediatamente**, sem segunda entrega:
  `KILLED | EXIT_REASON_FAULT_LOOP` + park terminal em `Inactive`
  (`scheduler::park_current_killed` — ao contrário de `block_current`,
  uma marca `Suspended` concorrente não ganha: o registo `KILLED` já foi
  escrito, a thread nunca mais corre).
- **L2 — fault no handler:** uma thread que é o handler designado de
  alguma rota viva (`handler_idx/handler_gen` == a sua identidade) e faz
  fault é morta imediatamente (`EXIT_REASON_FAULT_LOOP`), sem entrega a
  ninguém — nem à sua própria rota. Um handler nunca propaga faults,
  logo nenhum ciclo de handlers existe em runtime.
- **L3 — ciclos na bind:** a row 91 recusa `SYS_ERR_FAULT_LOOP` quando a
  vítima é o próprio caller (auto-handler) ou quando a rota do caller já
  nomeia a vítima como handler (2-ciclo). Ciclos mais longos são
  quebrados por L2 em runtime.
- **L4 — fault em modo kernel:** `handle_user_fault` devolve `false` se
  `cs & 3 != 3`, antes de qualquer leitura da rota; a drain corre em
  modo kernel, logo um fault durante a entrega *propriamente dita* nunca
  é encaminhado (halt/usercopy redirect como hoje). Nenhum fault de
  kernel chega a userland.
- **L5 — at-most-once:** cada entrada transporta `(victim_idx,
  victim_gen, seq)`; a drain descarta entradas cujo `seq` já não é o
  atual, cuja geração mudou, ou cuja vítima já não tem `fault_inflight`.
  A fila faz coalesce por `victim_idx` e guarda só a entrada mais nova
  por `(victim_gen, seq)` (as gerações são globalmente monótonas —
  `NEXT_GENERATION`), logo tem no máximo uma entrada por slot de thread e
  um re-enqueue `Defer` nunca sobrescreve uma entrada mais nova. Um
  `const` assert no scheduler fixa `PENDING_FAULT_DELIVERIES_MAX >=
  MAX_THREADS`.

### D5. Handler morto ou revogado → kill + reap (obrigatório)

- **Na exceção:** rota presente mas handler não vivo (slot vazio,
  geração diferente, `dying`, ou estado `Inactive`/`Faulted`) → vítima
  morta: `KILLED | EXIT_REASON_FAULT_UNDELIVERABLE` + park em `Inactive`.
- **Na drain:** mesmo teste repetido sob `THREADS[h]`; e se
  `with_notification_mut` devolve `None` (cap revogado — incluindo a
  cascata exp-revoke que mata a aresta CDT — ou objeto destruído,
  `cap_usable` falha) → `fault_kill_parked(v, gen, seq, UNDELIVERABLE)`:
  sob `CORE_QUEUES` + `THREADS[v]`, só se a vítima ainda está `Faulted`
  com o mesmo `generation`/`fault_seq`, estado → `Inactive` + exit-status.
- **Fila cheia** (inalcançável com coalesce por vítima e capacidade =
  `MAX_THREADS`) → fail-closed: mesma morte `UNDELIVERABLE`, contada.
- "Reap" é o reap existente: a thread morta fica bound em `Inactive` com
  o exit-status `KILLED`, que o detentor do TCB cap lê e consome com
  `SYS_TCB_EXIT_STATUS` (row 80) e liberta com `SYS_TCB_DELETE`.

### D6. Números — row 91, band `MAX-26..28`

Rows 87 `SYS_TCB_SET_IPC_BUFFER`, 88 `SYS_IRQ_CONTROL`, 89/90
`SYS_NBSEND`/`SYS_NBRECV` estão ocupadas nos dois twins; **91** é o
primeiro número livre e mantém a numeração densa 0…91 (verificado em
`shared/src/syscall_abi.rs` e `kernel/src/syscall/abi.rs`).

| Code | Name | Meaning |
|---|---|---|
| `MAX-26` | `SYS_ERR_FAULT_DENIED` | cap/authority/incarnation refusal (TCB cap wrong type/rights/unbound/isolation, notification wrong type or missing WRITE, target generation moved or `dying`, reserved args nonzero) |
| `MAX-27` | `SYS_ERR_FAULT_BADGE` | `RSI != 0` with `badge == 0`, or `RSI == 0` with `badge != 0` |
| `MAX-28` | `SYS_ERR_FAULT_LOOP` | victim == caller, or the caller's own route names the victim as handler |

`MAX-20` (`IPC_NO_RECV_SLOTS`), `MAX-21..24` (`SYS_ERR_IRQ_*`) e `MAX-25`
(`IPC_WOULD_BLOCK`) não são tocados. `LAPSE_BAND_FLOOR` re-aponta para
`SYS_ERR_FAULT_LOOP` (o código mais baixo), como nas lanes anteriores.
Exit reasons novos (classe `KILLED`): `EXIT_REASON_FAULT_LOOP = 3`,
`EXIT_REASON_FAULT_UNDELIVERABLE = 4`.

### D7. Ordem de locks e contexto de exceção

- **Exceção (ring 3, gate `0x8E` → IF=0):** o CPU corrente não segura
  nenhum lock do kernel (estava em ring 3), logo o contexto equivale a
  uma entrada de syscall (também IF=0, F-22-12). A perna de exceção toma
  apenas `THREADS[cur]` (snapshot/seq/inflight/rota — já tomado hoje), o
  espelho lock-free `FAULT_HANDLER_MIRROR` para L2 (corr-exp-fault,
  F-EXPFAULT-REV-2: átomos, sem lock; só um *hit* toma um único
  `THREADS[i]` para verificar a rota viva), e a fila leaf. **Nunca
  `CAP_SPACE`** na rota de notification (a rota legada da row 26
  continua a tomá-lo — inalterada, ver alternativas). Custo: O(MAX_THREADS)
  loads atómicos por fault de ring 3, zero locks para um thread que nenhuma
  rota nomeia.
- **Drain (thread context, cada entrada com IF=0 — corr-exp-fault,
  F-EXPFAULT-REV-1):** o drain corre também no reclaim thread (IF=1), por
  isso cada entrada corre entre `disable_interrupts`/`restore_interrupts`,
  e a fila leaf só é tomada dentro de `without_interrupts`. Ordem:
  `THREADS[v]` (solto) → `THREADS[h]` (solto) → `CAP_SPACE { notification
  → THREADS[waiter] }` (a ordem existente de `with_notification_mut`) →
  `CORE_QUEUES → THREADS` (`unblock_thread` / `fault_kill_parked`) →
  `EXIT_STATUS` (leaf). Nunca `CAP_SPACE` debaixo de `THREADS`/`CORE_QUEUES`.
- **Bind (row 91, syscall, IF=0):** `FAULT_BIND_LOCK` (leaf, F-EXPFAULT-REV-4)
  → `THREADS[caller]` (solto) → `THREADS[target]`; nunca tomado em exceção.
- **IRQ context:** não toca nesta maquinaria. Nenhum detentor de um lock
  que a exceção toma nesta maquinaria (fila leaf) corre com IF=1
  (F-EXPFAULT-REV-1 — a versão original deste parágrafo afirmava "não há
  inversão contra detentores IF=1", o que era falso para o drain no
  reclaim thread). Resíduo herdado, fora do âmbito: o reclaim thread segura
  `CAP_SPACE → THREADS[i]` com IF=1; o caminho de exceção base já toma
  `THREADS[cur]` (snapshot), e L2 só toma `THREADS[i]` num *hit* do espelho.

## Novos estados

Nenhum `ThreadState` novo. Três campos TCB (`fault_route`, `fault_seq`,
`fault_inflight`), uma fila leaf com flag, duas exit reasons.

## Impacto nos invariantes

- **índice+geração:** vítima `(idx, gen)` e handler `(idx, gen)` em cada
  rota/entrada; o cap notification revalidado por `cap_usable` em cada
  entrega; a bind escreve só na incarnação sondada e não-`dying`.
- **um waiter, uma fila:** a vítima em `Faulted` não entra em nenhuma
  fila IPC na rota de notification; `signal_and_consume` usa a fila da
  notification tal como `SYS_SIGNAL`.
- **commit atómico:** `fault_kill_parked` e a transição da rota correm
  sob o hold `CORE_QUEUES`+`THREADS` com o gate estado+geração+seq.
- **`ipc_block_seq`:** não tocado (nenhuma espera IPC criada ou
  cancelada; a vítima não bloqueia em IPC).
- **hold order:** D7.
- **first-terminal-wins:** a entrega não regista exit-status; só os
  caminhos terminais o fazem.

## Alternativas rejeitadas

1. **Reutilizar o binding de notification existente** (o registo
   `BOUND_INTERRUPTS` de rows 32/77/88, com uma pseudo-linha por vector
   de exceção): o registo é por *linha*, não por *thread* — não guarda a
   identidade da vítima nem do handler, não tem geração de TCB, e
   misturaria faults com IRQs no mesmo espaço de dedupe. Também não existe
   binding notification↔TCB no kernel atual para reutilizar. Rejeitada.
2. **Reply cap (estilo seL4 clássico, fault IPC com `SYS_CALL` implícito
   e reply object):** exige um objeto reply e um rendezvous síncrono —
   bloqueia quando o handler não está em receive, que é exatamente o
   defeito de notice perdido da row 26. Row 27 já é a "reply" tipada e
   gated por TCB cap. Rejeitada.
3. **Mensagem IPC completa via `send_nb` no endpoint da row 26:** não
   bloqueia, mas sem receiver resolve `WouldBlock` e o fault perde-se na
   mesma; e continua a tomar `CAP_SPACE` no contexto de exceção. Rejeitada
   (o registo tipado já existe via row 28 — o badge chega).
4. **Vítima morre logo após a notificação:** impede resume/patch
   (debuggers, pagers, emulação de instruções) e contradiz a row 27.
   Rejeitada; a morte fica reservada a loops e handler morto.
5. **Handler explícito via R10 = handler TCB cptr:** mais autoridade a
   validar (outro cap, outra regra de isolamento) para o mesmo efeito;
   o caller-as-handler cobre o caso supervisor. Registado como extensão
   futura.
6. **Entregar no contexto de exceção** (sem fila): obrigaria a
   `CAP_SPACE` na exceção e reabre a janela reply-antes-do-park.
   Rejeitada.
7. **Fault budget/contador por thread para loops resume→fault:** um loop
   resume→fault legítimo é política de userland (o handler decide); o
   kernel só mata loops que *ele* não consegue servir (L1/L2).

## Notas de implementação

- `fault_route.rs` é puro (sem `THREADS`/`CAP_SPACE`) e montado no host
  harness em `crate::fault_route` — as pernas semânticas (classify_fault,
  classify_drain, validate_bind, fila/coalesce/flag) executam em host.
- As pernas de exceção/scheduler (`handle_user_fault`,
  `drain_pending_fault_deliveries`, `fault_kill_parked`) não são
  montáveis no host harness (interrupts.rs/scheduler.rs não estão
  montados); os pins são source anchors e as pernas dinâmicas ficam
  *parked* verbatim.
- O contrato §6 é corrigido: o texto "fail-closed halt" é substituído
  pelo comportamento real (park `Faulted` + exit-status `FAULTED`), e a
  row 91 é documentada.
