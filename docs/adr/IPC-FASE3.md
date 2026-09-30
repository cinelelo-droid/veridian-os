# IPC-FASE3: reply simétrico — envelope completo, direitos preservados, wake tipado

- **Data:** 2026-09-30
- **Estado:** RATIFICADO — quarta fase do programa de evolução IPC.
- **Âmbito:** `shared/src/syscall_abi.rs` (row 91 `SYS_REPLY` + erro
  `MAX-26`), `kernel/src/syscall/abi.rs` (twin),
  `kernel/src/syscall/mod.rs` (leg reply factorizado + arm novo +
  envelope simétrico + consume `ipc_reply_lost` nos sites de
  `SYS_CALL`), `kernel/src/cap/space.rs` (remoção da redução
  automática a WRITE na leg reply),
  `kernel/src/sched/scheduler.rs` (`wake_reply_waiters_of` +
  `take_ipc_reply_lost` + sweeps em suspend/delete/fault),
  `kernel/src/sched/tcb.rs` (`ipc_reply_lost`),
  `kernel/tests/ipc-model/` (`flag_reply_lost` + resolução
  `ReplyLost`), `kernel/tests/r01a-host/src/r_ipc_fase3.rs`,
  contrato `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`.
- **Row 91:** primeira row livre acima de 90 (87 `SYS_TCB_SET_IPC_BUFFER`,
  88 `SYS_IRQ_CONTROL`, 89/90 `SYS_NBSEND`/`SYS_NBRECV`) — escolhida
  pela regra do brief do programa.

## Problema

Três assimetrias heredadas tornam a perna de reply um caso especial
propenso a bugs (nenhuma é bug de implementação — são decisões de ABI
da Fase 0 cristalizadas em ADR-0010 e no descarte pre-Fase-1):

1. **O reply leva só word0 + label.** `SYS_REPLY_RECV` recusa
   `R10 != 0` e nunca leu `send_words`: um servidor não pode devolver
   mais do que uma word e um label — bulk data exige o stream de
   chunks do ADR-0009 ou um frame grant para uma resposta que caberia
   no envelope de 8 words que `SYS_SEND` já transporta.

2. **Duas semânticas de reply coexistiam no contrato.** O item 13 do
   §3.6 documentava um alvo de reply "promovido por entrega
   encadeada" cuja RSI guardada era lida como ponteiro `RecvOutput`
   — uma segunda semântica morta por construção depois de
   F-ULIB-REV-1-3/F-IPC-1-11 (a promoção só liga frames `SYS_CALL`;
   o arm do non-CALL ficou um ramo morto dentro do commit que o
   próprio código anotava como "dead by gate").

3. **Política de direitos no kernel.** A leg reply mintava cada cap
   entregue: `Endpoint`/`Notification` → `∩{WRITE}`, todos os outros
   tipos → `{NONE}` (`reply_leg_delivered_cap`, space.rs). Um
   servidor não pode devolver um frame `READ|WRITE` ao cliente —
   o kernel decide os direitos que o reply transporta, não o
   sender que tem autoridade para delegar.

4. **Morte do servidor deixa o cliente pendurado para sempre.**
   Nenhum caminho acorda um cliente em `BlockedOnReceive +
   reply_thread == Some(S)` quando `S` morre, é suspenso ou tem a
   cadeia de reply demolida por `SYS_TCB_FAULT_REPLY` —
   `reply_thread`/`reply_owed` são limpos *no próprio TCB*, mas os
   clientes que apontam para ele esperam sem prazo nem erro.

## Decisão

1. **O reply usa o envelope de send — verbatim.** `SYS_REPLY_RECV`
   (e o novo `SYS_REPLY`) lê a mensagem de reply exactamente como
   `SYS_SEND`/`SYS_CALL`: `RSI`=word0, `RDX`=label,
   `R10`=extra_count (0..7), `R8`=ponteiro de extra words no caminho
   unbuffered (`send_words[7]` no buffer ligado — o campo R8 deixa de
   ser reservado na reply leg, F-22-2 revogado para a reply leg),
   `R9`=num_caps (0..3), `R12`=cptrs_ptr no caminho unbuffered
   (`send_cptrs[3]` com buffer). `info.length = 1 + extra_words`;
   as words extra chegam ao cliente por `out_words[1..]` do
   `RecvOutput`/`IpcBufferAbi` — a máquina de copyout da Fase 1
   cobre 8 words sem alteração. A entrega ao cliente passa a estampar
   o relatório simétrico do RECV: `RAX`=word0, `RDX`=label,
   `RSI`=tid do servidor, `RDI`=0 (o reply não transporta badge),
   `R8`≠0 iff extra words, `R9`=count depositado, `R12`=slot0, `R13`/`R14`=0.

