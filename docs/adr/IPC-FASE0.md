# IPC-FASE0: Modelo formal do ciclo de vida de uma espera IPC + harness de interleavings dirigidos

- **Data:** 2026-09-29
- **Estado:** RATIFICADO — primeira fase do programa de evolução IPC
  (Fases 0–6). Nenhum wire-surface muda; a fase fixa o modelo formal que
  cada fase seguinte é obrigada a actualizar antes de mexer na ABI.
- **Âmbito:** `kernel/tests/ipc-model/` (crate novo — o modelo
  executável + explorador exaustivo + pernas loom/kani),
  `kernel/tests/r01a-host/src/r_ipc_fase0.rs` (pins dirigidos sobre o
  código real), `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (secção
  normativa nova, sem mudança de wire), `docs/tracku/IPC_FASE0.md`,
  `TRACK-U-NATIVE-USERLAND.md`, sidecar
  `kernel/logs/solo-integration/ipc-fase0.cmd.txt`.

## Problema

O subsistema IPC acumulou ~40 fases de disciplina de concorrência
(index+generation nos TCBs, `BlockedOn(id, generation)` em
`blocked_on`, `ipc_block_seq` por instância de espera, commit
transaccional de caps sob `CAP_SPACE -> THREADS[peer]`, erros
tipados TIMEOUT/OBJECT_DESTROYED/CANCELLED/COPYOUT). Essa máquina de
estados está dispersa por `endpoint.rs`, `notification.rs`,
`scheduler.rs` e `cap/space.rs` — existe no código, mas não existe um
artefacto único que a *nomeie* e a *verifique* contra interleavings.

As Fases 1–6 vão tocar a superfície (janela de recv, portas
não-bloqueantes, reply simétrico, notifications bound, deadline
absoluto, PI). Antes disso precisamos de: (a) um modelo reduzido e
executável do ciclo de vida de uma espera, (b) verificação mecânica
dos invariantes existentes em *todos* os interleavings alcançáveis da
configuração reduzida, (c) um harness que reproduza os mesmos
interleavings sobre o código real, e (d) a regra de que cada fase
actualiza o modelo.

## Decisão

1. **Modelo executável canónico** — `kernel/tests/ipc-model/` é o
   "TLA+ ou equivalente" do programa: um sistema de transições
   determinístico em Rust puro, reduzido a 3 slots de TCB (com
   reciclagem de slot = generation bump), 2 endpoints e 1
   notification. O estado de cada instância de espera é o enum
   normativo:

   `Queued -> Popped -> Validated -> Deposited -> Pending -> Delivered`
   com saídas terminais `Cancelled | Destroyed | TimedOut`.

   Cada acção modela exactamente um hold de lock da produção
   (enqueue/pop/revalidate/deposit/commit/unblock/consume/timer-mark/
   suspend-mark/drain/recycle/purge-deferida), incluindo a ordem de
   locks `CAP_SPACE -> THREADS[i]` — uma janela de commit aberta só
   admite a continuação do próprio titular, como no kernel.

2. **Explorador exaustivo** — `explore()` percorre o grafo de
   transições por BFS com deduplicação, limitado por cota de waits e
   profundidade; as 6 invariantes correm em cada estado visitado e um
   estado violador devolve o contra-exemplo completo.

3. **Harness dirigido sobre código real** — `r_ipc_fase0.rs` corre os
   mesmos interleavings contra `kernel/src/ipc/endpoint.rs` +
   `notification.rs` montados por path no harness host, sobre a facade
   `TestTcb`/`THREADS` e o `ipc_deposit_and_commit` de produção:
   timeout-vs-commit, suspend-vs-delivery (ambas as ordens),
   destroy-vs-pop, recycle-vs-commit, cancel-vs-reblock,
   destroy-drain-exactly-once, signal-vs-wait, copyout-after-commit.

4. **Loom** — só sobre uma versão reduzida std das filas/commit
   (`#[cfg(loom)]` no crate do modelo): o kernel é `no_std` e as suas
   listas intrusivas não são tipos loom, por isso a perna loom explora
   o *modelo* com primitivas reais de concorrência.

5. **Kani** — provas `#[cfg(kani)]` sobre bounds e geração no crate do
   modelo (índices de slot, contadores de sequência, igualdade
   index+generation, bound de fila ≤ nº de threads).

6. **Regra de manutenção** — cada fase seguinte actualiza este modelo
   no mesmo commit que a sua mudança de wire: novos estados/erros
   entram no enum, novos interleavings entram no harness, e a exploração
   tem de voltar a fechar sem violações.

## Alternativas rejeitadas

- **TLA+/PlusCal literal** — a gate do repo corre `cargo test`; TLC não
  existe na toolchain nem no blueprint. Uma especificação que ninguém
  executa diverge do código na primeira fase. A gramática de estados/
  acções do ADR mantém a porta aberta a um port TLA+ posterior.
