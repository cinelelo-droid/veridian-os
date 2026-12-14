# Corridas SMP com colocação de threads de utilizador (orch4-smprace)

Data: 2026-12-14. Ramo `lane/smprace`, base `a09d85610`.

## Problema

Sem colocação, todas as threads de utilizador ficam no CPU 0 (`tcb.assigned_cpu = 0`
em `create_user_thread`/`create_managed_user_thread`). Ao ligar a colocação, o arranque
`--smp 4` falhava (`delegation pack undeliverable`, `tmpfs-register`, consola bloqueada).
As syscalls correm com IF=0. Num só CPU, nada corre entre a publicação de uma espera IPC
e o `block_current`. Com o par noutro CPU, essas janelas abrem-se.

## Causas e correcções

1. **Janela de duas posses no SYS_CALL.** A primeira posse (`cap/space.rs:15146`, base,
   `ipc_endpoint_call_pop_checked`) não encontra receptor. Um receptor noutro CPU entra
   na fila. A segunda posse, `ep.send` (`syscall/mod.rs:5836`, base), retira-o e devolve
   `Delivered`, que o braço trata como falha. O receptor nunca é acordado (a consola fica
   em `BlockedOnReceive` para sempre).
   Correcção: a primeira posse marca o endpoint (`endpoint.rs:1491`
   `arm_call_fallback`). O `send` marcado, se houver receptor, não altera nada e pede uma
   repetição (`endpoint.rs:1518`). O invólucro `dispatch` repete o CALL (no máximo 16
   vezes, `syscall/mod.rs:52`). Nenhum corpo de braço congelado mudou.
2. **Relógio dos AP.** Sem frequência TSC sob TCG, cada CPU soma os intervalos programados
   (`scheduler.rs:2792`, base, `q.local_ticks += elapsed`). O relógio de um AP andava
   cerca de 3,6x mais depressa do que o do BSP, e congela quando o AP está ocioso. Os
   prazos IPC (µs absolutos no relógio do BSP) expiravam cedo ou tarde.
   Correcção: com a funcionalidade activa, os AP seguem `sched_now_us()`
   (`scheduler.rs:2859`). O relógio é refrescado ao armar o prazo (`scheduler.rs:3725`).
3. **Corridas no park** (`block_current_inner`, `scheduler.rs:3328`, base):
   - o receptor remoto confirma a espera de resposta e o park `BlockedOnSend` reescreve-a;
   - um despertar antecipado deixava a thread Ready e na fila enquanto ainda corria.

   Correcção: `placement::park_action` (`placement.rs:569`) decide antes da cadeia
   original, que fica intacta (`scheduler.rs:3426`). Há também uma guarda à saída da
   syscall, `settle_running_on_exit` (`scheduler.rs:3505`).
4. **CALL entregue a receptor em espera.** A porta acordava o servidor antes de publicar
   a sua própria espera de resposta. O servidor noutro CPU respondia e a resposta
   perdia-se. Correcção: `sched/mod.rs:705` publica primeiro, num caso estreito
   (`placement::call_reply_wait_publishable`, `placement.rs:613`). É chamada em
   `unblock_thread_if_generation` (`scheduler.rs:4197`).
5. **Impasse de shootdown TLB.** Um CPU a girar com IF=0 em `TLB_COORDINATOR` ou
   `PAGE_TABLE_EDIT_LOCK` nunca confirma o IPI do detentor. O resultado é um rollback do
   mapa e a quarentena do CPU. Correcção: `ShootdownServicingMutex` (`tlb.rs:146,179`,
   `vmm.rs:411`) serve o pedido enquanto gira.
6. **Fixture `[REG] reply-failure`.** Presume prioridade estrita global, mas esta só vale
   por CPU. Correcção:
   - o registry fica fixo no BSP (`init/src/loader.rs:1786`);
   - o fixture usa um starver fixo no CPU 1, que só existe durante o teste
     (`bootcheck/src/gauntlet.rs:1425,1441`).
