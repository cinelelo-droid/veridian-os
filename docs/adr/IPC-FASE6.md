# IPC-FASE6: honestidade de herança de prioridade — `pi-inheritance-order` é best-effort; registo da decisão CAP_SPACE

- **Data:** 2026-10-01
- **Estado:** RATIFICADO — sétima fase do programa de evolução IPC.
- **Âmbito:** `docs/adr/IPC-FASE6.md`, contrato
  `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (lista de features gated +
  nova secção de dispositions Fase 6), comentários de
  `kernel/src/ipc/endpoint.rs` e `kernel/src/arch/x86_64/syscall.rs`
  (qualificação best-effort do scan ordenado — apenas docstrings),
  `kernel/tests/ipc-model/src/lib.rs` + `model.rs` (nota de
  pressupostos do modelo), `kernel/tests/r01a-host/src/r_ipc_fase6.rs`
  (pins host), `docs/tracku/IPC_FASE6.md`, TRACK-U, sidecar.
- **Classe:** fase de documentação — zero mudança de fio, zero mudança
  de semântica. Nenhuma row syscall, nenhum erro, nenhum bit, nenhuma
  feature nova: a fase alinha texto com a mecânica já cometida.
  Edições em `kernel/src` limitam-se a comentários (o claim passa a
  corresponder ao texto do código).

## Problema

Duas lacunas de honestidade na superfície documental do IPC:

1. **A ordenação por prioridade é observável mas o contrato cala-a.**
   O desenho C2 (`docs/ring0/C2_PRIORITY_INHERITANCE_DESIGN.md`, D5 —
   RATIFIED-AMENDED 2026-09-07) fixou que a *escolha de entrega* sob
   `pi-inheritance-order` selecciona por `effective_priority`
   (maior primeiro, FIFO entre iguais) — uma mudança observável da
   ordem IPC, ratificada exactamente por ser observável. Todavia o
   contrato lista apenas `pi-inheritance` e marca-o "invisible to the
   syscall contract", e nunca nomeia `pi-inheritance-order`: um leitor
   da tabela de features concluiria que PI não toca a superfície, e
   poderia inferir garantias de escalonamento (entrega ordenada por
   prioridade, herança de prioridade) que a mecânica NÃO oferece —
   o scan é best-effort e as `effective_priority` comparadas são
   recomputadas por evento com staleness limitado.

2. **A serialização `CAP_SPACE` do IPC-com-caps em SMP não está
   registada como decisão.** `CAP_SPACE` é UM `spin::Mutex` global
   (`cap/space.rs:872`); cada porta IPC corre consulta→pop→depósito→
   commit sob esse hold (SYS_SEND toma-o duas vezes: o peek-consult-pop
   e depois o hold combinado `CAP_SPACE -> THREADS[receiver]` de
   depósito-commit). Em SMP, todo IPC-com-caps de todos os cores
   serializa nesse mutex — factível hoje, e nunca escrito como escolha
   consciente com o seu gate de revisita.

## Decisão

### Decisão A — `pi-inheritance-order` é best-effort; nenhuma garantia hard-RT existe

1. **O que uma entrega ordenada garante:** quando o scan TEM sucesso,
   o waiter entregue é o de maior `effective_priority` vivo observado
   — FIFO entre iguais, fila continua FIFO-linkada (D5).
2. **O que NÃO garante — as três falhas de garantia, cada uma com a
   sua evidência:**
   a. **O(n) por scan, aborto total sob contenção.** O scan é uma
      caminhada `try_lock` por nó sobre a lista FIFO
      (`for _ in 0..MAX_THREADS` em `select_max_effective`,
      `endpoint.rs`): UM único `try_lock` falhado — mesmo num nó que
      seria descartado por `dying`/binding estrangeiro — aborta a
      selecção INTEIRA (`try_lock()?` → `None`), não apenas esse
      candidato. O pop devolve `None`: o caller enfileira-se
      (Blocked) ou toma `WouldBlock` (NB doors); o fastpath devolve 0
      → slowpath (o mesmo try-scan sob `CAP_SPACE`, que ainda pode
      falhar). Nunca há degradação silenciosa para FIFO — só não há
      entrega nessa tentativa. O waiter efectivamente entregue a
      seguir pode não ser "o de maior prioridade no instante em que a
      operação iniciou": a fila e as prioridades re-observadas mudam
      entre tentativas.
      **Um scan abortado é indistinguível de fila vazia em TODA
      consulta** -- o `None` propaga-se para o braço de fila-vazia:
      o `send()`/`receive()` bloqueante parqueia o caller, as portas
      NB tomam `WouldBlock`, a leg-1 do fastpath devolve 0 ao
      slowpath, e a leg encadeada do REPLY_RECV PARQUEIA o servidor
      (`BlockedOnReceive` + `push_recv` + return 1) -- ali não há
      fallback nenhum. A consequência do lado do par, registada por
      inteiro: peers vivos já enfileirados ficam stranded enquanto o
      caller parqueia -- `push_send`/`push_recv` só enfileiram e
      nenhum drena a fila oposta, logo um endpoint pode conter
      waiters VIVOS nas duas filas ao mesmo tempo, um estado que o
      caminho FIFO não produz. Nada re-dispara o rendezvous stranded:
      o desbloqueio só vem de uma NOVA chegada ao endpoint (uma
      consulta nova que ganhe o scan) ou do prazo R15 do próprio
      waiter estacionado a disparar (`take_ipc_timeout` retira-o).
   b. **As prioridades comparadas são de instantes diferentes e com
      staleness limitado.** `effective_priority` é lida por-nó sob o
      lock desse nó — cada leitura num instante distinto do scan; e o
      valor só recomputa nos eventos do conjunto fechado D4
      (push/pop/placement/migração/lifecycle), com staleness limitado
      por construção (D8). A aresta de doação do fastpath é ela
      própria try_lock-deferida ("a contended head defers to the next
      donation event"). Um scan que tem sucesso pode ordenar sobre
      valores já obsoletos — a ordenação é sobre o observado, não
      sobre um snapshot consistente.
   c. **D6 — prioridade doada não é autoridade de tempo de CPU.** A
      doação transfere APENAS prioridade: `SchedContext` permanece a
      única autoridade de budget — um servidor doado mas com budget
      esgotado não corre, ponto (RATIFICAÇÃO D6: "best-effort within
      the server's envelope"). "Entregue ao de maior prioridade"
      nunca promete "executa mais cedo".
3. **As duas features são não-default.** `pi-inheritance-order`
   implica `pi-inheritance` (`kernel/Cargo.toml`); o perfil default
   não carrega código PI — o enablement é um passo ratificado à parte
   do arquitecto (THREAT_MODEL §"C2 priority inheritance
   enablement"). Sem a feature, o contrato é verbatim: pop = cabeça
   FIFO.
4. **Zero garantia hard-RT em lado nenhum.** A auditoria do contrato
   (sweep §"Sweep" abaixo) não encontrou nenhuma frase prometendo
   bound temporal, latência, ordem garantida ou ausência de inversão —
   e esta fase NÃO cria nenhuma: um deadline R15 limita a ESPERA,
   nunca a ordem de acordar ou o tempo de serviço. Onde a língua
   antiga deixava implicar mais do que a mecânica ("invisible to the
   syscall contract" sobre uma feature que muda a ordem observável;
   "head receiver" sob uma selecção que pode escolher um waiter
   mid-queue), o contrato é corrigido nesta fase.

### Decisão B — a decisão de NÃO decompor `CAP_SPACE` fica registada

1. **O custo aceite.** `CAP_SPACE` = um `spin::Mutex<CapabilitySpace>`
   global; todas as operações de capabilities (lookup, mint, copy,
   deposit de IPC, destroy-drain) e todos os pops de fila IPC correm
   sob ele. Em SMP, cada IPC-com-caps em qualquer core serializa
   neste único mutex — incluindo o hold combinado
   `CAP_SPACE -> THREADS[peer]` da janela de commit.
2. **Por que é aceitável hoje:** a topologia de scheduling é
   `CORE_QUEUE_COUNT = 4` (`sched/placement.rs`) — a contenção real é
   limitada a 4 competidores, e o hold é curto por construção (scans
   limitados a `MAX_THREADS`, sem trabalho não-limitado dentro dele).
3. **O gate de revisita, explicitado:** a decomposição (locks
   per-CNode, per-endpoint, ou read-side) muda a topologia de lock
   que o modelo da Fase 0 reproduz verbatim — `CAP_SPACE -> THREADS[i]`
   é a ordem modelada, com cada acção a nomear os locks que o hold
   toma e interposição só por lock-sets disjuntos. Qualquer esquema
   mais fino só se implementa DEPOIS de o modelo verificar uma ordem
   de lock formal para ele — a regra Fase-0 (o modelo acompanha a
   superfície) aplica-se à topologia de locks, não só a estados.
4. **Scheduling contexts estilo MCS** (a autoridade de CPU-time como
   objecto separado, além do `SchedContext` por-TCB de `sched/sc.rs`)
   — se alguma vez forem desejados, são um **ADR separado**, ainda não
   escrito; esta fase limita-se a nomear a fronteira.

### Decisão C — nota do modelo (selecção não-modelada; aresta de aborto nomeada)

O modelo executável (`kernel/tests/ipc-model/`) não ganha estados,
acções ou invariantes. O consult de pop modela a escolha como
**"o primeiro waiter vivo"** — o representante canónico de "um waiter
entregável": sob `pi-inheritance-order` a produção pode entregar
qualquer waiter vivo (por `effective_priority`), mas as invariantes
I1..I11 quantificam sobre o ciclo de vida da wait (binding, geração,
flags por-instância, deposit-commit, purga), nunca sobre o índice
escolhido — para o ÍNDICE de selecção a entrega ordenada não
introduz nenhuma transição que o modelo já não enumere. A mecânica
try_lock-abort é uma aresta separada: uma consulta abortada parqueia
o caller enquanto peers vivos ficam enfileirados na fila oposta --
park-despite-live-peer, um estado de produção que `Model::step`
nunca enumera (os braços de bind só disparam quando `first_live_*`
devolve `None`) -- fica registada como aresta não-modelada na nota
`## Selection order` de `model.rs`. Prioridade e ordem de selecção
ficam deliberadamente NÃO-modeladas; o pressuposto passa a estar
escrito no mapa de fidelidade de `lib.rs` -- a linha dedicada
`ordered delivery under pi-inheritance-order (Fase 6) | unmodelled`
mais a nota em prosa por baixo da tabela -- e no header de
`model.rs`.

