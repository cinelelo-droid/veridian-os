# IPC-FASE5 — Timeout com semântica honesta (deadline absoluto)

**Lane:** `impl-ipc-fase5` — branch `feat/ipc-fase5` off `origin/wave1/integration` (tip `@2e1071e7b`, IPC Fase 4 fundida).
**ADR:** `docs/adr/IPC-FASE5.md`. **Pins:** `kernel/tests/r01a-host/src/r_ipc_fase5.rs`. **Sidecar:** `kernel/logs/solo-integration/ipc-fase5.cmd.txt`.

## O que a fase é

`R15` era um budget **relativo** em µs que o contrato chamava "deadline" — qualquer retry-loop de usuário acumulava skew entre a entrada e o park real (O que falha: `deadline` armazenado como count, não instante; dois waits sucessivos num loop gastavam o MESMO budget total em vez de um deadline só do caller).

Programa: "**Preferência**" = **deadline absoluto num relógio monotônico definido**; fallback = manter relativo e renomear tudo a `timeout_us`. Caminho tomado: **absoluto, redefinição limpa** — a fase entrega a publicação do relógio (`sched_now_us` na n-page) que fases anteriores já expunham à userland para introspection mas que o caminho de arm não usava.

## Decisões do ADR (adr/IPC-FASE5.md)

1. **Fonte do relógio:** `TelemetryData.sched_now_us` — a face BSP do `local_ticks` por core (µs monotônico desde o arm BSP), publicada em cada mutação de `local_ticks` por `publish_sched_now_us` sob `cpu == 0`, RO na n-page em `0x7FFF_FF00_0048`. TSC rejeitado (frequência variável, não invariante, sem base comum com o scheduler).
2. **Unidade:** µs — inalterada; a célula da n-page e o campo de TCB `ipc_deadline` falam µs.
3. **`R15 = 0` = block-forever** — sentinela inalterada (curto-circuito `frame.r15 == 0 ||` no `arm_ipc_timeout_from_frame`, antes de qualquer consulta ao relógio).
4. **`deadline ≤ sched_now_us` no arm → `SYS_ERR_IPC_TIMEOUT` imediato** — NÃO é erro novo. O caller volta do *mesmo* syscall com o erro tipado; nunca parqueia; nenhum TimerEvent é enfileirado. A perna é `IPC_TIMEOUT_LAPSED` — a forma exata da recusa de fila-cheia `IPC_TIMEOUT_REFUSED`.
5. **Redefinição limpa, não flag bit** — o campo R15 é instante, ponto. Não coexistem formas.
6. **`SYS_CALL` com um R15 liga a call inteira** — `Thread.call_deadline` carrega o instante do leg de send para o reply wait (re-arm do MESMO instante, não budget re-derivado).
7. **Idle-BSP heartbeat:** `schedule_next_timer` arma `IDLE_CLOCK_HEARTBEAT_US = 1_000` quando `delay == 0` no BSP — o relógio publicado nunca congela sob LAPIC mascarado enquanto um timer IPC está pendente.
8. **NBSEND/NBRECV nunca consultam R15** — pino estrutural: zero `frame.r15` nos braços.
9. **`SYS_WAIT` recusa `r15 != 0`** em voz alta (`u64::MAX`) — sem deadline input no contrato.
10. **Userland:** `libveridian::syscalls::{sched_now_us, ipc_deadline_after}`; `ipc_deadline_after(budget) = sched_now().saturating_add(budget)` — a única ponte budget→instante. Todo `inout("r15")` sobrevivente é derivado ou `0u64`.

## Arquivos tocados

- `kernel/src/syscall/telemetry.rs` — `sched_now_us` static + `publish_sched_now_us` + reader.
- `kernel/src/sched/scheduler.rs` — `arm_ipc_timeout(deadline_us,…)` + perna LAPSED + conversão `deadline_remaining` + `publish` adjoined à mutação de `local_ticks` + heartbeat idle-BSP.
- `kernel/src/sched/timer_rearm.rs` — `deadline_remaining(d, now)` + `IDLE_CLOCK_HEARTBEAT_US`.
- `kernel/src/syscall/mod.rs` — `arm_ipc_timeout_from_frame` doc + ~14 call sites arm-gated (shape inalterada).
- `shared/src/syscall_abi.rs` — `TelemetryData.sched_now_us` field (byte 72).
- `libveridian/src/syscalls.rs` — `sched_now_us` + `ipc_deadline_after`.
- `userland_rt/src/lib.rs`, `pm/src/spawn_door.rs`, `init/src/pm_delegation.rs`, `bootcheck/src/gauntlet.rs`, `vfs_server/src/main.rs`, `crates/virtio-blk-driver/src/main.rs`, `ipc_copyout/src/main.rs`, `ipc_timeout/src/main.rs` — migração dos sites `inout("r15")` a instantes derivados.
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — R15 register cell, §3.6 item 2, `MAX-1` error row, dispositions Fase-5.
- `docs/ring0/ABI-FREEZE-1.0.md` §13 + `conformance/abi-freeze-1.0.manifest.txt` — rebake `--amend`.
- `kernel/tests/ipc-model/src/{model,explore,loom_model,kani_proofs}.rs` — clock `now`, `Action::Tick`, `deadline_domain`, `BindLapsed`, `call_deadline`, I10/I11, loom `World.now`, kani gate.
- `kernel/tests/r01a-host/src/{r_ipc_fase5.rs,lib.rs,r28_3.rs,r28_2.rs}` — pins + re-aims.
- `decisions/A-IPC5-*` — decisões concretas da lane.
- `TRACK-U-NATIVE-USERLAND.md` — linha END `| ipc-fase5-absolute-deadline |`.
- `kernel/logs/solo-integration/ipc-fase5.cmd.txt` — sidecar com gates verbatim.

## Testes

- **ipc-model:** 34 std + 42 loom, incl. `directed_retry_loop_skew_absolute_bounds_span`, `directed_lapsed_at_bind_never_blocks`, `directed_timer_fires_only_at_or_after_deadline`, `directed_reply_wait_shares_caller_instant`, `directed_wait_door_refuses_deadline`, `loom_timeout_fires_only_at_or_after_deadline`.
- **r_ipc_fase5 (host):** 13 testes — functional legs (`deadline_remaining` partition, heartbeat const), anchors kernel/contract/freeze/model/twins, bookkeeping. /* Re-aim (corr-ipc-fase5): 11 -> 13 */
- **Re-aims em irmãos:** r28_3 (signature), r28_2 (vfs arm derivado).
- **Expected-red:** census pins de siblings cujos literais de censo são pré-tip — classificados no sidecar, não perseguidos.
