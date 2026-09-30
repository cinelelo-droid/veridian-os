# CORR lane: IPC Fase 1 corrective (rev-ipc-fase1)

Lane `corr/ipc-fase1`, base `rev/ipc-fase1` merged on top of
`wave1/integration` @ `96a39d3e5` (union convention — statement-unit
fusion + unique-skeleton pairing + hunk-scoped dedup), PR into
`wave1/integration`. Closes all seven findings of
`docs/reviews/REVIEW_IPC_FASE1.md` (**REVISE — 0c/2M/3m/2n**, review
PR #105 against the impl head @ `eabe49580`).

Production lane: the fix set lands in `kernel/src/cap/space.rs`,
`kernel/src/syscall/mod.rs`, `kernel/src/syscall/helpers.rs`,
`docs/adr/IPC-FASE1.md`, `shared/src/syscall_abi.rs`, and
`kernel/tests/r01a-host/src/r_ipc_fase1.rs` (+2 window-deposit legs).
Wire semantics unchanged — no new syscall surface, no frame layout
drift; the ipc-model crate + loom twin needed no new/renamed states.

## What landed

- **F-IPC1-REV-1 (M)** — `ipc_deposit_commit_leg` consulted the
  commit PEER's `tcb.ipc_buffer` on every arm, but the four
  receive-path arms pass `peer = popped sender` + `deposit_root =
  Some(receiver root)`: a buffered receiver's declared window was
  never consulted on popped-sender delivery, and a buffered sender's
  `recv_*` bytes resolved against the RECEIVER's root. Fixed: the
  leg carries a `window_phys` source — the wrappers call
  `ipc_deposit_owner_window_phys(deposit_root.is_some())`, which
  reads the DEPOSIT OWNER's binding: on `Some(root)` arms the owner
  is the *current* thread (the receive-path rule), fetched from
  `THREADS[current]` under `CAP_SPACE` *before* the leg's
  `THREADS[peer]` hold (no nested THREADS hold). Inside the leg the
  consult splits by `owner_is_peer`: `deposit_root = None` keeps the
  peer's own `tcb.ipc_buffer`; `Some` uses the carried owner phys —
  either way `read_recv_window` + `resolve_ipc_window` revalidate
  inside the same `CAP_SPACE -> THREADS[peer]` hold. Public wrapper
  signatures keep their six arguments, so the review corpus's direct
  calls and all impl-lane callers compile unedited.
- **F-IPC1-REV-2 (M)** — the reply leg's `if let
  DepositCommitError::WindowRefused` arm consumed `reply_owed` (the
  `.take()` upstream) without restoring it, while the generic arm
  restored it — the refused reply could never be re-attempted (ADR
  rule 6). Fixed: inside the WindowRefused arm,
  `scheduler::with_tcb_mut(server_idx, |tcb| { tcb.reply_owed =
  Some(tx_idx) })` restores the target before `return
  SYS_ERR_IPC_NO_RECV_SLOTS` — the generic arm's own shape.
- **F-IPC1-REV-3 (m)** — commit-time `WindowRefused` collapsed into
  `u64::MAX` catch-alls on the SYS_SEND deliver leg and the SYS_RECV
  leg. Fixed: both legs discriminate `Err(DepositCommitError::
  WindowRefused(err))` — SYS_SEND restores the popped receiver via
  `push_recv_front` and returns `SYS_ERR_IPC_NO_RECV_SLOTS`; SYS_RECV
  stamps the refused sender's `pending_send_error =
  Some(SYS_ERR_IPC_NO_RECV_SLOTS)` + unblocks it, and the refusing
  caller returns the typed error. `DepositCommitError::WindowRefused`
  now appears ≥4× in the flat `syscall/mod.rs`.
- **F-IPC1-REV-4 (m)** — `zero_buffer` was dead code and the ABI's
  "reserved must be zero on bind" contract unenforced. Fixed: the
  `SYS_TCB_SET_IPC_BUFFER` bind arm calls
  `crate::ipc::buffer::zero_buffer(bound.phys)` under the same bind
  hold, before `core::mem::replace` installs the binding — the
  `recv_*` window bytes are never stale user data at first consult.
- **F-IPC1-REV-5 (m)** — `ipc_copyout_mitigate` wrote the label to
  RSI; the frozen contract + ADR bind RDX. Fixed: `frame.rdx =
  message.info.label` (kernel/src/syscall/helpers.rs).
- **F-IPC1-REV-6 (n)** — `docs/adr/IPC-FASE1.md` (âmbito cell + rule
  1) and `shared/src/syscall_abi.rs` (SYS_TCB_SET_IPC_BUFFER doc
  comment) claimed a `FrameObject.ipc_buffer_ref_count` gate that
  does not exist. Both now name the shipped
  `any_ipc_buffer_binding` THREADS scan inside
  `free_frame_object`/`reclaim_pins` — the binding itself is the
  pin.
- **F-IPC1-REV-7 (n)** — zero host coverage of deposit THROUGH a
  declared window on the REV-1 locus. Fixed in `r_ipc_fase1.rs`:
  `recv_side_deposit_lands_through_the_owner_window` drives
  `ipc_deposit_and_commit` with `deposit_root = Some(receiver_root)`
  and the receiver installed as `CURRENT_THREAD_IDX`, asserting the
  cap lands at `recv_dest_cnode[recv_first_slot]` (not root
  freescan); `recv_side_deposit_window_refused_by_the_owner_window`
  asserts the same shape returns `WindowRefused` and deposits
  nothing when the owner's window is too short.

## Evidence

All 7 `defect_*` pins in `kernel/tests/r01a-host/src/r_rev_ipc_fase1.rs`
flip green with **zero edits** to the review file; the corr pin
`kernel/tests/r01a-host/src/r_corr_ipc_fase1.rs` re-locks each fixed
shape (9 tests) and is declared at lib.rs END with sorted MODS/ROWS
inserts. TRACK-U gained the `| corr-ipc-fase1 |` END row and the
impl/rev Evidence cells carry "(correction landed via corr-ipc-fase1)".
Review addendum lives in `docs/reviews/REVIEW_IPC_FASE1.md`; verbatim
gate tails in `kernel/logs/solo-integration/corr-ipc-fase1.cmd.txt`.

Merged-tip first-hand census: kernel/src **157,184** LoC / **248**
files; `kernel/src/cap/` **17,066**; `kernel/src/cap/space.rs`
**15,194**; TRACK-U rows **519**. Other lanes' census literals drift
at this head — integrator-owned expected-red, classified not chased.
