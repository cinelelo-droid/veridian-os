# rev-w25-audit-ipc-endpoint -- hostile re-verification of the IPC-endpoint audit

Lane `rev-w25-audit-ipc-endpoint`, branch `lane/rev-w25-audit-ipc-endpoint`,
cut from `wave1/integration` at `1f8316d0dee09829ee904d7822255e45bb6b0308`.
Record-only: zero kernel/src/shared/init/vmm_smoke/tools bytes authored.

## Chain under review

- Audit: `w25-audit-ipc-endpoint`, PR #743, merged at
  `a82fac43489d31ee0265f3986a3efa22c9d59f49` (parents `7a7fc467e` +
  `cd79f34e1`, the fuse). Audit doc `docs/audits/AUDIT-IPC-ENDPOINT-W1.md`;
  findings `docs/tracku/reviews/w25-ipc-endpoint.md` (F-IE-1..4); lane card
  `docs/tracku/AUDIT_IPC_ENDPOINT_W1.md`; pin `r_audit_ipc_endpoint.rs`
  (16 tests); evidence `kernel/logs/audit-ipc-endpoint/`; ledger rows
  AUDIT_FINDINGS :267-276.
- Successor admits: `w25-audit-merge-29` merged PR #744 at `093d9572b` --
  its chronological END appends (TRACK-U row + lib.rs END decl) displaced
  the audit pin's raw `lines().last()` bookkeeping asserts (F-IE-REV-1).
- Integrator heal `1f8316d0d` (the review cut): F-IE-1 OPEN ->
  `w25-fix-ipc-signal-wake`, F-IE-2/4 RULED, F-IE-3 OPEN record; family
  census re-anchors.

## VERDICT: CLEAN -- 0c / 0M / 0m / 1n

Every substantive claim re-derives at the merged tip. All five F-IE-1
sites carry the `..`-destructure-then-idx-only-unblock shape with the
generation in scope at resolve time; F-IE-2/3/4 mechanisms verified
verbatim; the claimed heals are the live state; the leg/site tables cover
surfaces (a)-(g) with no missed wake path; the records are honest. One
nit-class records finding (F-IE-REV-1): the audit pin's own `bookkeeping`
END asserts are the brittle raw `.last()` shape and are red at merged tip
-- the sidecar's "13 passed; 3 failed" own-module tail no longer
re-derives (12 green + 4 red live).

## Hostile method (nothing trusted)

- **Scope bridge:** kernel/src delta `a82fac434` -> `1f8316d0d` is EMPTY;
  every source claim transfers verbatim to the review cut.
  P2(`cd79f34e1`)->M name-only delta is EMPTY (zero integrator edits);
  the merge's 12 touched files are exactly the declared records surfaces
  (.gitignore, TRACK-U, docs x3, evidence x4, sidecar, lib.rs, pin).