## Sweep de claims (auditoria — cada edição cita a evidência)

| Claim encontrada | Local | Veredicto | Edição |
|---|---|---|---|
| "`pi-inheritance` (scheduling donation, invisible to the syscall contract)" — e `pi-inheritance-order` ausente | contrato, lista de features gated (~linha 653) | STALE: a feature de ordem muda a ordem observável (D5 ratificou-a exactamente por observável) | entrada repartida: `pi-inheritance` invisível mantém-se (doação é interna); `pi-inheritance-order` nomeada como observável-best-effort |
| "a head receiver whose window cannot hold..." + "never receiver-skipping" (dispositions Fase 1, linha ~908-911; "head receiver" nas rows 108/141/173 e dispositions Fase 2 ~966-979) | contrato | STALE sob a feature: o candidato consultado é o pick ordenado, não a cabeça FIFO; a entrega pode desligar um receiver mid-queue (os anteriores ficam enfileirados — o "never receiver-skipping" do Fase-1 mantém-se: o veto nunca desce a fila à procura de fit) | secção Fase-6 re-define "head" = candidato de selecção (cabeça FIFO no default; pick ordenado sob a feature) — texto gravado, rows preservadas |
| "return the LIVE (non-dying) waiter with the highest `effective_priority`" / "picks the highest-effective live waiter (FIFO tie-break)" | `endpoint.rs` (doc de `select_max_effective`, comentários de `pop_send`/`pop_recv`), `syscall.rs` (2 comentários C2-D5) | INCOMPLETO: verdade quando o scan sucede; omite o aborto total sob contenção e a natureza O(n) | comentários qualificados: scan O(n) try_lock; contenção em qualquer nó falha a selecção/o pop — nunca degrade silencioso para FIFO (IPC-FASE6) |
| "the first deliverable receiver/sender" (docstrings de `peek_recv_candidate`/`peek_send_candidate`) | `endpoint.rs` | INCOMPLETO (omitido no sweep original; apontado na rev e corrigido na corr): sob `pi-inheritance-order` os peeks correm o mesmo scan ordenado abortável e devolvem `None` com candidatos vivos -- o veto de janela salta essa tentativa (o recheck `WindowRefused` no commit cobre a regra) | docstrings qualificados com a aresta abortável |
| promises de bound temporal/latência/ordem garantida/real-time | contrato inteiro | AUSENTES — a auditoria não encontrou nenhuma (a única menção a latência é a recusa explícita de bound em `SYS_VCPU_KICK`, P36-R2) | nenhuma — registo da auditoria |
| THREAT_MODEL / KERNEL_INVARIANTS / ROADMAP | `docs/ring0/` | já honestos: "PI paths = compile+review apenas", enablement não-default, "delivery selects ... (FIFO tie-break)" | nenhuma |
| header `lib.rs` do modelo: "IPC Fase 0 + 1 + 2 + 3 + 5" omite a Fase 4 (cuja superfície — `bound_notif`, `BindNotif` — o modelo já carrega) | `kernel/tests/ipc-model/src/lib.rs` | STALE | header lista Fase 0..6; mapa de fidelidade ganha a linha Fase 6 |

## Consequências

- A superfície do IPC fica sem overclaim: a ordenação por prioridade é
  documentada como o que é — um hint de escalonamento best-effort com
  custo O(n) por tentativa, que falha fechada (sem entrega) sob
  contenção, e cujos valores comparados podem estar stale dentro do
  bound D4/D8.
- `CAP_SPACE` monolítico deixa de ser um facto implícito e passa a
  ser uma decisão registada com gate de revisita (modelo verifica a
  ordem formal ANTES de qualquer decomposição) — a fronteira MCS
  nomeada fica para um ADR futuro.
- Zero bytes de semântica: nenhum teste de comportamento muda; os
  pins novos são de conteúdo documental + âncoras de comentário.
- O modelo continua a cobrir a verdade: as invariantes não dependem
  do índice seleccionado — registado nos pressupostos.
