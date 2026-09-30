# IPC-FASE1: IPC buffer por TCB + janela de recepção explícita

- **Data:** 2026-09-29
- **Estado:** RATIFICADO — segunda fase do programa de evolução IPC
  (decisão do utilizador: opção **A** — `SYS_ERR_IPC_NO_RECV_SLOTS`,
  com as 7 regras vinculativas registadas abaixo).
- **Âmbito:** `shared/src/syscall_abi.rs` (row 86 + erro `MAX-20` +
  layout `IpcBufferAbi`), `kernel/src/syscall/abi.rs` (twin),
  `kernel/src/sched/tcb.rs` (`ipc_buffer`), `kernel/src/cap/space.rs`
  (depósito por janela + checked-pops + a varredura de reclaim
  `any_ipc_buffer_binding`),
  `kernel/src/ipc/buffer.rs` (novo — acesso phys-only ao buffer),
  `kernel/src/syscall/{mod.rs,helpers.rs}`, fastpath
  `arch/x86_64/syscall.rs`, `kernel/tests/ipc-model/` (I7 + acções
  novas), `kernel/tests/r01a-host/src/r_ipc_fase1.rs`, contrato
  `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`.

## Problema

Três defeitos estruturais no caminho IPC actual (nenhum é um bug de
implementação — são decisões da ABI pré-Fase-1 que a Fase 0 mediu):

1. **Depósito de caps por sondagem livre.** O kernel escolhe os slots do
   receptor por varrimento a partir do slot 16 do root CNode
   (`deposit_ipc_caps_leg`): o receptor não controla *onde* as caps
   chegam, e um flood de envios com caps enche o CSpace do receptor —
   DoS por preenchimento sem que o receptor tenha autoridade de recusa.
2. **Sem janela de recepção.** A F-22-2 removeu os campos RDX/R8/R13 que
   fingiam janela (validados mas nunca consumidos). Não existe
   mecanismo para o receptor declarar slots de destino antes de
   bloquear — a recusa de caps acontece *depois* do pop, por depósito,
   quebrando o contrato de fila.
3. **Copyout falível via endereço virtual do utilizador.** A saída
   (`RecvOutput`) é escrita por `copy_to_user` no vspace do receptor —
   falha depois do commit → `SYS_ERR_IPC_COPYOUT`, mensagem perdida com
   caps já instaladas. Idem para o envelope de envio (palavras extra e
   CPtrs lidos por `copy_from_user` em ponteiros R8/R12).

## Decisão (opção A — `SYS_ERR_IPC_NO_RECV_SLOTS`)

1. **`SYS_TCB_SET_IPC_BUFFER` (row 86)** — liga um frame (≥ 1 página)
   a um TCB como IPC buffer. O TCB guarda a referência ao objecto;
   a varredura `any_ipc_buffer_binding` sobre os TCBs vivos impede
   `free_frame_object`/`reclaim_pins` de libertar o frame enquanto
   ligado — a própria ligação é o pin (consultada dentro de
   `free_frame_object` após o unmap das traduções, com a
   `frame_ref` da ligação como chave). `frame_cptr = 0` desliga.
   O kernel acede ao buffer
   **exclusivamente por endereço físico via direct map** — nunca pelo
   vaddr do utilizador — tornando a escrita de saída infalível por
   construção (sem `copy_to_user`, sem falha pós-commit).

2. **Layout `IpcBufferAbi` (`#[repr(C)]`, 512 bytes)** —
   três regiões:
   - *envelope de envio* (escrito pelo user, lido pelo kernel):
     `send_words[7]` (palavras extra além de word0) + `send_cptrs[3]`
     (CPtrs das caps a transferir). As contagens continuam em
     `R10`/`R9` — com buffer ligado, `R8`/`R12` são ignorados.
   - *janela de recepção* (escrita pelo user, lida pelo kernel no
     commit): `recv_dest_cnode` (CPtr do CNode destino na root do
     receptor), `recv_first_slot`, `recv_slot_count ≤ 3`.
   - *saída* (escrita pelo kernel, lida pelo user):
     `out_sender_tid`, `out_badge`, `out_label`, `out_length`,
     `out_words[8]`, `out_extra_caps_count`, `out_cap_slots[3]` —
     a forma `RecvOutput` transportada por físico.

3. **Semântica híbrida (explicitamente decidida).** Um receptor **com
   buffer ligado** usa o caminho novo: caps só entram na janela
   declarada, saída só vai para o buffer (R14 ignorado). Um receptor
   **sem buffer** usa o caminho legado verbatim: sondagem livre a
   partir do slot 16, `RecvOutput` por R14, mitigação COPYOUT. Um TCB
   sem buffer nunca recebe `NO_RECV_SLOTS` — o erro é exclusivo do
   par (sender cap-carrying × receptor buffered-sem-janela-suficiente).
   "Sem janela" nas regras abaixo = receptor com buffer ligado cuja
   janela declarada não cobre as caps desse sender.

