# Lane `ipc-fase0` — IPC Fase 0: modelo formal reduzido + harness de interleavings dirigidos

Fase 0 do programa de evolução do subsistema IPC (ADR `docs/adr/IPC-FASE0.md`,
seção normativa em `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`). Zero bytes de
produção; zero alteração de wire surface.

## Entregáveis

| Perna | Artefato | Veredito |
|---|---|---|
| ADR | `docs/adr/IPC-FASE0.md` | problema / decisão / alternativas rejeitadas / ABI / estados / erros / invariantes |
| Contrato | `R0_E1_RING3_ABI_CONTRACT.md` §modelo | seção normativa — estados, ações, invariants I1..I6; nenhuma mudança de ABI |
| Modelo | `kernel/tests/ipc-model` (`veridian-ipc-model`) | 3 threads / 2 endpoints / 1 notification / reciclagem de slots; 9 estados nomeados; explorador DFS com dedup por fingerprint |
| Loom | `ipc-model/src/loom_model.rs` | twin std reduzido das filas/commit; `max_threads=6`, `preemption_bound=4` — interleavings enumerados, invariants auditadas a cada scheduling |
| Kani | `ipc-model/src/kani_proofs.rs` | 3 provas bounded (unwind 24) sobre `is_enabled` truth-tables: `commit_window_is_order_gated`, `timer_fire_gate_is_identity_keyed`, `bound_thread_cannot_attempt_a_second_wait` |
| Harness | `kernel/tests/r01a-host/src/r_ipc_fase0.rs` | interleavings dirigidos sobre o `endpoint.rs`/`notification.rs` REAIS montados: timeout-mark vs commit, cancel vs delivery (ambas as ordens), destroy-drain exatamente-uma-vez, recycle vs commit in-flight, isolamento de cancel por instância (seq), stale-queue refusal, signal vs wait, consume single-shot, exploração bounded in-crate, anchors + bookkeeping |

## Mapeamento raça-do-modelo → operação real

| Ação do modelo | Operação real exercitada |
|---|---|
| Attempt/recv bind | `IpcEndpoint::receive` → `prepare_waiter` (bind `blocked_on`, `ipc_block_seq++`, recusa Suspended/cancelled) |
| Pop/deliver | `send` → `pop_recv`/`pop_send` (consulta `is_bound_here`, captura `(idx, generation)`) |
| Commit consume | `take_last_delivered`/`take_last_received` single-shot + anchors syscall (`ipc_timed_out`, `with_endpoint_mut`) |
| TimerFire mark | `ipc_timed_out` + Ready; purge diferida `(ipc_deadline, ipc_wait_seq)` — anchor `drain_expired_timer_events` |
| Suspend mark | `ipc_wait_cancelled` + Suspended; unlink pós-hold `remove_thread` |
| Destroy drain | `remove_thread` por waiter + `wake_with_object_destroyed`, uma vez cada |
| Recycle | `tcb.generation += 1` vs `PoppedPeer.generation` capturada |
| Signal | `Notification::signal` / `signal_and_consume` / `wait` |

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/ipc0 \
  cargo test --manifest-path /tmp/ipc0/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh          # PASS — zero bytes de ABI
cargo check -p veridian-kernel --target x86_64-unknown-none
cd /tmp && cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml
cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml --features loom
cd /tmp && cargo kani --manifest-path kernel/tests/ipc-model/Cargo.toml
```

Tails verbatim no sidecar `kernel/logs/solo-integration/ipc-fase0.cmd.txt`.
PR base `wave1/integration`, branch `feat/ipc-fase0`, commits `ipc-fase0: ×N`.