- **Modelar a configuração completa** (8+ TCB slots, N endpoints,
  per-core queues) — explosão de estados sem cobrir classes de corrida
  novas: 2–3 threads, 1–2 endpoints e 1 notification já exibem todos os
  pontos de injecção das invariantes.
- **Loom directamente sobre a produção** — impossível: o kernel é
  `no_std`, usa listas intrusivas dentro dos TCBs e locks próprios;
  nada disso é um tipo loom-instrumentável.
- **Kani sobre o r01a-host** — o crate host monta milhares de linhas de
  kernel por path, fora do alcance prático do verificador; as provas
  miram apenas o crate do modelo (puro, sem deps).
- **Decompor já o lock `CAP_SPACE`** — decisão consciente adiada: só se
  decompõe depois de existir uma ordem de locks formal verificada pelo
  modelo desta fase. Registado aqui para não ser re-debatido.
- **Confiar só em testes dirigidos** — cobrem os interleavings que o
  autor lembra; a exploração exaustiva cobre os que ele esqueceu. As
  duas pernas são obrigatórias, não alternativas.

## Alterações à ABI

**Nenhuma.** Nenhum número de syscall, registo, código de erro,
estrutura ou semântica de porta muda. O contrato
(`R0_E1_RING3_ABI_CONTRACT.md`) ganha uma secção normativa que *nomeia*
o modelo de estados de espera e as 6 invariantes — documenta
comportamento já garantido; não amplia nem restringe a superfície.
`bash tools/check-abi-freeze.sh` PASS, manifesto byte-idêntico.

## Novos estados / novos erros

**Nenhum.** `TimedOut`, `Destroyed`, `Cancelled` e a perda de mensagem
com caps retidos já existem como `SYS_ERR_IPC_TIMEOUT`,
`SYS_ERR_OBJECT_DESTROYED`, `SYS_ERR_IPC_CANCELLED` e
`SYS_ERR_IPC_COPYOUT` (tabela §2 do contrato). `Queued`, `Popped`,
`Validated`, `Deposited`, `Pending`, `Delivered` nomeiam pontos da
máquina interna que antes só existiam implicitamente.

## Invariantes verificadas (as 6 do programa)

| # | Invariante | Mecanismo de produção que o modelo reproduz |
|---|---|---|
| I1 | nenhum depósito de capability sem mensagem committed correspondente | deposit corre só dentro do hold `CAP_SPACE -> THREADS[peer]`, após revalidação e antes do commit |
| I2 | nenhum TCB reciclado recebe entrega antiga | `PoppedPeer{idx,generation}` capturado no pop e revalidado no commit |
| I3 | nenhum waiter em duas filas | um único par `prev/next_blocked` + binding único `blocked_on` |
| I4 | um cancelamento nunca afecta uma instância de espera posterior | `ipc_block_seq` incrementado por bind; purgas deferidas chaveiam `(blocked_on, seq)` |
| I5 | a destruição acorda cada waiter exactamente uma vez | drain pop+wake por nó; nó desligado não é re-alcançável |
| I6 | timeout nunca deixa capabilities depositadas sem contrato | `!ipc_timed_out` é revalidado no commit; o consume de timeout limpa pending/reply/erro |

A invariante nova da Fase 1 — *"falha de janela não altera a fila do
receptor nem o CSpace do receptor"* — fica nomeada aqui como adição
pendente; não faz parte desta fase.

A Fase 3 (ADR-IPC-FASE3) estendeu o ciclo de espera modelado aqui com
a classe de acordar `ipc_reply_lost`: um cliente em espera de reply
cujo servidor morre, é suspenso, ou teve o emparelhamento rasgado
antes do commit resolve com erro tipado (`SYS_ERR_IPC_REPLY_LOST`)
em vez de esperar para sempre. No modelo executável é a flag
`flag_reply_lost` (carimbo de seq como os irmãos), o evento
`Event::ReplyLost`, e a varredura `lose_reply_waiters` — a forma do
`wake_reply_waiters_of` de produção — dentro de `Suspend`/`Recycle` e
no braço `!ok` de `ReplyDeliver` (o descarte de emparelhamento
rasgado). A ordem de consume mantém-se timeout → destroyed →
cancelled → reply_lost → pending → pending_err.

## Evidence shape

Host-model apenas; nenhum bit de produção muda. Gates:
`cargo test` do r01a-host (modelo exaustivo + dirigidos + anchors),
`RUSTFLAGS=--cfg loom cargo test` no crate do modelo (perna loom),
`cargo kani` no crate do modelo (perna de bounds/geração),
`bash tools/check-abi-freeze.sh`, e
`cargo check -p veridian-kernel --target x86_64-unknown-none`.