2. **Uma só semântica de reply.** O alvo é sempre um cliente
   `SYS_CALL`-framed: a promoção por entrega encadeada só liga
   (`reply_thread`, `BlockedOnReceive`) a frames `SYS_CALL`
   (`is_syscall`/`is_call` gates nas quatro pernas), e o leg recusa
   qualquer alvo non-CALL como pairing rasgado — ambos já portões de
   produção. A segunda semântica documentada (RSI-as-out-ptr) é
   **eliminada**: o item 13 do §3.6 passa a declarar a semântica
   única e o braço morto do commit (`tx_frame.rax != SYS_CALL`)
   sai do código. O alvo do reply continua a ser o estado implícito
   do TCB (`reply_owed` → `reply_thread`) — nunca um thread-id
   passado pelo utilizador.

3. **Direitos preservados.** `reply_leg_delivered_cap` e o braço
   `IpcDepositLeg::Reply` de narrow mint desaparecem — a leg reply
   entrega a capability **verbatim**, como a leg send. O kernel
   continua a aplicar só os invariantes globais, inalterados:
   `Authority` nunca transfere, cada cap residente prova `GRANT`,
   device-resource caps só depositam no `OwningRoot` (ver §"porquê
   no kernel" abaixo), o deposit deriva na CDT e as regras
   cross-root de `Frame`/`SharedFrame` exigem `REVOKE`. Se um
   servidor quiser dar menos direitos, deriva uma capability reduzida
   **antes** de a enviar — o kernel não estreita por ele.

4. **A janela de recepção do cliente aplica-se ao reply.** Regra 6
   da decisão A (Fase 1) já é produção e fica verbatim: o deposit da
   leg reply consulta a janela declarada do cliente dentro do mesmo
   hold `CAP_SPACE → THREADS[client]`; uma janela que não comporta as
   caps devolve `SYS_ERR_IPC_NO_RECV_SLOTS` ao servidor com
   `reply_owed` restaurado — o alvo de reply **não é consumido**.
   Cliente unbuffered = caminho legado (free-scan + relatório de
   registos limitado a slot0 — bound honesto, inalterado).

5. **`SYS_REPLY` (row 91) — reply isolado, sem perna de recepção.**
   O alvo é o `reply_owed` implícito do TCB do servidor — nenhum
   cptr de endpoint é preciso nem lido (`RDI`/`R14`/`R15` reservados
   — ignorados). Devolve `0` num reply commitado;
   `SYS_ERR_IPC_NO_RECV_SLOTS` numa recusa de janela (binding
   restaurado); `u64::MAX` em misuse (sem dívida, alvo rasgado,
   frame movida). `SYS_REPLY_RECV` continua a ser a porta principal
   do servidor — `SYS_REPLY` existe para um servidor que responde
   sem escutar já o cliente seguinte. Ambas as portas correm a
   **mesma** leg reply factorizada (`reply_leg`), que consome o
   `reply_owed`, revalida o alvo, faz o deposit+commit sob um hold
   e classifica o resultado para o caller.

6. **O commit da leg reply exige a ligação viva.** Além da
   revalidação existente (geração + `BlockedOnReceive`), o plan
   closure do `ipc_reply_deposit_and_commit` passa a exigir
   `tcb.reply_thread == Some(server_idx)` no mesmo hold — fecha a
   janela em que o sweep da regra 7 podia desarmar `reply_thread`
   entre a revalidação e o commit (um reply commitado depois do
   wake armado resolveria duas vezes).

7. **`SYS_ERR_IPC_REPLY_LOST` (`u64::MAX - 26`) — wake tipado da
   morte do canal de reply.** Nova wake class `ipc_reply_lost` +
   consume `take_ipc_reply_lost()` (mesma disciplina de limpeza
   mútua dos irmãos) + sweep `wake_reply_waiters_of(server_idx)` que
   arma a flag, consome `reply_thread`, desarma o deadline e desbloqueia
   cada cliente `BlockedOnReceive && reply_thread == Some(S)` —
   e limpa o `reply_owed` do próprio S. O sweep corre **post-hold**
   (nunca debaixo de CQ/THREADS do caller) em quatro pontos:
   - `suspend_thread` que tenha suspendido S;
   - `delete_thread_impl` depois do erase (cobre door delete,
     teardown interno e o erase do reaper);
   - `mark_dying_commit_pending_exit` (o mark de PROCESS_EXIT —
     o wake é imediato, não adiado ao reaper);
   - `fault_reply_thread` — a chain de reply do S já está demolida
     ali, por isso os clientes resolvem tipado e não ao re-acordar.
   O cliente retoma no seu site de `SYS_CALL` (parked em
   `BlockedOnReceive` ou promovido-ainda-parked em `BlockedOnSend`)
   e devolve `SYS_ERR_IPC_REPLY_LOST`. Distinto de
   `SYS_ERR_IPC_CANCELLED` (o wait do *próprio* thread cancelado por
   suspend) e de `SYS_ERR_OBJECT_DESTROYED` (o objecto de rendezvous
   morreu): aqui o canal *de reply* morreu — o peer da dívida.
   Entra na tabela §2 e torna-se o novo `LAPSE_BAND_FLOOR`.
   O descarte reply→target-dead/suspenso da Fase 2 fica simétrico:
   além de largar o binding, limpa `reply_thread` e arma
   `ipc_reply_lost` no cliente que ainda aponta para o servidor —
   um cliente suspenso re-acorda com o erro tipado em vez de ler um
   rax stale.

8. **Fastpath — bound honesto, verbatim:** o fastpath
   `SYS_REPLY_RECV` continua gated a `R10=R9=R15=0` — serve só
   replies word0+label sem caps; um reply com words extra ou caps
   resolve inteiro no slowpath. `SYS_REPLY` não tem fastpath —
   resolve sempre no slowpath (a porta é nova; a sua latência não
   está no caminho quente do servidor, que continua a ser
   `REPLY_RECV`).

## Alternativas rejeitadas

- **Envelope de reply menor (manter só word0+label + caps).** Era a
  assimetria que a fase existe para remover — ADR-0010 RATIFIED-B
  fica **revogada** (o novo envelope é o send, não um terceiro
  formato).
- **Redução automática mantida para os não-canal (mint a `{NONE}`).**
  Idem — política de direitos no kernel impede ao servidor delegar o
  que tem autoridade para delegar; a redução derivada antes do envio
  cobre o caso de uso "dar menos" sem kernel a decidir.
- **Reply object / capability de reply (estilo seL4 reply cap).**
  O estado implícito do TCB já é a autoridade e evita mintear um
  objecto por CALL; o brief exige-o explicitamente ("o alvo é o
  estado implícito no TCB ou um objecto/capability de reply — nunca
  um ID de thread").
- **SYS_REPLY com cptr de endpoint.** O endpoint é irrelevante para a
  dívida — o binding `reply_owed` é a autoridade; exigir o cptr só
  adicionava uma lookup sem invariante novo.
- **Acordar clientes com `SYS_ERR_IPC_CANCELLED`/`OBJECT_DESTROYED`
  reutilizados.** Ambiguidade de classe: CANCELLED descreve o wait do
  próprio thread revogado por suspend; DESTROYED descreve o objecto
  de rendezvous. O peer da dívida morrer é terceira classe — erro
  dedicado, tabela §2, floor re-point.
- **Wake adiado ao reaper em PROCESS_EXIT.** O mark já é a decisão
  terminal — o cliente não deve esperar pela varredura do reaper.

### Porquê "device caps só para o OwningRoot" fica no kernel

A regra não é política de direitos transferíveis — é um **invariante
do registry de ownership**: `bindings_of`/`owner_of` na camada
`ownership` regista a que root CSpace cada recurso de dispositivo
está confinado, e a própria noção de "OwningRoot" só existe dentro do
kernel (é resolvida a partir do handle do root do deposit, sob o
mesmo `CAP_SPACE`). Mover a regra para a derivação em userspace daria
a um servidor a capacidade de exportar um cap de dispositivo para um
root não-owning — exactamente o escape que o invariante existe para
fechar — porque nenhum mecanismo de userspace observa o registry.
O kernel preserva os *direitos* verbatim (o que muda na fase) mas o
*destino* é invariante global: userland não pode decidir contra ele.
Está portanto na mesma classe que `Authority` não-transferível e
GRANT-a-gate — invariáveis de segurança, não política.

## Alterações à ABI

| Item | Mudança |
|---|---|
| `SYS_REPLY` | **row 91** — envelope de send verbatim (`RSI`=word0, `RDX`=label, `R10`=extra_count, `R8`=extra_ptr unbuffered/`send_words`, `R9`=num_caps, `R12`=cptrs_ptr unbuffered/`send_cptrs`); `RDI`/`R14`/`R15` reservados — ignorados → `0` / `SYS_ERR_IPC_NO_RECV_SLOTS` / `u64::MAX` |
| `SYS_REPLY_RECV` | **envelope simétrico** — `R10` passa a ser extra_count (0..7), `R8` passa a ser extra_ptr no caminho unbuffered (deixa de ser reservado); resto inalterado (RDI=ep READ, R14=out_ptr receive leg, R15=timeout receive leg) |
| entrega ao cliente | relatório simétrico do RECV — `RSI`=tid do servidor, `RDI`=0 (reply não transporta badge), `R8`≠0 iff extra words; `R10` deixa de ser ecoado; `out_words[1..]` no `RecvOutput`/`out_*` |
| `SYS_ERR_IPC_REPLY_LOST` | **`u64::MAX - 26`** — o peer da dívida de reply morreu/foi suspenso/demolido antes de responder; o cliente acorda tipado. `LAPSE_BAND_FLOOR` desce um degrau |
| direitos reply | caps de reply entregues **verbatim** (a mint `∩{WRITE}`/`{NONE}` é removida); gates globais inalterados |
| item 13 §3.6 | semântica RSI-as-out-ptr **eliminada** — alvo sempre `SYS_CALL`-framed |
| item 17 §3.6 | a remoção dos registos-envelope R8/R12 **não é executada** na Fase 3 — o reply leg passa a consumi-los como send; a reforma do caminho unbuffered fica adiada (ver disposição Fase-3) |

## Novos estados / novos erros

- **Erro:** `SYS_ERR_IPC_REPLY_LOST` (`u64::MAX-26`) — único código
  novo; §2 + `LAPSE_BAND_FLOOR`.
- **Estado do modelo:** nenhum estado novo no ciclo de vida da wait —
  a resolução é um novo *flag channel* `flag_reply_lost` consumido a
  `Erred` na mesma ordem timeout→destroyed→cancelled→reply_lost→
  pending; os eventos novos são `ReplyLost { wait }` (a evidência do
  sweep) e a sua arm em `Suspend`/`Recycle`/`ReplyLost`-arm.
- **Implementação:** flag TCB `ipc_reply_lost` + consume
  `take_ipc_reply_lost()` + sweep `wake_reply_waiters_of`.

## Invariantes verificadas

As 8 de pé (I1–I8, ADRs IPC-FASE0/1/2) inalteradas — nenhuma
enfraquecida:

| # | Invariante | Efeito da fase |
|---|---|---|
| I1 | nenhum deposit sem commit | inalterada — o deposit reply continua dentro do mesmo hold combinado |
| I2 | nenhuma entrega a TCB reciclado | reforçada — o plan da leg reply passa a exigir a pairing `reply_thread` viva no hold |
| I3 | waiter nunca em duas filas | inalterada — o reply wait continua queue-less |
| I4 | cancel/purge nunca tocam instância posterior | estendida — `ipc_reply_lost` é uma quarta wake class com a mesma disciplina seq/consume |
| I5 | destroy acorda waiters exactamente uma vez | estendida na forma — a morte do *peer* acorda os reply-waiters uma vez (`wake_reply_waiters_of` idempotente) |
| I6 | timeout nunca deixa caps sem contrato | inalterada |
| I7 | recusa de janela não altera fila/receptor | inalterada — regra 6 verbatim na leg reply |
| I8 | entrada NB nunca bloqueia | inalterada |

E o pin novo da fase: `SYS_ERR_IPC_REPLY_LOST` é a única resolução de
um reply wait cujo servidor morre/suspende/demole — nunca `Delivered`
sem peer vivo, nunca pendurado sem prazo nem erro.

## Evidence shape

- `r_ipc_fase3.rs` (host, kernel real montado): deposit reply entrega
  cap `Endpoint` `READ|WRITE|GRANT` **verbatim** (não WRITE); reply
  caps vs janela do cliente → `WindowRefused`/`NO_RECV_SLOTS` sem
  consumir o alvo; `wake_reply_waiters_of` sobre cliente
  `BlockedOnReceive+reply_thread` → flag armada + `reply_thread`
  limpo + unblock + consume → `REPLY_LOST`; suspend/delete do
  servidor → sweep; descarte para alvo suspenso arma a flag (re-acorda
  tipado); anchors (`SYS_REPLY=91`, `SYS_ERR_IPC_REPLY_LOST=MAX-26`,
  `LAPSE_BAND_FLOOR`, arm `SYS_REPLY`, `reply_leg`, sweep call-sites,
  `ipc_reply_lost`, remoção da mint); bookkeeping.
- `ipc-model`: `flag_reply_lost` + resolução reply-lost em
  `Suspend`/`Recycle` + `Action::ReplyLost` na exploração bounded;
  invariants I1–I8 verdes; perna loom inalterada (modela fila+commit
  sem pairing — sem twin do sweep).
- Gates: r01a-host `--lib`, `check-abi-freeze.sh` (§8 amendment +
  rebake — row + erro + disposição mudam o wire), `cargo check
  -p veridian-kernel --target x86_64-unknown-none`, `ipc-model`
  (std + loom + kani). Sidecar
  `kernel/logs/solo-integration/ipc-fase3.cmd.txt`, lane doc
  `docs/tracku/IPC_FASE3.md`, PR contra `wave1/integration`.
