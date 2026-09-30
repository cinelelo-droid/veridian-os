# Lane `ipc-fase1` — IPC Fase 1: buffer IPC por TCB + janela de recepção explícita

Fase 1 do programa de evolução do subsistema IPC (ADR `docs/adr/IPC-FASE1.md`,
contrato em `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`). Decisão do usuário: **A**
(`SYS_ERR_IPC_NO_RECV_SLOTS`), com as 7 regras vinculantes — nada de reescrever
o subsistema: semântica HYBRID (receptor com buffer → veto + janela + saída
infalível; receptor sem buffer → caminho legado intacto).

## Entregáveis

| Perna | Artefato | Veredito |
|---|---|---|
| ADR | `docs/adr/IPC-FASE1.md` | problema / decisão A + 7 regras / HYBRID vs estrito rejeitado / ABI / estados / erros / invariantes / pin-redesenho |
| Contrato | `R0_E1_RING3_ABI_CONTRACT.md` §IPC | linha 87, `IpcBufferAbi`, `NO_RECV_SLOTS`, linhas R8/R12 deprecated (remoção: fim da Fase 3), mitigação COPYOUT |
| Syscall | `SYS_TCB_SET_IPC_BUFFER` (87) | liga/desliga buffer por TCB; Frame+READ\|WRITE, object live, page-sized; recusa sobre TCB IPC-bloqueado; binding = pin de reclaim |
| Buffer | `kernel/src/ipc/buffer.rs` | acesso SÓ via phys→direct-map (volatile); `cfg(test)` registry phys→ptr para a host suite; zero_buffer |
| Checked ops | `cap/space.rs` | `ipc_endpoint_{send,call_pop,recv,pop_send}_window_checked` — peek-consult-pop sob UM `CAP_SPACE`; `ipc_skip_refused_senders` carimba `pending_send_error`; `resolve_ipc_window` revalida no commit (slots vazios, CNode vivo, WRITE, CDT) |
| Endpoint | `ipc/endpoint.rs` | `peek_recv_candidate`/`peek_send_candidate` (espelhos read-only dos pops) + `remove_thread` |
| Reclaim | `sched/scheduler.rs` + `cap/space.rs` | `any_ipc_buffer_binding(frame_obj_id)` — varredura THREADS sob `CAP_SPACE→THREADS[i]`; binding apaga-se com o slot no delete |
| Envelope | `syscall/mod.rs` + `helpers.rs` | `send_words`/`send_cptrs` do buffer (R8/R12 ignorados quando ligado); `write_recv_output*_buffered_or` escreve `out_*`; `resolve_send_caps_buffered` |
| Mitigação | `helpers.rs::ipc_copyout_mitigate` | legado COPYOUT devolve badge/label/cap_count/first_slot em RDI/RSI/R9/R12 |
| Fastpath | `arch/x86_64/syscall.rs` | 3 bails (CALL/REPLY_RECV/client) — contraparte com buffer sai do fast path para o envelope |
| Modelo | `kernel/tests/ipc-model` | I7 — falha de janela não altera a fila nem o CSpace do receptor; directed interleaving: timeout do receptor correndo contra o veto |
| Harness | `kernel/tests/r01a-host/src/r_ipc_fase1.rs` | 14 testes — vetos, sweep, HYBRID, revalidação, pin, corridas dirigidas, anchors, bookkeeping |

## Regras vinculantes → mecanismo

| Regra | Mecanismo |
|---|---|
| 1 — janela ANTES do pop, mesmo hold | `peek_recv_candidate` + `ipc_recv_window_fits` + pop, tudo dentro do `CAP_SPACE` da checked op |
| 2 — sem skip de receptores | head recusa → `WindowRefused`, fila intacta |
| 3 — sender já bloqueado | sweep deque + `pending_send_error = NO_RECV_SLOTS`; `RECV` nunca falha por sender |
| 4 — nada se perde | falha copy-like: sender mantém caps, zero estado parcial |
| 5 — `SYS_CALL` | `WindowRefused` → retorna `NO_RECV_SLOTS`, nunca entra em `BlockedOnReply` |
| 6 — reply | commit leg `WindowRefused` → server recebe o erro imediato; receiver reposto via `push_recv_front`; reply target não consumido |
| 7 — modelo + dirigido | invariante I7 + `directed_window_veto_then_timeout_purge` / `directed_timeout_purge_then_window_veto` |

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=/tmp/ipc-fase1 \
  cargo test --manifest-path /tmp/ipc-fase1/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
cd /tmp && cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml
cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml --features loom
cd /tmp && cargo kani --manifest-path kernel/tests/ipc-model/Cargo.toml   # best-effort — ver sidecar
```

Tails verbatim no sidecar `kernel/logs/solo-integration/ipc-fase1.cmd.txt`.
PR base `wave1/integration`, branch `feat/ipc-fase1`, commits `ipc-fase1: ×N`.
