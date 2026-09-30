# IPC-FASE2: variantes não-bloqueantes `SYS_NBSEND` / `SYS_NBRECV`

- **Data:** 2026-09-30
- **Estado:** RATIFICADO — terceira fase do programa de evolução IPC.
- **Âmbito:** `shared/src/syscall_abi.rs` (rows 89/90 + erro
  `MAX-25`), `kernel/src/syscall/abi.rs` (twin),
  `kernel/src/ipc/endpoint.rs` (`send_nb`/`receive_nb` + variantes
  `WouldBlock`), `kernel/src/cap/space.rs` (checked-pops NB),
  `kernel/src/syscall/mod.rs` (dois arms novos),
  `kernel/tests/ipc-model/` (`NbAttempt`/`NbWouldBlock` + invariante
  I8), `kernel/tests/r01a-host/src/r_ipc_fase2.rs`, contrato
  `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`.
- **Row 88:** estava reservada pela census do orquestrador para a lane
  `exp-irq` (`SYS_IRQ_CONTROL`, declarada no seu branch como `87`
  sobre a base antiga — re-aimed a 88 no merge). No merged tip está
  **armada** por `SYS_IRQ_CONTROL` (A-EXP-IRQ-1); `PARKED_ROWS`
  removida no corr — a convenção do ipc-fase1 (row 85 parqueada,
  removida no merge).

## Problema

Dois defeitos estruturais na porta IPC actual (nenhum é bug de
implementação — a ausência é decisão de ABI da Fase 0, medida):

1. **`R15 = 0` significa infinito — não há poll.** `SYS_SEND`,
   `SYS_RECV`, `SYS_CALL` e `SYS_REPLY_RECV` interpretam `R15` como
   prazo: `0` = sem deadline (bloqueio eterno), `≠0` = deadline. Não
   existe forma de um caller *sondar* o endpoint — entregar se houver
   peer pronto e falhar imediatamente caso contrário — sem se comprometer
   a bloquear. O padrão "timeout zero" não existe: `R15 = 0` é o
   contrário de poll.

2. **Um servidor não pode enviar a um cliente não confiável sem risco
   de bloquear.** `SYS_SEND` a um endpoint sem receptor estaciona o
   *servidor* na `send_q` — preso até um cliente chegar (ou o deadline
   arbitrário expirar). Um servidor que queira notificar clientes que
   podem já ter morrido, ou fazer *best-effort* delivery sem renunciar
   o seu loop de serviço, não tem porta — `SYS_SEND` é sempre
   compromisso de bloqueio. Idem na direcção inversa: um caller que
   queira recolher apenas mensagens já pendentes tem de armar um
   deadline — e um timeout dispara toda a máquina de
   flag/purge/consume quando a sondagem bastava.

## Decisão

1. **`SYS_NBSEND` (row 89) / `SYS_NBRECV` (row 90)** — variantes
   não-bloqueantes de `SYS_SEND`/`SYS_RECV`. Mapa de registos
   **idêntico** ao das portas bloqueantes (`SYS_NBSEND`:
   `RDI=ep_cptr`, `RSI=word0`, `RDX=label`, `R10=extra_count`,
   `R8=extra_ptr`, `R9=num_caps`, `R12=caps_ptr`; `SYS_NBRECV`:
   `RDI=ep_cptr`, `R14=out_ptr`). `R15` é **não utilizado** — nenhum
   valor mágico: a própria row é o "timeout zero". A flag
   `r01b ARM_LABEL` especial (`SYS_SEND` acende label faltoso quando o
   runtime-ipc o pede) fica **só em `SYS_SEND`** — é um trap do harness
   de teste ligado ao contrato da porta bloqueante, não semântica de
   envelope; `SYS_NBSEND` não a transporta.

2. **Semântica: entregar ou recusar — nunca estacionar.** Os novos
   métodos `Endpoint::send_nb`/`receive_nb` reproduzem o rendezvous
   consult-pop das portas bloqueantes (o mesmo splice de dead-links,
   a mesma captura `(idx, generation)`), mas no braço sem-peer
   **não escrevem no TCB nem encadeiam nó** — devolvem
   `WouldBlock`. O caller nunca entra em `BlockedOnSend`/
   `BlockedOnReceive`, nunca arma `ipc_deadline`, nunca ganha
   `blocked_on`/`ipc_block_seq`.