4. **As 7 regras vinculativas da decisão A:**

   | # | Regra | Implementação |
   |---|---|---|
   | 1 | A janela é verificada **antes** do pop, sob o mesmo hold do commit; insuficiente → o receptor fica na fila; **proibido** pop+requeue (quebra FIFO e toca `ipc_block_seq`) | `peek_recv_candidate` read-only + `ipc_recv_window_fits` dentro do hold `CAP_SPACE`; o `ep.send`/`pop_recv` só corre quando a janela couber |
   | 2 | Não se saltam receptores — receiver head sem janela → o sender falha | o peek escolhe o primeiro candidato entregável (o mesmo que o pop escolheria); se a janela dele falhar, o send devolve `NO_RECV_SLOTS` sem tocar na fila |
   | 3 | Sender já bloqueado: um receptor que chega sem janela e encontra head com caps → o sender acorda com `NO_RECV_SLOTS`; o receptor continua para o sender seguinte ou bloqueia; **RECV nunca falha por causa de um sender** | `pop_send_window_checked`: dequeue do sender (`remove_thread`), `pending_send_error = NO_RECV_SLOTS`, wake adiado para fora do hold; loop até candidato que caiba ou fila vazia → `Blocked` |
   | 4 | Nada se perde — falha tipo-cópia: o sender fica com as caps, sem estado parcial | a recusa acontece antes de qualquer slot escrito / qualquer dequeue do receptor; o sender nunca foi popped |
   | 5 | `SYS_CALL`: o cliente recebe `NO_RECV_SLOTS` e **não** entra em `BlockedOnReply` | o checked-pop corre antes de qualquer escrita `reply_thread`/`reply_owed` ou block |
   | 6 | Reply (Fase 3, definido já): cliente sem janela → o servidor recebe `NO_RECV_SLOTS` imediatamente sem bloquear; o reply target não é consumido; em `SYS_REPLY_RECV`, se o reply falha, a operação devolve erro e não entra no receive | o depósito por janela já existe no leg reply (`ipc_reply_deposit_and_commit`); o erro de depósito-janela devolve `NO_RECV_SLOTS` ao servidor e restaura `reply_owed` — a conversão "server gets NO_RECV_SLOTS immediately" é a forma existente do arm de erro; a re-priorização do reply leg fica para a Fase 3 |
   | 7 | Modelo: invariante nova + interleaving dirigido | `I7` no `ipc-model` ("falha de janela não altera a fila do receptor nem o CSpace do receptor") + teste dirigido: timeout do receptor a correr contra a verificação da janela |

5. **Validação da janela no commit.** A janela declarada é lida do
   buffer **e** revalidada dentro do hold
   `CAP_SPACE -> THREADS[receiver]` que já protege o depósito
   (`ipc_deposit_commit_leg`): `recv_dest_cnode` resolve na root do
   receptor para um CNode vivo com direito de insert
   (`resolve_dest_cnode`/`destination_cnode_allows_insert` — a mesma
   regra de autoridade do `SYS_CNODE_COPY`), `recv_slot_count ≥
   extra_caps`, slots `[first_slot, first_slot+count)` todos dentro
   do CNode destino e vazios (`destination_slot_is_empty`). `cap_slots`
   reportado = índices no CNode destino (o receptor conhece o seu
   `dest_cnode`).

6. **Mitigação do ABI antigo.** `SYS_ERR_IPC_COPYOUT` passa a devolver
   nos registos `label`, `badge`, `extra_caps_count` e `first_slot` para
   o receptor poder limpar as caps instaladas (a forma de reporte
   existente: RDX=label, RDI=badge, R9=cap_count, R12=first_slot — os
   mesmos campos que a entrega bem-sucedida escreve).

7. **Deprecações.** As linhas antigas que carregavam ponteiros de
   envelope — `SYS_SEND`/`SYS_CALL` `R8` (extra_ptr) e `R12`
   (cptrs_ptr) — ficam **deprecated** para threads com buffer ligado
   (ignoradas; o envelope é o buffer). Remoção marcada para o fim da
   Fase 3 — o caminho sem-buffer continua a consumi-las até lá. As
   linhas de janela RDX/R8/R13 (removidas em F-22-2) continuam
   reserved-ignored — a janela vive no buffer, não em registos.

## Alternativas rejeitadas

- **Semântica estrita ("sem janela ⇒ nunca caps", sem modo legado).**
  Quebra flag-day: todo o cap-transfer existente morre até todo o
  userland ligar buffers, e `SYS_TCB_SET_IPC_BUFFER` nem sequer existe
  ainda no momento em que a entrega acontece (boot, spawn, init). Os
  campos `cap_count`/`first_slot` da mitigação COPYOUT também só são
  vivos no modo híbrido. A migração gradual é a forma incremental que
  o programa pede ("sem reescrever o subsistema").
- **Janela em registos (ressuscitar RDX/R8/R13).** Registos não chegam
  a receptores *já bloqueados* — a janela tem de viver num objecto
  durável (o buffer) que o sender consulta no momento do pop. Foi a
  lição da F-22-2: validar-e-guardar sem consumir é um anti-padrão.