7. **Colocação.** A colocação "menos carregada" concentrava as threads criadas em rajada
   (9 de 17 num só AP). Passou a round-robin sobre os CPUs online (`placement.rs:628`).
   O carimbo `assigned_cpu = 0; // Default to Core 0` mantém-se e só é sobreposto com
   `smp-user-placement`.

8. **Reaper A3 com vários CPUs.** Cada CPU corre a varredura de saídas pendentes sobre
   a mesma cópia da tabela (`scheduler.rs:6873`, base). Havia dois defeitos:
   - duas varreduras colhiam o mesmo registo;
   - a varredura destruía a VSpace de uma thread que ainda era `current` noutro CPU.
     A seguir, o apagamento era recusado (AUD-055, `scheduler.rs:5758`, base) e o
     registo ficava.

   Em ambos os casos a passagem seguinte imprimia
   `[A3] process exit: vspace destroy FAILED ... already destroyed`, uma linha proibida
   no soak. Correcção:
   - uma única varredura de cada vez, só com IF=0 (`scheduler.rs:7055`);
   - antes de destruir, espera pela saída de núcleo da thread (`incumbent_off_core`,
     `scheduler.rs:7142,7161`).
9. **`kill` de um programa em execução noutro CPU.** O `park()` do `hello` é um ciclo de
   `yield`. Sozinho no seu CPU, fica `current` indefinidamente, e o TCB_DELETE recusa
   (`kill-failed`, documentado como transitório). Correcção no `pm`: suspender (seguro
   para CPUs remotos), ceder, repetir o apagamento com limite, e retomar a thread (com
   verificação) se a recusa persistir (`pm/src/spawn_door.rs:972,1016`).

## Evidência

- `tools/check-boot-smoke.sh` (smp 1, sem a funcionalidade): PASS. `--skip-build
  --lifecycle-probe`: PASS.
- `--smp 4 --features r02b-i1-logical-topology,pci-program,iommu-program-confirm,smp-user-placement`:
  5/5 PASS seguidos. As colocações ficam repartidas pelos CPUs 0-3 (por exemplo 3/2/2/2).
  O AI daemon reporta `Core switches: C0=2946, C1=1520, C2=3636, C3=2890`. Sem a
  funcionalidade, o resultado era `C1=0, C2=0, C3=0`.
- Soak (`SOAK_UT_BYTES_PER_SPAWN=0 ... --smp 4 --soak-probe 50`): PASS (`soak_probe=PASS n=50`,
  marca d'água delta=0). Antes das correcções 8 e 9 falhava (`kill-cycle-4`, linha proibida A3).
- `tools/check-abi-freeze.sh`: saída idêntica à da base `a09d85610`. As falhas de
  proveniência são pré-existentes.
- Testes de anfitrião:
  - `placement.rs` `smp_race_tests` (modelo de park, CALL entregue, round-robin);
  - `r_ipc_fase0.rs` `smprace_call_fallback`, sobre o endpoint real.

- r01a: as novas falhas fora das famílias esperadas são só os dois censos de limpeza
  de `reply_thread` (ver abaixo). Os censos de LoC em `kernel/src` foram realinhados
  com a nota `Re-aim (orch4-smprace)`.

## O que falta

- A colocação continua opt-in (`smp-user-placement`). O pin semântico de
  `r_sched_audit1` (F-SCH-1-2) assenta na hipótese de um só núcleo
  (`assigned_cpu=0` por omissão). Ligá-la por omissão exige reauditar essa conclusão.
- `set_affinity` não migra threads bloqueadas nem em execução. Não há balanceamento
  depois da criação.
- A saída série de vários CPUs intercala-se carácter a carácter (só afecta a legibilidade).
- O relógio dos AP depende do relógio do BSP. Falta uma fonte de tempo global (TSC
  invariante ou HPET).
- Bloqueio r01a, por decidir: `r_ipc_audit1::f_ipc_1_5_...` (9 -> 10) e
  `r_ipc_rev1::rev1_f_ipc_1_5_...` (8 -> 9) contam os locais de limpeza de
  `reply_thread`. A limpeza nova (`ConsumeEarlyWake` em `block_current_inner`) é
  legítima, mas é um pin semântico (F-IPC-1-5). Não o realinhei.
