# ADR-0007: Janela de switch-out vs. TCB_DELETE (AUD-055)

- **Data:** 2026-09-06
- **Estado:** aceite para Phase 8.3 (A1); invariantes do scheduler
- **Âmbito:** `kernel/src/sched/tcb.rs`, `kernel/src/sched/scheduler.rs`, `kernel/src/sched/mod.rs`, `kernel/logs/solo-integration/a1-aud055-switchout-window.cmd.txt`

## Contexto

AUD-055: em `reschedule_current_inner` (e nos restantes sítios de publicação de
estado do thread corrente — `block_current`, `fastpath_switch`, o braço
`Running` de `suspend_thread`), o thread ANTIGO publica o seu novo estado
(`Ready`/bloqueado) e é enfileirado ANTES de `switch_to` gravar o contexto de
registos no slot (`execute_switch`). Um `TCB_DELETE` com capability, corrido
noutra CPU dentro dessa janela, observava um thread `Ready`/bloqueado
deletável, libertava o slot, e a gravação diferida escrevia em memória morta
(use-after-free do `switch_ctx`). O lado NOVO já estava protegido (`Running`
publicado sob lock em `do_switch_inner`).

## Decisão

1. **Flag com dono de CPU.** `Tcb::switch_out_pending: Option<u8>` —
   `Some(cpu)` enquanto a gravação de registos do thread ainda está diferida
   para o `switch_to` dessa cpu.
2. **Ponto único de marcação.** A flag é posta em `do_switch_inner` (o choke
   point de TODAS as trocas com gravação diferida), sob as duas locks de
   `THREADS` e a `CORE_QUEUES` do chamador — a mesma secção crítica que move
   `q.current`, pelo que um `delete_thread` (que adquire `CORE_QUEUES` antes
   de `THREADS`) nunca observa `q.current` movido sem a flag posta.
3. **Limpeza só pelo dono.** A limpeza acontece em `clear_last_switched_out`
   (pós-`switch_to` — a gravação já completou) e no re-pick `old == new`
   (nenhuma troca acontece), e SÓ quando a flag pertence à cpu que limpa. Uma
   limpeza obsoleta de outra cpu (raça de migração: o thread já pode estar em
   switch-out na cpu de destino) encontra `Some(dst)` ≠ `Some(src)` e não
   limpa — a janela nunca reabre.
4. **`delete_thread` fail-closed duplo.** Preflight (sem marca `dying`): recusa
   `switch_out_pending`. Gate autoritário no ciclo, sob as duas locks: recusa
   `switch_out_pending.is_some() || q.current == Some(thread_idx)`. O teste
   `q.current` cobre o intervalo publicação-de-estado→`do_switch_inner` em que
   a flag ainda não existe.
5. **Recusa sem efeitos.** Uma recusa desfaz a marca `dying` (T2) antes de
   devolver o erro: um delete recusado deixa o thread vivo e funcional. Isto
   corrige também o veneno pré-existente da recusa `Running`, que deixava a
   marca `dying` permanente num thread que continuava a executar.
6. **Reaper tolera recusas transitórias.** O sweep do A3 re-avalia
   `PENDING_EXIT_VSPACES` em cada `clear_last_switched_out`; um
   `SYS_PROCESS_EXIT` ainda em switch-out é simplesmente re-tentado no sweep
   seguinte (a flag do thread que sai é limpa no início da MESMA função, antes
   do sweep, pelo que o caminho normal nunca recusa).

## Alternativas rejeitadas

- **Adiar o enqueue `Ready` até após a gravação:** o enqueue acontece sob
  `CORE_QUEUES` no caminho do reschedule; a gravação acontece sem lock de fila.
  Adiar exigiria re-tomar a lock de fila pós-troca, quebrando a disciplina de
  locks estabelecida.
- **Flag booleana sem dono:** uma limpeza obsoleta da cpu de origem (migração)
  podia apagar uma flag que a cpu de destino acabara de pôr para o SEU
  switch-out pendente, reabrindo a janela no destino.

## Consequências

- `TCB_DELETE` que corra com a janela aberta devolve erro tipado em vez de
  corromper; o chamador userland pode repetir (o contrato do erro `u64::MAX`
  é inalterado).
- A janela de indeletabilidade é limitada por um `switch_to` (a limpeza corre
  na primeira acção do thread entrante).
- Evidência de regressão determinística: self-test bringup
  `[A055] delete switch-out refusal: PASS refused unpoisoned cleaned`
  (recusa com flag, sobrevivência sem veneno `dying`, limpeza pós-flag, recusa
  do thread corrente `q.current` com desfazer da marca, slot libertado).
- Não há seam host para o scheduler (a suite r01a usa facades); a evidência de
  runtime é o boot bringup-self-tests + default, ambos TCG.
