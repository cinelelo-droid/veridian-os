# IPC-FASE5: deadline absoluto — R15 como instante no relógio do scheduler (`sched_now_us`)

- **Data:** 2026-10-01
- **Estado:** RATIFICADO — sexta fase do programa de evolução IPC.
- **Âmbito:** `shared/src/syscall_abi.rs` (`TelemetryData.sched_now_us`
  adjoined + células R15 do `//!` re-escritas), `kernel/src/syscall/abi.rs`
  (twin), `kernel/src/syscall/mod.rs` (semântica dos ~11 pontos de arm —
  `arm_ipc_timeout_from_frame`), `kernel/src/syscall/telemetry.rs`
  (writer `publish_sched_now_us` + reader `sched_now_us`),
  `kernel/src/sched/scheduler.rs` (publish no único ponto de mutação de
  `local_ticks` + heartbeat de idle no BSP + conversão em
  `arm_ipc_timeout`), `kernel/src/sched/timer_rearm.rs` (fn pura
  `deadline_remaining`), `kernel/src/sched/tcb.rs` (renames de comentário),
  `libveridian/src/syscalls.rs` (`sched_now_us` + `ipc_deadline_after`),
  `userland_rt/src/lib.rs` + call sites com timeout não-zero (migração a
  instante), `kernel/tests/ipc-model/` (`Model.now` + `Action::Tick` +
  `Wait.deadline` + gate no `TimerFire` + invariante + twins loom/kani),
  `kernel/tests/r01a-host/src/r_ipc_fase5.rs` (pins host),
  contrato `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, emenda §13 de
  `docs/ring0/ABI-FREEZE-1.0.md`, manifest rebaked.
- **Classe:** redefinição semântica de campo existente — nenhuma row
  nova, nenhum erro novo, nenhum bit de flag: a forma do fio não muda
  (R15 continua um `u64` em µs), o DOMÍNIO do valor muda de
  "orçamento relativo" para "instante absoluto".

## Problema

A Fase 0 armou R15 como "deadline" mas implementou um **orçamento
relativo**: `arm_ipc_timeout(timeout_us)` calcula
`deadline = local_ticks + timeout_us` no instante do arm. O contrato
diz "deadline" e o fio carrega "tempo restante" — e cada ponto de arm
re-deriva o orçamento **do zero**:

1. **Skew de retry-loop.** `SYS_CALL` bloqueia até ~4 vezes com o
   mesmo R15 (send leg + reply wait): cada braço re-arma o budget
   inteiro — a Fase 0..4 come o skew leg-a-leg. Um caller que faz
   retry de um SEND após TIMEOUT re-deriva "mais 400 ms" a partir do
   retry, não da intenção original — laços acumulam skew ilimitado.
2. **Não há relógio observável.** Userland não pode ler NENHUM
   relógio monotónico do kernel — a n page expõe contadores
   (`cpu_ticks`, `context_switches`, …), não tempo; não existe syscall
   de leitura de clock; `TICKS` é o contador PIT poluído pelas IRQs
   oneshot do LAPIC no vector 32. Sem um `now` publicado, um deadline
   absoluto é indefinível: o caller não tem como escolher o instante.

O programa exige a preferência ("Preferência"): **deadline absoluto
num relógio monotónico definido**, com o ADR a fixar (a) a fonte do
relógio, (b) a unidade, (c) a semântica ABI — `0`=infinito
(inalterado), deadline-no-passado = expira IMEDIATAMENTE com
`SYS_ERR_IPC_TIMEOUT` (NÃO erro novo) — e (d) se as duas formas
coexistem ou o campo é redefinido. Fallback explícito do programa:
se absoluto for impraticável no plumbing actual, manter relativo e
renomear TUDO para `timeout_us` em código + contrato.

## Decisão

### Decisão A — o relógio: `sched_now_us`, a cara publicada do relógio do próprio scheduler

**A fonte é o mesmo relógio que o scheduler usa** — o programa nomeia
exactamente isto como candidato. O domínio monotónico que já pauta
CADA wait IPC é `CoreQueue.local_ticks`: um acumulador de µs por core
que só avança num ponto (`timer_tick`: `q.local_ticks += elapsed`,
onde `elapsed = last_programmed_delay` — o valor real programado no
oneshot LAPIC; `lapic_set_oneshot` converte µs→ticks via
`LAPIC_TICKS_10MS`, partilhado entre cores e calibrado contra o PIT).
`TimerEvent.deadline`, a fila de timers, e `ipc_deadline` do TCB já
vivem neste domínio — publicar a face do BSP não introduz um relógio
novo, torna **observável** o que já decide os timeouts.

1. **`TelemetryData.sched_now_us: AtomicU64`** (n page, RO para todos
   os domínios, offset 72 — appended; os offsets dos campos
   existentes não mudam). Único escritor: a queue do BSP (logical cpu
   0) no único ponto de mutação de `local_ticks` — o mirror é
   `local_ticks` do BSP **verbatim** entre ticks, por construção.
2. **Monotónico por construção**: escritor único, `local_ticks` só
   cresce — nenhum wrap/adjust/lock-step claim.
3. **Leitores**: `telemetry::sched_now_us()` (kernel: load relaxed,
   0 antes do init da página — nenhum arm acontece antes de userland
   existir); userland lê a n page directamente (o padrão já existente
   — shell/`user/bench` lêem `cpu_ticks` no offset 24).
4. **Conversão no arm** (multi-core honesto): `remaining =
   deadline_abi − sched_now()` (saturating; `0` ⇒ deadline já
   alcançado) e `deadline_local = local_ticks_do_core_que_arma +
   remaining`. Épocas entre cores nunca se comparam — `remaining`
   é um delta em µs reais e todos os cores programam a MESMA unidade
   de µs (`LAPIC_TICKS_10MS` partilhado). No BSP, `sched_now()` ==
   `local_ticks` entre ticks ⇒ o deadline local É o instante do user.
5. **Staleness documentado, com bound**: o mirror avança com a
   actividade do scheduler no BSP; uma BSP totalmente idle congela-o
   (`schedule_next_timer` mascarava o LAPIC — `delay=0`). A
   auto-consistência não depende disso (todos os waits armam no mesmo
   domínio e `remaining` é o que o oneshot programa em µs reais), mas
   a honestidade do relógio como *wall-tracking* exige um bound:
   `IDLE_CLOCK_HEARTBEAT_US = 1_000` — idle no BSP arma um tick de
   1 ms em vez de mascarar; o lag publicado↔real fica limitado ao
   heartbeat + a cadência de ticks do scheduler sob carga.
6. **Alternativa avaliada e rejeitada — instante em TSC.**
   `BootstrapClock::InvariantTsc`/`read_ordered_tsc`/`select_cpuid_frequency`
   existem, mas a frequência resolvida no boot é descartada (não há
   global), as folhas CPUID 0x15/0x16 estão AUSENTES no perfil de gate
   TCG (`-cpu qemu64,+svm,+npt` — os logs TCG mostram
   `source=hpet-calibrated`), a calibração HPET é feature-gated e não
   default, e o codebase deliberadamente nunca afirmou sincronização
   de TSC entre cores (`BootstrapClock` é boot-local). Um fio em TSC
   exigiria (a) calibração runtime NOVA só para este ABI, (b) um claim
   de sync cross-core que nenhuma camada actual sustenta, e (c)
   conversão rdtsc×hz em ring3 com cantos de u128. Mais maquinaria,
   honestidade MAIS FRACA — rejeitado.
7. **Fallback do programa rejeitado por desnecessidade**: absoluto é
   implementável com este plumbing com MENOS alteração de fio que o
   rename `timeout_us` — o rename ficaria sem efeito semântico
   (só honestidade de nome) e ainda exigiria a mesma migração de
   call sites.

### Decisão B — a semântica ABI do R15

1. **R15 = instante absoluto em µs no relógio `sched_now_us`** em
   `SYS_SEND` / `SYS_RECV` / `SYS_CALL` / `SYS_REPLY_RECV` — o campo,
   a largura (`u64`) e a unidade (µs) não mudam; o domínio muda de
   "budget relativo ao arm" para "instante absoluto".
2. **`0` = bloquear para sempre** — inalterado. O instante 0 na face
   publicada corresponde ao arranque do scheduler (anterior a
   qualquer userland) — o sentinela não colide com um instante útil.
3. **Deadline já alcançado no arm (`deadline ≤ sched_now()`) expira
   IMEDIATAMENTE**: o arm marca `ipc_timed_out` e devolve false — o
   caller consome `SYS_ERR_IPC_TIMEOUT` tipado NA MESMA syscall, sem
   nunca enfileirar a wait. **Não é erro novo** — é o mesmo valor
   `u64::MAX-1` e o mesmo caminho consume do arm-refusal
   (queue-full) que a Fase 0 já armou; evidência serial própria:
   `IPC_TIMEOUT_LAPSED` (gémeo de `IPC_TIMEOUT_ARMED`/`_REFUSED`/`_FIRED`).
4. **As duas pernas de `SYS_CALL` partilham o deadline** — o braço de
   reply re-arma o MESMO R15 (instante), logo a conversão do segundo
   arm desconta o tempo já decorrido: o skew per-leg morre por
   construção, e `SYS_ERR_IPC_TIMEOUT` cobre a CALL inteira.
5. **Redefinição limpa — sem bit de flag.** O sistema é imagem única:
   TODOS os callers com timeout não-zero estão in-tree e migram nesta
   fase (pm `REGISTRY_NOTIFY_DEADLINE_US`, `ipc_copyout`
   `PHASE_TIMEOUT_US`/`timeout_us`, `bootcheck` gauntlet, userland_rt
   `call_deadline_us`/`call_words_deadline`/`next_word_deadline`,
   wrappers `libveridian`). Um bit "absolute" no campo só serviria
   callers hipotéticos fora da árvore — program documented: rejeitado.
6. **`SYS_NBSEND`/`SYS_NBRECV` nunca consultam R15** — inalterado e
   re-pinado verbatim (a row é o seu próprio zero-timeout).
   `SYS_WAIT` continua a recusar R15≠0.
7. **Helper de conveniência**: `libveridian::sched_now_us()` lê a n
   page; `ipc_deadline_after(budget_us) = sched_now() + budget` dá o
   instante — o padrão migra-call-site é derivar UMA vez fora do loop
   de retry (a semântica que o retry-skew queria).

### Decisão C — plumbing do kernel (mínimo)

1. `timer_rearm::deadline_remaining(deadline_us, now_us) ->
   Option<u64>` — fn pura host-pinnable: `None` quando
   `deadline − now ≤ 0` (lapsed), `Some(remaining)` senão.
2. `arm_ipc_timeout(deadline_us, door, ep)` lê
   `telemetry::sched_now_us()` sob o `CORE_QUEUES[cpu]` hold já
   existente; `None` ⇒ marca `entry.tcb.ipc_timed_out = true` (mesmo
   shape do push-fail), emite `IPC_TIMEOUT_LAPSED`, devolve false.
   `Some(remaining)` ⇒ `deadline = local_ticks + remaining` e toda a
   maquinaria abaixo (`TimerEvent`, `wait_seq`, gate de liveness
   `ipc_deadline==evt.deadline`, purge, consume) fica INTACTA.
3. Publish point único: `timer_tick` logo após `local_ticks +=
   elapsed`, `if cpu == 0 { publish_sched_now_us(q.local_ticks) }`.
4. Heartbeat: `schedule_next_timer` — `delay == 0 && cpu == 0` ⇒
   programa `IDLE_CLOCK_HEARTBEAT_US` em vez de mascarar.

### Erros, invariantes, modelo

- **Erros:** nenhum valor novo. `SYS_ERR_IPC_TIMEOUT` ganha o braço
  "deadline já alcançado no arm" na tabela (texto); a banda de erros
  (`MAX-1..MAX-27`, `LAPSE_BAND_FLOOR`) fica intacta.
- **Modelo** (regra da Fase 0 — cada fase actualiza o modelo com a
  sua superfície): `Model.now: u64`, `Action::Tick` (avança `now`),
  `Wait.deadline: Option<u64>` (o instante; `armed ⇔ deadline.is_some()`),
  gate `TimerFire: deadline ≤ now`, perna "lapsed no bind" (deadline
  ≤ now ⇒ flag `timeout` sem wait enfileirada), e o teste de
  interleaving que motivou a fase — **retry-loop skew**: duas waits
  consecutivas com deadlines re-derivados (span total ≥ 2×budget) vs
  um único deadline partilhado (a segunda resolve no instante —
  fired-at-bind). Twins loom (`World.now`/`Wait.deadline`, `timeout()`
  gated) e kani (campo benigno).
- **Invariantes do modelo:** I10 — nenhum `TimerFire` precede o
  deadline da wait; I11 — uma wait nunca entra na fila com deadline
  já alcançado (o bind lapsed resolve com flag-timeout, sem wait).

## Consequências

- O retry-loop honesto passa a existir: derivar UMA deadline fora do
  loop e partilhá-la entre retries limita o span TOTAL do laço —
  hoje cada retry re-compra o budget inteiro.
- `SYS_CALL` com timeout passa a ter bound na CALL inteira (send +
  reply), não por-perna — semântica pretendida pelo programa.
- Userland ganha o primeiro relógio monotónico legível
  (`sched_now_us` na n page) — subproduto necessário da semântica,
  não uma feature nova: a n page já era o canal RO kernel→domínios.
- O custo do modo idle sobe de "LAPIC mascarado" para "tick de 1 ms
  no BSP" — bound declarado, custo desprezível, nenhuma outra core
  muda.
- Nada regrediu nos NB doors: o pin "nunca consultam R15" é mantido
  e verificado por pin host dedicado.