3. **A consulta de janela corre inalterada.** `SYS_NBSEND` corre o
   mesmo `peek_recv_candidate → ipc_recv_window_fits` sob o mesmo
   hold `CAP_SPACE`: um receptor head cuja janela não comporta as caps
   devolve `SYS_ERR_IPC_NO_RECV_SLOTS` ao sender NB exactamente como
   ao sender bloqueante (regras 1/2/5 da decisão A aplicam-se a ambas
   as portas de envio — o veto é sobre a *entrega*, não sobre a porta).
   `SYS_NBRECV` corre a mesma varredura de refused-senders
   (`ipc_skip_refused_senders`) antes de sondar a fila: senders
   recusados acordam com `pending_send_error`, e só depois a fila é
   consultada — uma cabeça recusável nunca é o resultado do poll.

4. **Erro novo: `SYS_ERR_IPC_WOULD_BLOCK` (`u64::MAX - 25` —
   renumerado no corr-ipc-fase2 de `MAX-21`: a banda fundida
   `SYS_ERR_IRQ_*` ocupa `MAX-21..=24`, F-IPC2-REV-1).**
   Distinto de `SYS_ERR_IPC_TIMEOUT`: TIMEOUT testemunha um wait que
   *foi* armado e expirou (a máquina de flag/purge correu);
   WOULD_BLOCK testemunha uma sondagem que *nunca* se comprometeu —
   nenhum wait record, nenhum deadline, nenhuma fila. Um caller que
   observa WOULD_BLOCK tem garantia estrutural de que o seu TCB não
   foi tocado além da frame de retorno. Entra na tabela §2 do
   contrato e torna-se o novo `LAPSE_BAND_FLOOR` (a banda de recusas
   tipadas desce um degrau).

5. **Leg reply — confirmado e fixado (não alterado).** A perna de
   reply do `SYS_REPLY_RECV` **nunca bloqueia o servidor**: depois de
   `reply_owed.take()`, a revalidação
   `BlockedOnReceive && reply_thread == Some(server)` corre e, em
   falha, o binding é descartado e o arm devolve `u64::MAX`
   imediatamente — sem `block_current`, sem push em fila nenhuma. Um
   reply para um cliente **morto** (geração/TCB inválida ou slot
   reciclado) ou **suspenso** (`Suspended`, não `BlockedOnReceive`)
   cai no mesmo caminho de descarte — o servidor fica intacto e
   prossegue para a perna de recepção. Esta semântica já é a
   produção; a fase fixa-a como contrato e pin de teste, não a altera.
   (`SYS_REPLY_RECV` com reply recusado por janela do cliente mantém
   a regra 6 da decisão A: `NO_RECV_SLOTS` + `reply_owed` restaurado.)

6. **Ordem nos testes / modelo.** `Action::NbAttempt` entra no modelo
   com `Event::NbWouldBlock`: um NbAttempt que não encontra peer
   termina `Erred` sem `Bind` — nenhum `Wait`, nenhum `linked`,
   `bound_wait`/`run` do caller intactos (invariante nova **I8**: uma
   entrada não-bloqueante nunca deixa o seu caller bloqueado ou
   enfileirado). Loom ganha o leg `nb_deliver`/`nb_recv_or_refuse`
   espelhando a consulta sob o hold da fila.

## Alternativas rejeitadas

- **Timeout mágico em `R15` (ex.: `R15 = u64::MAX` = poll).** É o
  defeito que a fase existe para corrigir — um valor mágico num
  registo de propósito-deadline para significar "não esperar" colide
  com o `0` = infinito actual e esconde a semântica num número. A row
  dedicada é a forma sem mágica (e ainda liberta `R15` — nenhum
  arm-leitura o consome).
- **`SYS_SEND` com `R15 = 1` como "quase-poll".** Um deadline
  imediato ainda arma o wait record, entra na fila, e depende do
  timer drain para resolver — o caller observa TIMEOUT depois de ter
  sido queue-visible, não WOULD_BLOCK por nunca ter entrado. Não é
  sondagem.
- **Reply-para-morto bloquear até novo `REPLY_RECV`.** A decisão do
  descarte silencioso já é a produção e é a pedida no enunciado —
  "um reply para um cliente morto ou suspenso é descartado sem
  afectar o servidor". Re-queue do servidor reabriria o bloqueio que
  a Fase 0 removeu.
- **NB com estacionamento parcial (enqueue + cancel imediato).**
  Reintroduz uma janela onde o caller está na fila — viola a garantia
  estrutural do WOULD_BLOCK (TCB não tocado) e corre a máquina de
  cancel por nada.
- **Consultar a janela fora do hold.** O mesmo TOCTOU que a regra 1
  da Fase 1 fechou — os checked-ops NB correm no mesmo `CAP_SPACE`.

