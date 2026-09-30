# Lane `ipc-fase4` — IPC Fase 4: BOUND NOTIFICATIONS + BITS AUTENTICADOS (`SYS_TCB_BIND_NOTIFICATION` + signal de badge-only)

Fase 4 do programa de evolução do subsistema IPC (ADR
`docs/adr/IPC-FASE4.md`, contrato em
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`). Enunciado: signal levava
bits arbitrários do caller (RSI) — nenhum receptor conseguia
autenticar QUEM sinalizou; e não havia bound notifications (a forma
seL4 de um TCB receber async enquanto está parqueado num endpoint).
A fase arma `SYS_TCB_BIND_NOTIFICATION` (linha 92), revoga os bits do
caller em favor do badge da capability usada, e introduz o consult
bound no topo do `SYS_SIGNAL`/`SYS_RECV`.

## Entregáveis

| Perna | Artefato | Veredito |
|---|---|---|
| ADR | `docs/adr/IPC-FASE4.md` | problema / Decisão A (5 regras do badge autenticado) + Decisão B (6-11: pairing 1:1 gen-exact, consult bound primeiro, consume à entrada do RECV, output class signal, suspend preserva / delete+destroy limpam) / ABI / erros / invariantes — NENHUM enfraquecido |
| Contrato | `R0_E1_RING3_ABI_CONTRACT.md` | row 92 armada, `MAX-27` na tabela de erros + floor, `SYS_SIGNAL` re-escrito (RSI ignorado, badge da cap, UNBADGED), §3.6 items 21+22 (consume do word pendente à entrada do SYS_RECV) |
| Freeze | `ABI-FREEZE-1.0.md` + manifest | census re-derivado (≥93 rows, 103 names, 93 members) + §13 record row `ipc-fase4` incl. os consts de `slot_layout.rs` + manifest re-baked via `--amend` |
| ABI | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` | `SYS_TCB_BIND_NOTIFICATION = 92`, `SYS_ERR_NOTIFICATION_UNBADGED = u64::MAX-27`, `LAPSE_BAND_FLOOR` re-apontado |
| Dispatch | `kernel/src/syscall/mod.rs` | arm row-92 (bind: TCB WRITE + notif READ + `blocked_on.is_none()` + pairing 1:1 nas duas metades; unbind: tear simétrico); `SYS_SIGNAL` reescrito — badge 0 → UNBADGED, senão `signal_notification_deliver` → `QueueWaiter`/`BoundWaiter` marcam `notification_bits`+`ipc_notified`+unblock; `SYS_RECV` consome word pendente bound à entrada dentro do mesmo hold; `take_ipc_notified` no consume pós-bloco |
| Espaço de caps | `kernel/src/cap/space.rs` | `SignalDelivery::{Idle,QueueWaiter,BoundWaiter}`; `resolve_bound_notification` (door: type + READ + live); `bind_notification_to_tcb`/`unbind_notification_of_tcb` gen-exact; `clear_bound_notification_for_thread` (sweep de delete — itera `notifications` e limpa ambas as metades); `clear_bound_pairing_of_notification` (braço de destroy); `signal_notification_deliver` (OR do badge → consult bound → splice `remove_thread` → `take_word` → BoundWaiter; senão pop_wait → QueueWaiter; senão Idle — tudo dentro do mesmo `CAP_SPACE`); `consume_bound_notification_word` (gen-exact via `slot_matches_handle`) |
| Notification | `kernel/src/ipc/notification.rs` | `bound_tcb: Option<(usize,u64)>` + `set_bound_tcb`/`bound_tcb`/`take_word`/`bound_endpoint_wait` (consulta THREADS[idx]: gen + `BlockedOnReceive` + `!dying` + sem reply_thread + sem flags armadas + `bound_notification == self_handle` — simetria obrigatória) |
| TCB + scheduler | `kernel/src/sched/{tcb,scheduler}.rs` | `bound_notification: Option<ObjectHandle>` + `ipc_notified: bool`; `take_ipc_notified`; os quatro consumes de erro limpam `ipc_notified`+`notification_bits`; `ipc_notified` conta como evidência de commit no consume cancelado; delete corre o sweep |
| Helpers | `kernel/src/syscall/helpers.rs` | `write_notification_output_buffered_or` — output class signal (`out_sender_tid=u64::MAX`, `out_badge=word`, label 0, `out_length=1`, `out_words[0]=word`, `RAX=word`, sem caps) |
| Userland | `libveridian` + todos os servers | `signal(cptr)` um-arg (rsi=0); `tcb_bind_notification`; migração completa em três padrões — (a) doorbells de domínio pré-mintados por spec (tcg 43–46, svc 74–77, pt/vmm 133–135), (b) caps de word única com badge no mint (VFS READY/MBX_REQ badge=1, MBX_ACK cópia badge=2 @ slot 11, LLM start badge=1 + done `1<<worker` @ 289+), (c) callers de word dinâmico via scratch mint-signal-revoke (init@55, bootcheck@2040 + `SIGNAL_SCRATCH_LOCK`) |
| IRQ | já conforme | `BoundInterrupt.badge` é OR'd no IRQ delivery; `SYS_IRQ_CONTROL`/`SYS_INTERRUPT_BIND` recusam badge=0 via `SYS_ERR_IRQ_BADGE` — regra 4 satisfeita estruturalmente, nenhum caminho do kernel ORa bits arbitrários |
| Modelo | `kernel/tests/ipc-model` | `Notif.bound_tcb`, `Thread.bound_notif`+`notified`, `Action::{BindNotif,UnbindNotif}` + `Signal{badge}`, `Event::{BindNotif,UnbindNotif,SignalRefused,BoundSignal,ConsumeBoundWord}`, consult bound antes do pop, consume à entrada do RECV, recycle/destroy limpam a pairing, suspend preserva; invariante **I9** (simetria da pairing + `notified` implica pending com `notif_word`); 10 directed tests; loom legs `loom_bound_signal_vs_queue_interleavings_hold` + `loom_unbind_never_leaves_a_delivery_to_nowhere` |
| Harness | `kernel/tests/r01a-host/src/r_ipc_fase4.rs` | 14 testes — FUNCTIONAL ×10 no `cap/space.rs` real (splice bound + badge verbatim, accrual + queue leg, geração stale, 1:1 ambos sentidos, consume à entrada gen-exact, unbind simétrico, sweeps delete/destroy, suspend preserva, gates do consult), anchors ×10, bookkeeping |

## Decisões-chave

- **O badge é a assinatura.** `SYS_SIGNAL` ignora RSI por completo:
  cada palavra distinta de sinalização precisa de uma cap cujo badge
  É a palavra — o receptor sabe que o sinal veio de um detentor
  legítimo daquela cap, não de um caller com bits inventados.
- **Badge 0 nunca sinaliza.** `SYS_ERR_NOTIFICATION_UNBADGED` é erro
  tipado novo (`u64::MAX-27`) e o novo `LAPSE_BAND_FLOOR`; cap
  unbadged continua válida para wait/mint/bind (regra 2) — só signal
  recusa. Mint com badge 0 == unbadged (regra 3).
- **Consult bound primeiro, dentro do mesmo hold.** A ordem seL4:
  `bound_endpoint_wait` consulta THREADS[idx] sob `CAP_SPACE`, o
  splice usa `remove_thread` identity-gated de sempre — nenhum
  interleaving enfia uma entrega entre as pernas (a regra F-20-7 de
  atomicidade estendida à perna bound).
- **Sem lost-wakeup.** Um word pendente bound é consumido à entrada
  do `SYS_RECV` dentro do mesmo hold, antes do consult do endpoint;
  o sinal que chega a um bound TCB parqueado não corrida com o block
  porque `unblock` marca Ready antes de `block_current` correr.
- **1:1 gen-exact, teardown simétrico.** A pairing vive nas duas
  metades; suspend preserva (B.11), delete e notif-destroy limpam
  ambas as metades por `(idx, generation)` exato — resíduo unilateral
  é violação de invariante (I9 no modelo), nunca forma legal.

## Expected-red classificado (não perseguido)

Suite final: ver o sidecar `kernel/logs/solo-integration/ipc-fase4.cmd.txt`
para os números verbatim. Os reds classificam-se nas mesmas três
famílias de sempre:

### (a) Census mecânico

Pins que re-derivam verdades de censo à data do merge — kernel/src
recount live `160_789` vs pinned, `cap/space.rs` `16_562`,
TRACK-U `| ` rows `557` vs `556`, SYS_* names `129`, dispatch
members, END-row pins das lanes irmãs, union/merge cells.

### (b) Semantic-shape pins revogados pela fase

- `signal(cptr, bits)` dois-args — a assinatura pública mudou para
  `signal(cptr)`; qualquer pin que asserte `rsi=bits` ou a ausência
  do OR-do-badge drifta por desenho.
- `LAPSE_BAND_FLOOR = SYS_ERR_IPC_REPLY_LOST` — o floor re-apontou
  para `NOTIFICATION_UNBADGED` (membro mais baixo da banda).
- Shapes do `SYS_SIGNAL` antigo (bits OR'd do RSI).

### (c) TEST_LOCK poison victims

Reds downstream dos semantic reds panicarem com o lock partilhado —
verificados standalone, passam.

Zero regressões semânticas não-classificadas: cada red fora do censo
nomeia verbatim uma forma que a fase revogou.