- **Pop+requeue do receptor em falha de janela.** Viola a regra 1:
  quebra FIFO, reescreve `blocked_on`/`ipc_block_seq` do receptor, e
  cria uma janela onde o receptor visivelmente "falta" à fila.
- **Copyout via vaddr do receptor como caminho do buffer.** Mantém a
  falha pós-commit que a fase existe para eliminar; a página do buffer
  está pinned, o direct map nunca falha.
- **Buffer partilhado por CSpace.** A janela é uma decisão por *espera*
  (por TCB) — partilhar um buffer entre threads do mesmo domínio
  serializa receives independentes e mistura autoridade de janelas.
- **Verificar a janela fora do hold `CAP_SPACE -> THREADS[peer]`.**
  Abre a TOCTOU que a regra 1 fecha — a leitura+revalidação corre onde
  o depósito corre, sem lock novo na hierarquia.

## Alterações à ABI

| Item | Mudança |
|---|---|
| `SYS_TCB_SET_IPC_BUFFER` | **row 86** — `RDI=tcb_cptr` (Tcb+WRITE, bound, isolation), `RSI=frame_cptr` (Frame+R\|W, objecto vivo; `0` = desligar), `RDX=user_vaddr` (hint registado — o kernel nunca o dereferencia) → `0` / `MAX` |
| `SYS_ERR_IPC_NO_RECV_SLOTS` | **`u64::MAX - 20`** — sender cujas caps não cabem na janela do receptor head; receptor nunca o recebe. `LAPSE_BAND_FLOOR` move para o novo piso |
| `IpcBufferAbi` | struct `#[repr(C)]` 512 bytes em `syscall_abi.rs` — envelope de envio + janela + saída (tabela de campos na secção normativa do contrato) |
| `SYS_SEND`/`SYS_CALL` `R8`,`R12` | deprecated quando o TCB tem buffer ligado (dados lidos do buffer); remoção marcada para o fim da Fase 3 |
| `SYS_RECV`/`SYS_REPLY_RECV` `R14` | ignorado quando o TCB tem buffer ligado (a saída vai para `out_*`) |
| `SYS_ERR_IPC_COPYOUT` | registos de mitigação: `RDX=label`, `RDI=badge`, `R9=cap_count`, `R12=first_slot` para cleanup do receptor (path legado) |

## Novos estados / novos erros

- **Erro:** `SYS_ERR_IPC_NO_RECV_SLOTS` (`u64::MAX-20`) — único código
  novo; entra na tabela §2 do contrato e no piso `LAPSE_BAND_FLOOR`.
- **Estado do modelo:** nenhum estado novo no ciclo de vida — a falha
  de janela é uma resolução `Erred` do *sender* (nunca do receptor) e
  um não-pop do *receptor* (permanece `Queued`); a acção nova é a
  verificação de janela pré-pop e o skip-com-erro do lado de recepção.

## Invariantes verificadas

As 6 de pé (I1–I6, ADR IPC-FASE0) inalteradas **mais**:

| # | Invariante | Mecanismo que a fixa |
|---|---|---|
| I7 | uma falha de janela não altera a fila do receptor nem o CSpace do receptor | o peek de janela é read-only sobre a recv-queue; a recusa devolve antes do pop; `NO_RECV_SLOTS` aterra só em waits do lado send; o evento `WindowRefused` regista `recv_len`/`caps` antes e depois e o check I7 exige igualdade |

E o pin estrutural da fase: a janela é lida e revalidada dentro do
mesmo hold `CAP_SPACE -> THREADS[peer]` do depósito — nenhuma lock nova
entra na hierarquia.

## Evidence shape

- `r_ipc_fase1.rs` (host, kernel real montado): bind/unbind do buffer,
  pin impede `free_frame_object`, send buffered vs receptor com janela
  suficiente (depósito nos slots declarados, `cap_slots` = janela),
  regra 1 (sender + receptor head buffered sem janela → `NO_RECV_SLOTS`,
  receptor intacto: `recv_head` inalterado, `blocked_on`/`ipc_block_seq`
  preservados), regra 2 (head sem janela seguido de receptor com janela
  — o sender falha, não salta), regra 3 (receptor buffered sem janela
  chega a senders com caps → senders acordados `NO_RECV_SLOTS`, receptor
  prossegue/bloqueia), regra 4 (revisão da fila + caps intactas após
  falha), regra 5 (CALL → `NO_RECV_SLOTS` sem `reply_thread`),
  depósito por janela no leg reply, saída `out_*` por phys (R14
  ignorado), timeout do receptor vs verificação de janela (dirigido),
  anchors + modelo exaustivo.
- `ipc-model`: `WindowRefused` + `Erred`-sender + I7 na exploração
  bounded; loom twin + prova kani do bound de janela.
- Gates: r01a-host `--lib`, `check-abi-freeze.sh`,
  `cargo check -p veridian-kernel --target x86_64-unknown-none`,
  `ipc-model` (std + loom + kani). Sidecar
  `kernel/logs/solo-integration/ipc-fase1.cmd.txt`, lane doc
  `docs/tracku/IPC_FASE1.md`, PR contra `wave1/integration`.