## Alterações à ABI

| Item | Mudança |
|---|---|
| `SYS_NBSEND` | **row 89** — `RDI=ep_cptr` (Endpoint+WRITE), `RSI=word0`, `RDX=label`, `R10=extra_count`, `R8=extra_ptr` (deprecated-com-buffer), `R9=num_caps`, `R12=caps_ptr` (deprecated-com-buffer) → `0` / `SYS_ERR_IPC_WOULD_BLOCK` / `SYS_ERR_IPC_NO_RECV_SLOTS` / `MAX` |
| `SYS_NBRECV` | **row 90** — `RDI=ep_cptr` (Endpoint+READ), `R14=out_ptr` (ignorado com buffer ligado — saída vai para `out_*`) → `word0` / `SYS_ERR_IPC_WOULD_BLOCK` / `SYS_ERR_IPC_COPYOUT` / `MAX` |
| `SYS_ERR_IPC_WOULD_BLOCK` | **`u64::MAX - 25`** — a sondagem não encontrou peer entregável; o caller nunca bloqueou nem enfileirou. `LAPSE_BAND_FLOOR` move para o novo piso |
| row 88 | **armada** — `SYS_IRQ_CONTROL` (A-EXP-IRQ-1) declarada = 88 no merged tip; `PARKED_ROWS` removida (F-IPC2-REV-2) |

## Novos estados / novos erros

- **Erro:** `SYS_ERR_IPC_WOULD_BLOCK` (`u64::MAX-25` — renumerado
  no corr de `MAX-21` que colidia com `SYS_ERR_IRQ_VECTOR`) — único
  código novo; entra na tabela §2 do contrato e no piso
  `LAPSE_BAND_FLOOR`.
- **Estado do modelo:** nenhum estado novo no ciclo de vida — a
  recusa de sondagem resolve o caller directamente a `Erred` **sem
  criar `Wait`** (o `NbWouldBlock` é um evento, não um estado de
  espera). A acção nova é `NbAttempt`, e o evento `NbWouldBlock` é a
  evidência de que a fila e o TCB não foram tocados.

## Invariantes verificadas

As 7 de pé (I1–I7, ADRs IPC-FASE0/IPC-FASE1) inalteradas **mais**:

| # | Invariante | Mecanismo que a fixa |
|---|---|---|
| I8 | uma entrada não-bloqueante nunca deixa o seu caller `Blocked`/enfileirado: `NbWouldBlock` ⇒ `bound_wait=None`, `run` não alterado, nenhum `Wait` do caller `linked` | `send_nb`/`receive_nb` no braço sem-peer devolvem `WouldBlock` antes de qualquer escrita no TCB ou push; o evento `NbWouldBlock` regista `t` e o check I8 exige caller intacto + fila sem nó seu |

E o pin da fase sobre a leg reply (semântica existente, agora
contratada): o reply nunca bloqueia — para alvo morto ou suspenso o
binding é descartado (`reply_owed.take()` + revalidação falhada →
`u64::MAX`) sem escrever no servidor além do retorno.

## Evidence shape

- `r_ipc_fase2.rs` (host, kernel real montado): `send_nb`/`receive_nb`
  em fila vazia → `WouldBlock` com TCB intacto (sem `ipc_message`,
  sem `state` IPC, sem nó); `send_nb`/`receive_nb` com peer pronto →
  entrega verbatim à porta bloqueante; `send_nb` contra receptor head
  sem janela → `WindowRefused`/`NO_RECV_SLOTS` sem tocar a fila (I7
  estendida à porta NB); `receive_nb` com varredura refused-sender →
  sender varrido acorda com `NO_RECV_SLOTS`, NBRECV devolve
  `WouldBlock` quando a fila esgota; reply-leg pins — reply para
  cliente morto/suspenso descartado sem bloquear o servidor
  (anchor + modelo); `PARKED_ROWS` removida (row 88 armada);
  anchors + bookkeeping.
- `ipc-model`: `NbAttempt`/`NbWouldBlock` + I8 na exploração bounded;
  interleavings dirigidos (NB vs veto, NB vs purge, NB vs suspend);
  loom twin com a sondagem sob o hold.
- Gates: r01a-host `--lib`, `check-abi-freeze.sh`,
  `cargo check -p veridian-kernel --target x86_64-unknown-none`,
  `ipc-model` (std + loom + kani). Sidecar
  `kernel/logs/solo-integration/ipc-fase2.cmd.txt`, lane doc
  `docs/tracku/IPC_FASE2.md`, PR contra `wave1/integration`.
