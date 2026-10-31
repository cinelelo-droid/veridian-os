# Lane `ipc-fase2` — IPC Fase 2: portas não-bloqueantes `SYS_NBSEND`/`SYS_NBRECV` + `SYS_ERR_IPC_WOULD_BLOCK`

Fase 2 do programa de evolução do subsistema IPC (ADR
`docs/adr/IPC-FASE2.md`, contrato em
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`). Enunciado: `R15 = 0`
significa infinito e não há poll — um servidor não pode enviar a um
cliente não confiável sem risco de bloquear. A fase **não** introduz
valores mágicos em `R15`: a própria linha é o "timeout zero".

## Entregáveis

| Perna | Artefato | Veredito |
|---|---|---|
| ADR | `docs/adr/IPC-FASE2.md` | problema / decisão (NB doors + erro novo + reply-leg confirmada) / alternativas rejeitadas / ABI / estados / erros / invariantes |
| Contrato | `R0_E1_RING3_ABI_CONTRACT.md` | linhas 89/90 no register-map, erro `MAX-25` na tabela (renumerado no corr de `MAX-21`), §3.6 item 2 (R15 unused), disposição "IPC Fase 2", deferred-cell re-aim (`91+`/`MAX-26+`) |
| Freeze | `ABI-FREEZE-1.0.md` + manifest | §2 census 99 nomes / 90 linhas / 90 membros + §13 record row `ipc-fase2` + manifest re-baked |
| Syscall | `SYS_NBSEND` (89) / `SYS_NBRECV` (90) | register map verbatim das portas bloqueantes; `R15` unused; NUNCA entra no fastpath (`cmp rax` fica 33/34) |
| Endpoint | `ipc/endpoint.rs` | `send_nb`/`receive_nb` — mesmo consult-pop; no braço sem-peer não tocam o TCB nem encadeiam nó → `WouldBlock`; variantes novas dos enums |
| Checked ops | `cap/space.rs` | `ipc_endpoint_send_nb_window_checked` (peek-consult-`send_nb` sob UM `CAP_SPACE`) + `ipc_endpoint_recv_nb_window_checked` (sweep refused + `receive_nb`); `IpcSendOutcome::WouldBlock` |
| Dispatch | `syscall/mod.rs` | dois arms novos — `WindowRefused → NO_RECV_SLOTS`, `WouldBlock → SYS_ERR_IPC_WOULD_BLOCK`, `Blocked → unreachable!`; entrega segue o mesmo pipeline de commit |
| Erro | `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX-25` | distinto de `SYS_ERR_IPC_TIMEOUT`; novo `LAPSE_BAND_FLOOR`; na tabela §2 do contrato (renumerado no corr — `MAX-21` colidia com `SYS_ERR_IRQ_VECTOR`, F-IPC2-REV-1) |
| Reply leg | `syscall/mod.rs` (pins) | confirmada inalterada — `reply_owed.take()` + revalidação → descarte `u64::MAX`; suspend skip guardado por `pending_ipc.is_none() && reply_thread.is_none()` |
| Userland | `libveridian/src/syscalls.rs` | `ipc_send_nb`/`ipc_recv_nb` — wrappers das rows novas |
| Modelo | `kernel/tests/ipc-model` | `Action::NbAttempt`/`Event::NbWouldBlock` + invariante **I8** (entrada NB nunca deixa caller bloqueado/enfileirado); loom `nb_deliver`/`nb_recv_or_refuse` |
| Harness | `kernel/tests/r01a-host/src/r_ipc_fase2.rs` | 13 testes — I8, entrega, veto, sweep, dead-link, retry, reply-leg anchors, anchors ABI/fastpath/R15, bookkeeping |
| Reserva | `abi_gates.rs` `PARKED_ROWS` removida | linha 88 armada por `SYS_IRQ_CONTROL` (A-EXP-IRQ-1) no merged tip — a convenção da fila 85 do ipc-fase1 consumada (F-IPC2-REV-2) |

## Decisões-chave

- **Entregar ou recusar, nunca estacionar.** A sondagem devolve
  `SYS_ERR_IPC_WOULD_BLOCK` com o TCB do caller byte-idêntico a um
  thread que nunca entrou: sem `blocked_on`, sem `ipc_message`, sem nó
  na fila, sem deadline. Garantia estrutural — não comportamental.
- **Veto ≠ would-block.** Um receptor head cuja janela não comporta as
  caps devolve `SYS_ERR_IPC_NO_RECV_SLOTS` (o mesmo veto das portas
  bloqueantes, mesmo hold) — nunca é confundido com "fila vazia".
- **WOULD_BLOCK ≠ TIMEOUT.** TIMEOUT testemunha um wait armado que
  expirou; WOULD_BLOCK testemunha uma sondagem que nunca se comprometeu.
- **Reply leg confirmada, não alterada.** Já era não-bloqueante:
  reply para cliente morto/suspenso descartado sem afectar o servidor.
  A fase fixa-a como contrato + pins.
- **Row 88 armada.** `SYS_IRQ_CONTROL` (`exp-irq`, A-EXP-IRQ-1) declarada
  = 88 no merged tip — `PARKED_ROWS` removida no corr; rows 89/90 armadas
  ao lado.

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
cd /tmp && cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml
cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml --features loom
```

Tails verbatim no sidecar `kernel/logs/solo-integration/ipc-fase2.cmd.txt`.
PR base `wave1/integration`, branch `feat/ipc-fase2`, commits `ipc-fase2: ×N`.
