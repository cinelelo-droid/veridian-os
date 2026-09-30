# Lane `ipc-fase3` — IPC Fase 3: REPLY SIMETRICO (`SYS_REPLY` + envelope completo + direitos verbatim + `SYS_ERR_IPC_REPLY_LOST`)

Fase 3 do programa de evolução do subsistema IPC (ADR
`docs/adr/IPC-FASE3.md`, contrato em
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`). Enunciado: o reply de um
CALL levava só word0 + label; existiam duas semânticas (CALL normal vs
alvo "promovido por entrega encadeada" que usava o RSI salvo); e o
kernel reduzia automaticamente as caps de reply a `WRITE`
(política no kernel — impedia devolver um frame READ|WRITE).

## Entregáveis

| Perna | Artefato | Veredito |
|---|---|---|
| ADR | `docs/adr/IPC-FASE3.md` | problema / decisão (envelope simétrico, eliminação do promovido, SYS_REPLY row 91, direitos verbatim, morte tipada) / alternativas rejeitadas / ABI / estados / erros / invariantes (geração, fila única, commit transacional — NENHUM enfraquecido) |
| Contrato | `R0_E1_RING3_ABI_CONTRACT.md` | row 34 re-escrita (envelope simétrico), row 91 armada, `MAX-26` na tabela de erros, §3.6 items + disposição "IPC Fase 3" |
| Freeze | `ABI-FREEZE-1.0.md` + manifest | §2 census 101 nomes / 90 linhas / 92 membros + §13 record row `ipc-fase3` + manifest re-baked via `--amend` |
| ABI | `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` | `SYS_REPLY = 91`, `SYS_ERR_IPC_REPLY_LOST = u64::MAX-26`, `LAPSE_BAND_FLOOR` re-apontado, ADR-0010 "REVOKED by IPC-FASE3" |
| Dispatch | `kernel/src/syscall/mod.rs` | `reply_envelope_msg` (mesmo envelope do send — buffer + unbuffered fallback) + `reply_leg`/`ReplyLeg::{Idle,Delivered,Refuse}` partilhados por `SYS_REPLY_RECV` (reply + receive encadeado) e `SYS_REPLY` (reply puro, nunca bloqueia); pairing implícito `reply_owed`/`reply_thread` — nunca um tid do utilizador; descarte de pairing rasgado consome a dívida + arma `ipc_reply_lost`; `WindowRefused` restaura `reply_owed` + `NO_RECV_SLOTS` (regra 6 da Fase 1) |
| Direitos | `kernel/src/cap/space.rs` | redução automática `rights ∩ {WRITE}` REMOVIDA — `delivered[index] = cap.clone()` verbatim nas duas pernas; invariantes globais ficam (GRANT residente, ban de Authority, confinamento OwningRoot, CDT, cross-root REVOKE); servidor deriva cap reduzida se quiser dar menos |
| Morte tipada | `kernel/src/sched/{scheduler,tcb}.rs` | `ipc_reply_lost` no TCB; `wake_reply_waiters_of(server_idx)` arma o flag + limpa pairing/deadline nos waiters `reply_thread == Some(server)` (BlockedOnReceive desbloqueia; Suspended fica marcado); chamado de suspend/delete/fault/pending-exit; `take_ipc_reply_lost` consume na cadeia após cancelled (12 sites em mod.rs); `SYS_ERR_IPC_REPLY_LOST` distinto de CANCELLED (a própria wait revogada) e OBJECT_DESTROYED (o objeto morreu) — aqui o PEER de reply morreu |
| Fastpath | `kernel/src/arch/x86_64/syscall.rs` | `fastpath_reply_commit` ganha `server_tid` — stamp simétrico (rsi=server_tid, rdi=0, r8/r10=0); `SYS_REPLY` NÃO entra no fastpath (asm fica `cmp rax, 33/34`); honest bound: replies com extra-words/caps resolvem por inteiro no slowpath (gate `R10=R9=R15=0`+r14==0+!bound inalterado) |
| Modelo | `kernel/tests/ipc-model` | `flag_reply_lost` no Thread, `Event::ReplyLost`, `lose_reply_waiters` (sweep de suspend/recycle), `reply_deliver` !ok = descarte tipado, consume order `…cancelled→reply_lost→pending…`, I4 conjunta o flag; 3 directed legs (suspend/recycle/discard); loom leg inalterada (modela fila+commit sem pairing) |
| Harness | `kernel/tests/r01a-host/src/r_ipc_fase3.rs` | 13 testes — verbatim-rights FUNCTIONAL ×5 (Endpoint/Notification/CNode, bit-idêntico à send leg, GRANT gate), janela do cliente aplicada ao reply (+ WindowRefused), pairing rasgado → PeerGone, anchors ABI×2/consume-chain/sweeps/fastpath/narrowing-removido/modelo, bookkeeping |

## Decisões-chave

- **Um só envelope.** O reply usa a maquinaria do send
  (`send_words[7]`/`send_cptrs[3]` buffered ou R8/R12 unbuffered) — a
  janela de receção do cliente é a do depósito (decisão A da Fase 1
  aplicada ao reply: recusa tipada ao servidor, dívida restaurada).
- **Um só caminho de reply.** O caso "promovido por entrega
  encadeada" desaparece: `reply_leg` revalida
  `BlockedOnReceive && reply_thread == Some(server)`; frame ausente
  (`tx_frame_addr == 0`) ou `!tx_is_call` ou pairing rasgado =
  descarte com `ipc_reply_lost` — nunca re-encadeado, nunca acordo
  fantasma.
- **Direitos são do sender, não do kernel.** A redução a WRITE era
  política embutida; o kernel agora preserva os direitos que o sender
  está autorizado a transferir e aplica só invariantes globais. A
  regra "capabilities de dispositivo só para o OwningRoot" fica no
  kernel porque é um invariante de ownership (a confinação não é
  negociável pelo servidor — é a garantia de que a cap nunca sai do
  domínio que a pode exercer; deriva reduzida é a ferramenta do
  servidor, não do kernel).
- **Morte tipada, não eco.** Servidor suspenso/morto com cliente em
  BlockedOnReply → `SYS_ERR_IPC_REPLY_LOST` (`u64::MAX-26`, novo
  `LAPSE_BAND_FLOOR`), consumido depois de CANCELLED e antes de
  pending — resume path distinto, estado da wait limpo.
- **Alvo implícito.** O reply alvo é `reply_owed` no TCB do servidor —
  nunca um identificador de thread passado pelo utilizador (a
  capability de reply implícita não é uma capability delegável).

## Expected-red classificado (não perseguido)

Suite final: **7410 ok / 448 failed / 19 ignored** — módulo da lane
`r_ipc_fase3` 17/17 verde. Os 448 classificam-se em três famílias,
todas previstas pela disciplina de fases:

### (a) Census mecânico (~277)

Pins que re-derivam verdades de censo à data do merge — driftam em
qualquer lane que toque kernel/src:

- kernel/src recount: live `160_142` vs pinned `160_265` (a lane é
  net-negative ~123 LoC — a remoção do narrowing + a eliminação do
  promovido encolhem mais do que a nova reply leg adiciona);
  `cap/space.rs` `16_324` vs `16_406`; unsafe `638` vs `639` (um
  bloco `unsafe` da leitura de frame do caso promovido aposentado);
  scheduler.rs drop() census.
- TRACK-U `| ` row census `545` vs `544` (+1: a row END desta lane).
- Dispatch arm members `92` vs `91`; `pub const SYS_*` names `101`;
  syscall door alphabet; arm/body census cells; union merge cells;
  `R0_14` cluster cells; pins "this lane touches no kernel/src" /
  "model-only" de reviews read-only.
- END-row pins das lanes irmãs (`r_ipc_fase1`, `r_ipc_fase2`
  bookkeeping): assertem que o SEU `pub mod`/`| row |` é o último —
  drifta a cada successor (o hatch `successor_admits` cobre já as
  listas MODS/ROWS; o assert de END-position é por desenho
  integrator-owned).

### (b) Pins que assertem formas REVOGADAS desta fase (~93)

- **Narrowing removido** — pins funcionais e de anchor que exigem
  `rights ∩ {WRITE}`/`reply_leg_delivered_cap`/`IpcDepositLeg`/
  `deposit_ipc_caps_leg`/non-channel inert: `r_cap_r1_corr` ×4,
  `r_cap_rev1` ×5, `r_cap_audit1` ×2, `r_cap_corr`, `r_cnode_gates`,
  `r_init_audit1`, `r_ipc_audit1` (anchors), `r_i_rev3` ×4,
  `r_rev_least_privilege`, `r_rev_registry_2_r1`, `r_v_audit1`,
  `r_v1_corr`, `r_door2_r1_rev1`, `r_d3_audit1`, `r_sched_audit1`.
  **Por desenho:** a revogação é a decisão central da fase — o
  servidor que quiser menos direitos deriva antes.
- **Caso "promovido" eliminado** — pins do braço `!tx_is_call`/
  RSI-salvo/copyout da forma antiga: `r_ipc_corr` ×2, `r_ipc_rev1`,
  `r_ipc_audit1` (deliver-leg census), `r_ulib_*` ×10 (copyout arm
  census 6→4 — uma única escrita serve as duas pernas —, RecvOutput
  write site, endpoint-gone leg, grown-copyout), `r_sys_audit1` ×2 +
  `r_sys_corr1` + `r_sys_rev1` (r14=0 write census — consolidado),
  `r28_4`, `r28_8` ×2 (reply_owed links / pending-consume arms),
  `r_rev_ipc_fase1` ×3 (incl. `defect_M_ipc1_rev2` — defect-evidence
  do shape antigo, fica vermelho por desenho), `r_i_rev2`
  (mark_dying one-hold body — a sweep é dentro do mesmo hold),
  `r_sch_corr`, `r_door_3`, `r_fp1` ×2 + `r_fp1_corr` +
  `r_fp_rev1` ×2 (o twin fastpath↔slowpath mudou de forma: o
  fastpath agora stampa `rsi=server_tid` — o subset partilhado
  mantém paridade; pins da forma antiga).
- **Error band / floor** — `LAPSE_BAND_FLOOR` re-apontado para
  `SYS_ERR_IPC_REPLY_LOST` (a nova mínima armada — a própria regra
  que os pins pedem): `r_corr_ipc_fase2`, `r_corr_exp_irq`,
  `r_d3_corr`, `r_exp_irq`, `r_ipc_fase2::anchors_nb_rows`,
  `r_shared_audit1` ×2, `r_shared_corr`, `r_shared_rev1` ×2,
  `r_vfs_*` ×2, `r_rev_ipc_fase2` ×2 (defect-evidence de MAX-21).
- **Doc-hash / manifest** — `body SYS_*` sha256s, texto da banda
  livre do contrato, census do freeze: `r36_7`, `r40_2` ×2,
  `r_class2_corr_rev1`, `r_class_rev1` ×2, `r_class_audit1`,
  `r_class_audit2`, `r_class2_corr*`, `r_w8_dma_bind_widen`,
  `r_ipc_fase1::anchors_abi` — todos cobertos pela emenda §8 +
  §13 record row + manifest rebake.

### (c) Cascata TEST_LOCK (~78)

Pins vermelhos que panicam **dentro** do `TEST_LOCK` global
poisonam-no para todos os testes seguintes na ordem de declaração
— mecânica do harness, não regressão. Verificado: amostras
`r_w5_sharedframe_nested`, `r_w3_sharedframe_2mib`, `r_exp_irq`
passam standalone e em pares com os pins vermelhos.

**Nenhum red não-classificado:** todo panic não-censal cita uma
forma revogada verbatim. O integrator re-aima censos + pins de
forma no merge (convenção TRACK-U).

## Gates

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
bash tools/check-abi-freeze.sh
cargo check -p veridian-kernel --target x86_64-unknown-none
cd /tmp && cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml
cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml --features loom
```

Tails verbatim no sidecar `kernel/logs/solo-integration/ipc-fase3.cmd.txt`.
PR base `wave1/integration`, branch `feat/ipc-fase3`, commits `ipc-fase3: ×N`.