- **F-IE-1 -- all five sites re-read at tip** (evidence fie1-sites.txt):
  - `syscall/abi.rs:1317` IRQ-drain BoundWaiter arm destructures
    `{ thread_idx: bound_idx, word: bound_word, .. }` -- the `..` drops
    `generation` -- stamps bits via idx-only `with_tcb_mut`, then
    `unblock_thread(bound_idx)`.
  - `syscall/abi.rs:1327` QueueWaiter arm: same shape, `..` then
    `with_tcb_mut` + `unblock_thread(thread_idx)`.
  - `interrupts.rs:852` fault-forward: `commit_pending_ipc(receiver_idx,
    p.generation, ...)` -- `p.generation` is literally in scope from
    `take_last_delivered()` -- then `unblock_thread(receiver_idx)`.
  - `space.rs:6517` domain-fault owner-signal BoundWaiter arm: `..` +
    `with_tcb_mut` + `unblock_thread(thread_idx)`.
  - `space.rs:6525` domain-fault QueueWaiter arm: same.
  Generation exists at resolve time on every site: `SignalDelivery::
  {Bound,Queue}Waiter` carry `generation` (space.rs:967; the variant's
  own doc says it is carried "so the post-lock write+wake revalidates
  (thread_idx, generation)" -- the check the `..` arms skip);
  `PoppedPeer.generation` (endpoint.rs:17) feeds :852; the gen-exact
  fix fns exist (`unblock_thread_if_generation` :3331,
  `with_tcb_mut_if_generation` :1915). The mechanism closes on all
  five sites -- severity (m) re-derives, not inflated.
- **F-IE-2 re-derived** (evidence fie2-3-4-sites.txt): 34
  `reply_owed = Some` writes (syscall/mod.rs 9, arch/syscall.rs 23,
  sched/mod.rs 2), zero `reply_owed.is_none()` guards tree-wide. The
  delivery arms (mod.rs:167 pair_pending_call, :1184/:1767/:5073/:5183/
  :5740/:6092, arch :647) overwrite an armed debt on a second CALL
  delivery. The mod.rs:577/:594 Refuse-leg sites are idempotent re-arms
  of the just-consumed same-idx debt -- counted in the census, correctly
  not charged as defect arms. Enumeration is precise; seL4-faithful
  (n) severity honest.
- **F-IE-3 re-derived:** `notification.rs` `signal()` (:403-410) returns
  `self.pop_wait().map(|peer| peer.idx)` (:407) -- generation dropped.
  Sole caller is the main.rs:1944 self-test `reuse_notification.
  signal(0xA5)` -- dead on doors, "latent" honest. The gen-exact sibling
  `signal_and_consume` (:452) carries `generation: peer.generation`.
- **F-IE-4 re-derived:** `signal_reclaim_thread` space.rs:1615
  `unblock_thread(idx)` idx-only; the reclaim thread is spawned via
  `create_kernel_thread` (:1819, no cap minted) and `RECLAIM_THREAD_IDX`
  (:1192) is a static, so the slot-enumerating `destroy_cspace` sweep
  (matches by cap-derived vspace/cspace) cannot free and reincarnate its
  slot. "safe-by-lifecycle" RULED verdict holds.
- **Gate claims re-run** (evidence gate-rerun.txt): `--lib
  r_audit_ipc_endpoint` at merged tip yields "12 passed; 4 failed". The
  three declared expected-red `defect_ie1_*` pins fail asserting HEALED
  states ("F-IE-1 healed: ... gen-checked") -- correct convention, they
  assert defect-free shapes and are red only because the defects live.
  The fourth red is `bookkeeping`: raw `lines().last()` END asserts
  displaced by merge-29's admits. The sidecar's "13 passed; 3 failed"
  was verbatim-true at lane head `290aa6f95`; it does not re-derive at
  merged tip.
- **Heals spot-check** (strongest claim): door consumers
  syscall/mod.rs:3808-3845 pair `with_tcb_mut_if_generation` with
  `unblock_thread_if_generation(thread_idx, generation)` -- the
  F-IPC-1/F-TCB-DEEP-1 generation-exact write+wake heal holds at merged
  tip; F-SYS2-1/F-SYS2-5 attributions verified in-place
  (scheduler.rs:3331/:3343 comments).
- **Census re-derivations** (evidence census-rederived.txt; all match):
  idx-only `crate::sched::scheduler::unblock_thread(` = 6 (abi 2,
  interrupts 1, space 3) == IDX_ONLY_WAKE_CENSUS; `.blocked_on = ` = 16
  (endpoint 12, notification 3, scheduler 1) + the disclosed
  notification.rs:218 wrapped bind; `unblock_thread_if_generation(` =
  syscall/mod.rs 23 + scheduler.rs 3; `unblock_thread_if_pending_
  send_error(` = mod.rs 4; `reply_owed = Some` = 34; zero is_none guards.
- **Coverage honesty:** every `unblock_thread(` call site in kernel/src
  is among the six enumerated; the wake-fn enumeration (unblock_thread
  + its two gen-exact forms, wake_reply_waiters_of :3185,
  wake_with_object_destroyed :3238, commit_pending_ipc :3267,
  resume_thread :3782) is complete -- the arch/syscall.rs `state =
  Ready` fastpath flips are in-hold edits, not the deferred idx-only
  class, correctly excluded. Surfaces (a) blocked_on writes 16+wrapped,
  (b) commit->effect pairs, (c) badge, (d) destroy drain, (e)
  pending_send_error admit gate, (f) lock order, (g) reply-slot are all
  covered by the leg/site tables. No missed IPC wake path of the same
  class.
- **Records honesty** (evidence records-verified.txt): TRACK-U
  `| audit-ipc-endpoint |` row present and honest; lib.rs x3 admits
  correctly seated (MODS :11569, ROWS :12949, END decl with lane
  comment); .gitignore brace + unbraced-twin negations all present;
  evidence dir's 4 files all live-true; AUDIT_FINDINGS F-IE-1..4 rows
  carry honest attributions.

## Findings

- **F-IE-REV-1 (n)** -- ambient verbatim-admit drift: the audit pin's
  `bookkeeping` test asserts TRACK-U's literal last row is
  `| audit-ipc-endpoint |` and lib.rs's literal last line is
  `pub mod r_audit_ipc_endpoint;` (raw `tr.lines().last()` /
  `lib.lines().last()`, no `successor_admits` hatch -- pin :544/:552).
  Merge-29's chronological END appends (PR #744, `093d9572b`) displaced
  both; at merged tip the pin fails `left: Some(false)` and own-module
  reads 12 green + 4 red, not the sidecar's 13 + 3. Integrator-owned
  heal class -- the same ambient verbatim-admit-drift charged as
  F-AM28-2/F-AM29-2. Sibling audit pins split on the shape:
  `r_audit_door2` and `r_audit_merge28_w1` carry the `successor_admits`
  hatch; `r_audit_merge29_w1` uses the same raw form. Pin
  `defect_n_ierev1_audit_bookkeeping_end_asserts` asserts the corrected
  state (red until an integrator heal hatches or re-anchors the two
  asserts).

## Residuals

- The raw END-assert is a living convention (merge-29 authored the same
  shape after) -- the displacement is chronological, not an audit error
  in substance; severity stays (n).
- F-IE-1 remains a live (m) defect owned by `w25-fix-ipc-signal-wake`
  per the ledger -- this review verified the mechanism on all five
  sites; it did not re-litigate severity.
- `Notification::signal`'s dead-on-doors status rests on the main.rs
  self-test staying the sole caller; a future door call into `signal()`
  inherits the generation drop.

## Pins

`kernel/tests/r01a-host/src/r_rev_w25_audit_ipc_endpoint.rs` -- 12 green
re-derivation/bookkeeping pins + 1 expected-red `defect_n_ierev1*` pin
asserting the corrected state (red until the integrator heals the
displaced END asserts). TRACK-U END row `| audit-ipc-endpoint-rev |`
(pair-adjacent to the impl row); lib.rs x3 (sorted MODS + pair-adjacent
ROWS + END decl). Gates, verbatim tails, paired-suite attribution
and evidence pointers live in
`kernel/logs/solo-integration/rev-w25-audit-ipc-endpoint.cmd.txt` +
`kernel/logs/rev-w25-audit-ipc-endpoint/`.
