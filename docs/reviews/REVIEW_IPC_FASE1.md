# REVIEW-IPC-FASE1 — hostile independent review of lane `ipc-fase1`

Date: 2026-09-29. Branch `rev/ipc-fase1` off `feat/ipc-fase1` (head
`eabe49580`, merge-base with `wave1/integration` = `71605ea2`). Review
lane — findings filed, no code fixed (pin file + this report + ledger
row + sidecar only). Read-only on production files and on the lane's
own files.

Lane under review: `feat/ipc-fase1` (PR #102) — IPC Fase 1 of the
evolution program: the per-TCB IPC buffer (`IpcBufferAbi`, 512 B) +
the explicit receive window, under decision A
(`SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20`) with the seven binding
rules. `SYS_TCB_SET_IPC_BUFFER` (row 86) binds a page-sized Frame
(Frame+READ|WRITE, live, ≥12 bits) to a TCB (Tcb+WRITE, bound +
isolation-resolved; refuses while the target is IPC-blocked); kernel
access runs ONLY through `phys` via the direct map — the recorded
user vaddr is never dereferenced, making the output copyout
infallible by construction. The binding IS the frame's reclaim pin —
`any_ipc_buffer_binding` sweeps THREADS inside `free_frame_object`.
HYBRID semantics: a buffered receiver gets the pre-pop window veto
(deposit through the declared window, infallible out-block); an
unbuffered receiver keeps the legacy path (free-scan ≥16, R14
copyout, COPYOUT mitigation). The veto is FUSED to the pop inside one
`CAP_SPACE` hold — peek-consult-pop atomic: a top receiver whose
window can't hold the sender's caps → `WindowRefused`, the receiver
never popped/requeued/skipped (rules 1–2); the receive sweep evicts
blocked senders and stamps `pending_send_error` (rule 3 — RECV never
errors because of a sender); a `SYS_CALL` client gets the typed error
without entering `BlockedOnReply` (rule 5); a refused reply leg
returns `SYS_ERR_IPC_NO_RECV_SLOTS` immediately, the reply target
not consumed, `SYS_REPLY_RECV` never entering the receive (rule 6).
Commit-time window revalidation under the same hold that protects
the deposit (empty slots, live CNode, valid CDT). The legacy COPYOUT
mitigation returns label/badge/cap_count/first_slot in registers.
R8/R12 rows deprecated with an explicit removal date (end of Fase 3).
Model: I7 (a window failure never alters the receiver's queue or
CSpace) + directed interleavings (receiver timeout racing the
veto, both orders) + loom twin extended.

Verdict: **REVISE** — `0c/2M/3m/2n` (0 critical / 2 major / 3 minor /
2 notes).

Every claim was independently re-derived at source AND re-executed on
the host model: the bind door's gate battery, the fused checked ops,
the sweep, the deposit leg, the reclaim funnel, the envelope/mitigate
helpers, the fastpath bails, the error-table/manifest surface, the
model's SetWindow/veto/sweep/reply legs, and the loom twin — all
re-read and re-run first-hand in this worktree (host suite at the
feat head: 7446/79/19 — the lane's 14 `r_ipc_fase1` pins green;
failures are census-literal drift + `HARNESS_TEST_LOCK` poison
collateral, decomposed in the sidecar). All gates pass; the defects
are a wiring inversion on the receive path plus collateral — not a
broken invariant on the surfaces the lane's pins reach (which is
exactly how they shipped: see F-IPC1-REV-7).

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-IPC1-REV-1 | major | `kernel/src/cap/space.rs` `ipc_deposit_commit_leg`'s slot plan — `tcb.ipc_buffer` where `tcb = THREADS[peer_idx]` — vs `kernel/src/syscall/mod.rs` the SYS_RECV commit site and the three SYS_REPLY_RECV receive legs (all pass `peer = popped sender`, `deposit_root = Some(receiver/server root)`) | The leg's window consult reads the commit PEER's binding, but the receive-path call sites name the popped SENDER as peer while depositing into the RECEIVER's root — the window consulted is never the receiver's. Reachable consequences, all first-hand: (a) **Buffered receiver + any sender**: `slot_plan` consults `tcb.ipc_buffer` of the SENDER — unbuffered senders get `None` → `FreeScan` — the receiver's declared `recv_dest_cnode`/`recv_first_slot`/`recv_slot_count` is never consulted for placement on ANY popped-sender delivery; caps land at the receiver's ROOT free-scan (≥16) and `cap_slots` report root indices. The phase's central deposit-through-window semantics exist only on the send-side delivery arms (peer = receiver — the one shape where the consult is correct, re-verified: a declared window does govern those deposits). (b) **Buffered sender + any receiver**: the sender's `recv_*` fields — arbitrary user bytes, never zeroed on bind (F-IPC1-REV-4) — are resolved against the RECEIVER's root at commit: a crafted `(dest_cptr, first_slot, slot_count)` steers the sender's caps into any insert-writable CNode of the receiver's space with enough empty slots (bounded by the receiver's own insert-authority + empty-slot gates); a non-resolving one returns `WindowRefused` at the COMMIT — unreachable per spec on this path — which collapses to `u64::MAX` and the receiver's syscall errors because of a sender's buffer state (the rule-3 break, plus the untyped stamp, F-IPC1-REV-3). (c) The spec's commit-time revalidation (empty slots, live CNode, valid CDT, under the same hold as the deposit) is exercised on the wrong party's window on this path — the receiver's declared window is never revalidated at all. The send-side discipline is verified sound (peer = receiver there): the defect is the slot plan sourcing the window off the peer instead of the deposit owner. | Split the window consult from the peer's binding: carry the deposit owner's window into the leg (a `window` source resolved against the receiver — `deposit_root` owner — not `tcb.ipc_buffer` of the peer); the receive-path sites keep passing the sender as the revalidation peer. Expected-red pin `defect_M_ipc1_rev1_recv_deposit_consults_receiver_window`. |
| F-IPC1-REV-2 | major | `kernel/src/syscall/mod.rs` — the reply-leg commit's `if let DepositCommitError::WindowRefused(err) = err` arm returns `SYS_ERR_IPC_NO_RECV_SLOTS` (comment: "the owed binding stays consumed") | The reply-leg WindowRefused arm consumes `reply_owed` upstream (`.take()` before the deposit leg) and never restores it — the generic error arm immediately below DOES restore `reply_owed = Some(tx_idx)`, so the asymmetry is in-tree. Direct contradiction of the ratified ADR (rule 6: "restaura reply_owed") and of the shipped model — `reply_deliver` consults the window FIRST and returns before touching the owed binding ("the reply target is NOT consumed (reply_owed stands)"), which the lane's own directed test asserts (`threads[server].reply_owed == Some(client)` after `ReplyRefused`). Consequence: the server's reply authority is destroyed mid-flight — a retry of `SYS_REPLY_RECV` has no owed binding and replies cannot flow; the client stays reply-waiting on a channel that can never deliver until its own timeout resolves it. The refusal itself is reachable: the consult and the commit are separate `CAP_SPACE` acquisitions and the buffer bytes are user-writable. | Restore `reply_owed = Some(tx_idx)` inside the WindowRefused arm before the typed return (the generic arm's own shape). Expected-red pin `defect_M_ipc1_rev2_reply_refusal_restores_reply_owed`. |
| F-IPC1-REV-3 | minor | `kernel/src/syscall/mod.rs` — the SYS_SEND commit `Err(err)` catch-all (push_recv_front + `return u64::MAX`) and the SYS_RECV commit catch-all (`pending_send_error = Some(u64::MAX)` + receiver returns MAX) vs the CALL (`DepositCommitError::WindowRefused => SYS_ERR_IPC_NO_RECV_SLOTS`) and REPLY arms | The phase spec binds "every new error typed" — but commit-time `WindowRefused` collapses to the generic `u64::MAX` on the send/receive legs: only two arms discriminate the variant (`DepositCommitError::WindowRefused` appears twice in the file). Reachable on this head: the consult and the commit are separate `CAP_SPACE` acquisitions, and the window bytes live in a user-writable shared frame (or the dest CNode mutates under a co-root thread) between the two holds — and on this head the REV-1 miswiring reaches the same arm via a crafted sender buffer. A sender refused at commit reads a generic failure where the contract names `SYS_ERR_IPC_NO_RECV_SLOTS`; the receiver's RECV errors `u64::MAX` — itself a rule-3 break under the REV-1 reachability. | Discriminate `WindowRefused` at the send/receive commit sites (stamp the typed error on the refused sender / return it to the refusing caller) — the CALL/REPLY arms' own shape. Expected-red pin `defect_m_ipc1_rev3_commit_window_refusal_is_typed`. |
| F-IPC1-REV-4 | minor | `kernel/src/syscall/mod.rs` — the `SYS_TCB_SET_IPC_BUFFER` bind arm (`core::mem::replace(&mut tcb.ipc_buffer, binding)`) vs `kernel/src/ipc/buffer.rs` `zero_buffer` + `shared/src/syscall_abi.rs` (`reserved`: "must be zero on bind") | The scrub helper exists and is never called — `zero_buffer` has zero call sites. The bind replaces the binding without zeroing the frame, so the ABI's "reserved must be zero on bind" contract is unenforced and a bound buffer's `recv_*` fields are arbitrary user bytes at the moment they are first consulted as a window declaration. On this head it is the REV-1 poison source (a sender steers the receiver's root resolve with crafted bytes); post-REV-1 it still leaves the receiver's own declared window as leftover user bytes accepted without any zero-baseline. | Invoke `zero_buffer` (or equivalent) on the bind path before/with the replace, and/or validate `reserved == 0` at bind. Expected-red pin `defect_m_ipc1_rev4_bind_scrubs_the_buffer`. |
| F-IPC1-REV-5 | minor | `kernel/src/syscall/helpers.rs` `ipc_copyout_mitigate` — `frame.rsi = message.info.label` — vs the frozen contract's mitigation table + `docs/adr/IPC-FASE1.md` ("RDX=label, RDI=badge, R9=cap_count, R12=first_slot") | The mitigation writes the label to RSI; the normative surface binds RDX for the label (RDX/RDI/R9/R12 — the lane doc's "RDI/RSI" cell follows the code, but the contract is the ABI authority and the ADR says RDX too). A receiver doing per-contract cleanup reads RDX and gets garbage — the register it expects was never written (RSI stays the badge-era convention: `frame.rdi = badge` is correct per the table, `rsi` is the wrong label slot). | Move the label write to `frame.rdx` in `ipc_copyout_mitigate` (and keep the doc cells aligned). Expected-red pin `defect_m_ipc1_rev5_mitigate_writes_label_to_rdx`. |
| F-IPC1-REV-6 | note | `docs/adr/IPC-FASE1.md` (intro + §7 mechanism claim) + `shared/src/syscall_abi.rs` row-86 doc comment | Both docs claim a `FrameObject.ipc_buffer_ref_count` field pinning the frame ("impede free_frame_object" / "pinned until unbind"). The field does not exist — the shipped pin is the `any_ipc_buffer_binding` THREADS scan consulted inside `free_frame_object` after the translation unmap (verified: the only scan key is the binding's `frame_ref`). The lane doc elsewhere correctly documents the refcount rejection (+96 KB `CapabilitySpace` blowout) — the ADR/ABI claims predate the redesign and were never re-aimed. | Rewrite the claims to name `any_ipc_buffer_binding` (the THREADS scan) as the reclaim gate. Expected-red pin `defect_n_ipc1_rev6_refcount_claims_removed`. |
| F-IPC1-REV-7 | note | `kernel/tests/r01a-host/src/r_ipc_fase1.rs` (14 tests) | The lane's pin corpus never exercises a deposit THROUGH a declared window — the `Window` slot plan, `resolve_ipc_window`'s window arm inside the commit leg, and all four receive-path consults carry zero behavioral coverage. Every behavioral pin stops at the veto/sweep/revalidation surface (`ipc_recv_window_fits` is asserted directly; the downstream deposit that consumes it is not) — the REV-1 inversion shipped underneath exactly that gap: no test lands a cap at `recv_first_slot` or reads back `out_cap_slots` against a declared window. | Add a deposit-through-window pin driving `ipc_deposit_and_commit` (or the slot plan) against a declared window and asserting the landing slot — receive-side coverage post-REV-1. Expected-red pin `defect_n_ipc1_rev7_window_deposit_is_pinned`. |

## Axis dispositions (verified, not findings)

1. **Phys-only kernel access — verbatim.** `kernel/src/ipc/buffer.rs`
   resolves every access through `buffer_ptr(phys)` → `phys.to_virt()`
   (the cfg(test) registry only swaps the pointer source); the
   recorded `user_vaddr` appears only as the binding's stored field —
   no deref path exists anywhere in the file. The frame-resolve
   battery (`resolve_ipc_buffer_frame`: Frame + READ|WRITE + live +
   `size_bits() < 12` refusal) is the spec's page-sized-live-Frame
   gate; the TCB door enforces Tcb+WRITE + bound + isolation +
   `blocked_on.is_some()` refusal, and `delete_thread` clears
   `ipc_buffer`.
2. **The binding IS the reclaim pin — verified end-to-end.**
   `any_ipc_buffer_binding` sweeps live TCBs by `frame_ref`;
   `free_frame_object` consults it after `unmap_frame_translations`
   and refuses `PinReason::IpcBuffer`. Re-executed on the harness:
   bound → pinned, second binder → still pinned, last unbind →
   unpinned. (The ADR/ABI refcount prose is wrong prose, not wrong
   code — F-IPC1-REV-6.)
3. **Fused consult+pop under one hold — verified.** All five checked
   ops (`send_window_checked`, `call_pop_checked`,
   `recv_window_checked`, `pop_send_window_checked`,
   `ipc_skip_refused_senders`) run peek→fit→pop inside a single
   `CAP_SPACE` acquisition; the peek mirrors exist on both cfg
   twins. Rules 1–2 re-executed: a refused cap send reports
   `WindowRefused`, the head receiver stays queued (peek still
   returns it), a cap-free send then delivers — no popping, no
   requeue, no skipping.
4. **The sweep consults the RECEIVER correctly.** `ipc_recv_window_fits`
   keys `with_tcb_mut(receiver_idx, …)` + the receiver's `cspace_root` —
   the fit check itself is receiver-keyed (the REV-1 inversion is
   confined to the deposit leg's slot plan, which reads the peer's
   binding). Rule 3 re-executed: the sweep evicts a cap-carrying
   blocked sender against a windowless-buffered receiver, stamps
   `pending_send_error = SYS_ERR_IPC_NO_RECV_SLOTS`, and serves the
   next sender; the unbuffered receiver sweeps nothing.
5. **Rule 5 — CALL never enters the reply wait.** The checked pop
   refuses before `reply_owed`/`blocked_on` writes (the
   `WindowRefused` marker precedes every reply-wait mutation in the
   arm); the fastpath's bound-caller bail + the r9/r10-cap refusal
   keep the buffered case on the checked path. Re-executed: refused
   call → `WindowRefused`, receiver stays head; cap-free call →
   `Popped`.
6. **Commit-time revalidation exists and is thorough — on the send
   path.** `resolve_ipc_window` refuses dead dest caps, occupied
   slots, and short windows (re-executed against live CNodes);
   `slot_count >= count`, `first_slot` overflow-checked, insert
   authority + empty-slot discipline per slot. Reached through the
   deposit leg — which is the REV-1 locus on the receive path.
7. **Typed error + contract surface — present.**
   `SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20` in both ABI twins, the
   lapse-band floor re-pointed onto it, the contract error table row
   + row-86 wording + `IpcBufferAbi` + the deprecated-with-buffer
   wording all present; the manifest carries the const/arm/body/tail
   rows + `arms = 84`/`members = 86` + the §13 amendment —
   `check-abi-freeze.sh` PASS first-hand (24 manifest-touching
   transitions amendment-covered; frozen surface identical). The
   untyped commit-legs gap is F-IPC1-REV-3.
8. **Envelope + fastpath bails — sound.** `read_send_words`/
   `read_send_cptrs`/`write_output` helpers wired through
   `binding.phys` on SEND/CALL/REPLY_RECV (counts still from
   r9/r10 — R8/R12 ignored on the buffered path as spec'd); the
   mitigate writes badge/count/first_slot in registers (the label
   register is F-IPC1-REV-5). Three fastpath bails — bound CALL
   receiver, bound server before `reply_owed.take()`, bound client
   with restore — are complete: a bound caller with zero extra caps
   is harmless (payload register-carried either way), and cap
   carries are refused by the r9/r10 gate before any bail consult.
9. **Model + loom — updated, honest, and green.** `window:
   Option<u8>` (None = unbuffered HYBRID, Some(0) = windowless
   buffered), `SetWindow` gated on Ready+no-bound-wait+no-in-flight
   (the bind-refuses-blocked shape), `window_fits(receiver, caps)`,
   the send veto arm (`WindowRefused` event + `Erred` terminal, no
   pop), the recv sweep (`pending_err` + `ErrorWake`), `reply_deliver`
   consulting the caller's window FIRST — all verified and
   re-driven; I7's audit + the two directed timeout×veto orders run
   in this worktree (8/8+1; loom twin 10/10+1 with the
   `loom_window_veto_never_alters_queue` invariant + refused counter).
   The model's reply-leg shape is the REV-2 counter-evidence.
10. **No existing invariant weakened.** Generation/queue/commit/
    `ipc_block_seq` machinery untouched: the commit leg still
    revalidates (idx, generation, expected_state, ipc_timed_out)
    before plan/deposit/commit and disarms `ipc_deadline` at the end;
    `pending_send_error` is consumed exactly once by the refused
    sender's own resume; the refused-sender Erred record never
    queues (I7 re-verified on the model).

## Gates re-executed first-hand (this worktree, `rev/ipc-fase1` @ `eabe49580` + this review's files)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=$HOME/repos/veridian-os cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` → `7446 passed; 79 failed; 19 ignored` at the feat head (before this review's pins). The lane's own 14 `r_ipc_fase1` tests all green; the 79 decompose as sibling `rows, N`/census-literal drift plus `HARNESS_TEST_LOCK` `PoisonError` collateral — the suite is order-fragile by construction; zero behavioral failures attributable to the lane.
- `bash tools/check-abi-freeze.sh` → PASS: all 24 manifest-touching transitions amendment-covered; frozen surface identical to committed manifest.
- `cargo check -p veridian-kernel --target x86_64-unknown-none` → Finished (warnings only — 548, pre-existing).
- `cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml` → 8 passed, 1 ignored (`bounded_exploration_finds_no_invariant_violations` included).
- `cd /tmp && RUSTFLAGS="--cfg loom" cargo test --manifest-path kernel/tests/ipc-model/Cargo.toml --features loom` → 10 passed, 1 ignored (run from outside the repo tree — `.cargo/config.toml`'s build-std is CWD-inherited; `cd /tmp` is load-bearing, duplicate-lang-item E0152 otherwise).
- This lane's own pins land expected-red per convention: the
  `r_ipc_fase1` `bookkeeping` END-row assert drifts +1 (review-lane
  convention — not re-aimed, documented in the sidecar). Full suite
  at the rev head recorded in the sidecar; the 7 `defect_*` pins are
  expected-red asserts of the FIXED shape.

## Corrective scope (for `corr/ipc-fase1`)

F-IPC1-REV-1 carries the phase's central fix: source the window from
the deposit owner (the receiver whose root takes the caps), keep the
commit peer as the revalidation subject only; then F-IPC1-REV-2/3/4/5
land locally (restore `reply_owed`, type the commit refusals, scrub
on bind, RDX label), and F-IPC1-REV-6/7 close the doc claims and the
coverage gap. All seven `defect_*` pins assert the fixed shape and
flip green with zero edits at a correct corr.

## Corrective addendum — `corr/ipc-fase1` (`corr-ipc-fase1`)

All seven findings Closed at the corr head (`rev/ipc-fase1` ∪
`wave1/integration` @ `96a39d3e5`, union-resolved). Zero edits to the
`defect_*` pins — each asserts its fixed shape and is green.

| Finding | Disposition | Fix landed |
| --- | --- | --- |
| F-IPC1-REV-1 (M) | **Closed** | `ipc_deposit_commit_leg` carries a `window_phys` source resolved by the wrappers via `ipc_deposit_owner_window_phys` — the DEPOSIT OWNER's binding (the current thread on the `Some(root)` receive arms) fetched under `CAP_SPACE` before the leg's `THREADS[peer]` hold; the leg consults owner-vs-peer by `owner_is_peer` and re-reads + revalidates the window in the same hold. Public 6-arg signatures unchanged. |
| F-IPC1-REV-2 (M) | **Closed** | The reply leg's `WindowRefused` arm restores `reply_owed = Some(tx_idx)` via `with_tcb_mut(server_idx, ...)` before `return SYS_ERR_IPC_NO_RECV_SLOTS` — the reply target is not consumed (rule 6). |
| F-IPC1-REV-3 (m) | **Closed** | Commit-time `WindowRefused` discriminated on the SYS_SEND deliver leg (receiver re-queued via `push_recv_front`, caller returns `SYS_ERR_IPC_NO_RECV_SLOTS`) and the SYS_RECV leg (refused sender stamped `pending_send_error = Some(SYS_ERR_IPC_NO_RECV_SLOTS)` + unblocked, caller returns the typed error). |
| F-IPC1-REV-4 (m) | **Closed** | The `SYS_TCB_SET_IPC_BUFFER` bind arm calls `ipc::buffer::zero_buffer(bound.phys)` under the same hold before `mem::replace` installs the binding — the `recv_*` window bytes are never stale user data at first consult. |
| F-IPC1-REV-5 (m) | **Closed** | `ipc_copyout_mitigate` writes `frame.rdx = message.info.label` — the register the contract + ADR bind. |
| F-IPC1-REV-6 (n) | **Closed** | `docs/adr/IPC-FASE1.md` + `shared/src/syscall_abi.rs` now name `any_ipc_buffer_binding` (the THREADS binding scan inside `free_frame_object`/`reclaim_pins`) as the reclaim gate; zero `ipc_buffer_ref_count` claims remain. |
| F-IPC1-REV-7 (n) | **Closed** | `r_ipc_fase1.rs` gains `recv_side_deposit_lands_through_the_owner_window` + `recv_side_deposit_window_refused_by_the_owner_window` — `ipc_deposit_and_commit` driven on the `Some(receiver_root)` owner shape (receiver = current) asserts the declared landing slot and the `WindowRefused` refusal. |

Wire semantics unchanged (no new syscall surface, no frame layout
drift): the ADR + contract keep their normative text; the ipc-model
crate + loom twin needed no new/renamed states.
