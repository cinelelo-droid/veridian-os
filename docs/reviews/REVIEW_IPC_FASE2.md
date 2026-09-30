# REVIEW-IPC-FASE2 — hostile independent review of lane `ipc-fase2`

Date: 2026-09-30. Branch `rev/ipc-fase2` off `origin/wave1/integration`
with `feat/ipc-fase2` merged in for review (impl tip `d3e28cfff`,
merge-base with `wave1/integration` = `b538af30e`; the fused tree also
carries `corr-exp-irq` — row-88 `SYS_IRQ_CONTROL` + the
`SYS_ERR_IRQ_*` band at `MAX-21..24` — the union is the reviewed
object). Review lane — findings filed, no code fixed (pin file + this
report + ledger row + sidecar + merge-resolution bookkeeping only).
Read-only on production files and on the lane's own files.

Lane under review: `feat/ipc-fase2` (PR #121) — IPC Fase 2 of the
evolution program: `SYS_NBSEND` (row 89) / `SYS_NBRECV` (row 90) —
non-blocking deliver-or-refuse variants of `SYS_SEND`/`SYS_RECV` with
the register maps verbatim (R15 unused — the row itself is the
zero-timeout) — plus the new typed refusal `SYS_ERR_IPC_WOULD_BLOCK`
claimed at `u64::MAX - 21`, the `LAPSE_BAND_FLOOR` re-point, the
`send_nb`/`receive_nb` endpoint twins sharing the rendezvous
consult-pop, the `ipc_endpoint_{send,recv}_nb_window_checked` doors,
the `WouldBlock` discriminants + `unreachable!` arms on the blocking
doors, `libveridian` wrappers, the `ipc-model` `NbAttempt`/`NbWouldBlock`
legs + I8 + loom, ADR `docs/adr/IPC-FASE2.md`, lane doc
`docs/tracku/IPC_FASE2.md`, sidecar
`kernel/logs/solo-integration/ipc-fase2.cmd.txt`, pins
`kernel/tests/r01a-host/src/r_ipc_fase2.rs`.

Verdict: **REVISE** — `0c/1M/1m/0n` (0 critical / 1 major / 1 minor /
0 notes). The mechanism is sound — the NB doors really do
deliver-or-refuse: the refuse arm writes nothing (no TCB stamp, no
queue node, no `reply_owed`), the register maps are verbatim, the
window veto is distinct from would-block, the refused-sender sweep is
preserved on NBRECV, the model's I8 and the loom legs pin the
atomicity, and the evidence is honestly labelled. The findings are a
wire-code collision with the fused `SYS_ERR_IRQ_*` band the
corrective leg owns, and a set of stale "row 88 parked" claims that
landed on a base where row 88 is armed.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC2-REV-1 | major | `shared/src/syscall_abi.rs` (~1048: `SYS_ERR_IPC_WOULD_BLOCK: u64 = u64::MAX - 21`, ~1053 `LAPSE_BAND_FLOOR`), `kernel/src/syscall/abi.rs` (~625 `SYS_ERR_IRQ_VECTOR`, ~648 `SYS_ERR_IPC_WOULD_BLOCK`), `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §2 (two `MAX-21` rows) | `SYS_ERR_IPC_WOULD_BLOCK = u64::MAX - 21` collides with the fused `SYS_ERR_IRQ_*` band — `SYS_ERR_IRQ_VECTOR` already owns `MAX-21` on this base (corr-exp-irq renumbered `MAX-20..23` → `MAX-21..24` under F-EXPIRQ-REV-1). Verified first-hand: at fused tip `SYS_ERR_IPC_WOULD_BLOCK == SYS_ERR_IRQ_VECTOR` (pin `rev_ipc2_rev1_collision_is_live_on_fused_tip` green — the alias is live), and the contract's error table now renders TWO `MAX-21` rows naming different refusals. A receiver reading `MAX-21` cannot distinguish "NB poll found no peer" from "IRQ vector outside 33..=151" — the lane's own "distinct from `SYS_ERR_IPC_TIMEOUT`" argument extends to `SYS_ERR_IRQ_VECTOR`. The `LAPSE_BAND_FLOOR` re-point is contested: the lane set it to `WOULD_BLOCK`, the merged base keeps `SYS_ERR_IRQ_BOUND`; neither resolves the band honestly without a renumber — re-point on the colliding code is a no-op alias (`is_lapse_word(MAX-21)` is already true via IRQ_BOUND), and keeping `IRQ_BOUND` while renumbering `WOULD_BLOCK` below the band silently flips `is_lapse_word(WOULD_BLOCK)` to false. The lane's own `anchors_nb_rows_error_and_lapse_floor` pin is red at fused tip on the floor leg — direct evidence the union is broken. | Renumber `SYS_ERR_IPC_WOULD_BLOCK` below the fused IRQ band — `MAX-25` is the next free code (band occupies `MAX-21..24`; `MAX-19`/`MAX-20` are `IPC_CANCELLED`/`IPC_NO_RECV_SLOTS` above the free tail) — and re-point `LAPSE_BAND_FLOOR` to it on the shared twin, keeping `is_lapse_word(WOULD_BLOCK)` true. Re-aim the contract error-table row + the deferred-ledger free band (`MAX-22+` → `MAX-26+`), the lane's floor pin, the manifest const row (rebake under a corr amendment marker), ADR/tracku text. Per F-EXPIRQ-REV-1 the newer lane yields. Expected-red pins `defect_M_ipc2_rev1_would_block_collides_irq_band`, `defect_M_ipc2_rev1_lapse_floor_must_follow_renumber`. |
| F-IPC2-REV-2 | minor | `kernel/tests/r01a-host/src/abi_gates.rs:95` (`PARKED_ROWS = [88]`), `kernel/tests/r01a-host/src/r_ipc_fase2.rs:506` (`"row 88 is parked — no const claims it"`), `docs/adr/IPC-FASE2.md` (row-88 ledger cell: "const não declarada neste branch"), `docs/tracku/IPC_FASE2.md` ("linha 88 parqueada"), `kernel/logs/solo-integration/ipc-fase2.cmd.txt` ("row 88 deliberadamente parked") | Stale row-88-parked claims land on a base where row 88 is armed. On the lane's base `SYS_IRQ_CONTROL` was a sibling-lane reservation and `PARKED_ROWS=[88]` honestly covered the density gap; on the fused base row 88 is allocated, so (a) the density gate now skips an ARMED row — benign today, a real squat hole if a future renumber frees/re-arms it; (b) the lane's own anchor pin asserts `!abi.contains("=88;")` and is RED on the fused tip — second leg of direct union-broken evidence alongside REV-1's floor leg; (c) the ADR/tracku/sidecar reservation text describes a state that no longer exists. | Remove `88` from `PARKED_ROWS`; re-aim the lane pin's row-88 assert, the ADR ledger cell, the tracku reservation row, and the sidecar text to name `SYS_IRQ_CONTROL` as the owner. Expected-red pin `defect_m_ipc2_rev2_parked_row_88_stale_claims`. |

## Axis dispositions (verified, not findings)

1. **Deliver-or-refuse is real.** `kernel/src/ipc/endpoint.rs`
   `send_nb`/`receive_nb` reproduce the blocking doors' consult —
   same dead-link splice, same `pop_recv`/`pop_send` peer capture —
   but the no-peer arm returns `WouldBlock` having written nothing:
   no `BlockedOn` stamp, no send/recv queue node, no deadline arm.
   Verified on the fused source and by the model's I8 (an
   `NbWouldBlock` event names a caller that is never blocked or
   queue-linked; `kernel/tests/ipc-model/src/explore.rs:310`).
2. **Register maps verbatim + R15 unused.** The `SYS_NBSEND`/
   `SYS_NBRECV` dispatch arms (`kernel/src/syscall/mod.rs` ~876, ~1290)
   carry rows 1/2's register maps field-for-field (RDI=ep cptr,
   RSI=msg/out ptr, RDX/R10/R9 as on SEND/RECV); R15 is not read —
   the row itself is the zero-timeout, no magic deadline value.
3. **WouldBlock maps typed on both doors.** `IpcSendOutcome::
   WouldBlock => return SYS_ERR_IPC_WOULD_BLOCK` (mod.rs ~996) and
   `ReceiveResult::WouldBlock => SYS_ERR_IPC_WOULD_BLOCK` (mod.rs
   ~1315); the reciprocal impossibility arms —
   `IpcSendOutcome::Blocked => unreachable!("non-blocking send
   reported Blocked")`, `ReceiveResult::Blocked`, and the blocking
   doors' `WouldBlock => unreachable!("blocking send/recv reported
   WouldBlock")` — are all present, keeping enum exhaustiveness
   honest on both directions.
4. **Window veto ≠ would-block.** `ipc_endpoint_send_nb_window_checked`
   peeks the head receiver and runs `ipc_recv_window_fits` under the
   same `CAP_SPACE` hold as the blocking door — a refused window
   answers `WindowRefused`/`SYS_ERR_IPC_NO_RECV_SLOTS`, not
   `WOULD_BLOCK`, with the queue untouched; `ipc_endpoint_recv_nb_
   window_checked` runs `ipc_skip_refused_senders` before
   `receive_nb`, preserving the refused-sender sweep.
5. **Fastpath untouched.** `kernel/src/arch/x86_64/syscall.rs` still
   compares only `rax,33`/`rax,34` — rows 89/90 resolve entirely on
   the slowpath, as documented.
6. **Reply leg confirmed unchanged.** `reply_owed.take()` +
   `BlockedOnReceive && reply_thread == Some(server)` revalidation →
   `u64::MAX` discard for dead/suspended clients — verified against
   the blocking REV-1 finding shape; Fase 2 added nothing to it.
7. **Model + loom coverage real.** `Action::NbAttempt`/
   `Event::NbWouldBlock`, I8 enforcement, and `nb_deliver`/
   `nb_recv_or_refuse` loom legs exercise the queue-hold atomicity;
   the lane's 13 host pins cover would-block TCB-intactness, verbatim
   delivery both directions, veto-distinctness, sweep order,
   dead-link resolution, retry-after-would-block, ABI/dispatch/
   fastpath/R15 anchors, reply-leg anchors.
8. **Evidence honest.** Sidecar gate tails reproduce (7715-test
   suite, abi-freeze PASS, kernel check clean, ipc-model 16+19 loom);
   the TRACK-U row, ADR, contract, and freeze amendment are all
   present and internally consistent *on the lane's own base* — the
   row-88 text is stale only through the merge (F-IPC2-REV-2), not
   fabricated.

## Scope note

The reviewed object is the union at fused tip. `PARKED_ROWS=[88]` was
deliberately kept over the merge (dropping it would mask the defect
and contradict the lane's own pins); `LAPSE_BAND_FLOOR` was resolved
to the merged base's `SYS_ERR_IRQ_BOUND` (the alternative — the lane's
re-point onto the colliding code — is a no-op alias). Both
resolutions preserve the defect verbatim for the corrective leg per
the read-only-review discipline; each is individually load-bearing
evidence for F-IPC2-REV-1/2. The manifest was re-baked at fused tip
under the §13 `merge-rev-ipc-fase2` amendment record (17 drifted rows
named); census cells re-derived live: 248 files / 160_049
`kernel/src` LoC / 635 unsafe / 141 asm.

## Corrective addendum — corr-ipc-fase2

Closed at `corr/ipc-fase2` (branched off the rev head — the rev
head already carried the `wave1/integration` merge, so the corr
merge was a no-op):

- **F-IPC2-REV-1 (M)** — CLOSED. `SYS_ERR_IPC_WOULD_BLOCK`
  renumbered `u64::MAX - 21` → `u64::MAX - 25` — the first free
  word below the fused `SYS_ERR_IRQ_*` band (`MAX-21..=24`,
  `SYS_ERR_IRQ_VECTOR` owns 21) — in both const twins, the
  contract error table, the ADR, the tracku doc, the lane sidecar
  and every pin/needle. `LAPSE_BAND_FLOOR` follows the new lowest
  armed refusal (`SYS_ERR_IRQ_BOUND` → `SYS_ERR_IPC_WOULD_BLOCK`),
  so the lapse class stays closed: `is_lapse_word(WOULD_BLOCK)` is
  true and `u64::MAX - 26` is the first free word below the band.
  `kernel/src/syscall/mod.rs` carries zero wire drift — the
  dispatch arms return the const by name. Freeze doc §2 census
  re-derived; §13 record row `corr-ipc-fase2` names every drifted
  manifest row; the manifest was re-baked via the gated
  `--amend` path.
- **F-IPC2-REV-2 (m)** — CLOSED. `PARKED_ROWS = [88]` removed from
  `abi_gates` (plain `enumerate` density check — the ipc-fase1
  row-85 convention); every row-88-parked claim re-aimed to the
  armed truth (row 88 armed by `SYS_IRQ_CONTROL`, A-EXP-IRQ-1,
  with rows 89/90 armed alongside).

`r_rev_ipc_fase2.rs` is byte-identical to the review head — the
two `defect_*` pins flip green through the re-aimed cells; the
live-collision-evidence pin asserting `WOULD_BLOCK == IRQ_VECTOR`
goes red by design (it pins the old shape), classified with the
other sibling census drift. Corr pin `r_corr_ipc_fase2.rs` +
TRACK-U END row + sidecar `corr-ipc-fase2.cmd.txt` + lane doc
`docs/tracku/CORR_IPC_FASE2.md` landed; suite + abi-freeze gate
tails in the sidecar.
