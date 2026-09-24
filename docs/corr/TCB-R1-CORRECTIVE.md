# TCB-R1 Corrective — REV-TCB-1 findings

Lane: `tcb-r1-corr` · branch `corr/tcb-r1` · cut from `hoplite/parion-f1e092d0`
tip `11423210` (the tcb-rev-1 merge-fix union). Anchors re-derived at
that tip.

Convention: one commit `corr tcb-r1-corr: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses the existing `&'static str` convention; no new wire
code needed); host pins in `kernel/tests/r01a-host/src/r_tcb_r1_corr.rs`
(+`pub mod r_tcb_r1_corr;` at lib.rs END) and `r_tcb_corr`/`r_tcb_rev1`
pins re-aimed at equal-or-greater strength where they asserted pre-fix
truth. TCG-only evidence.

## Dispositions

| finding | verdict | pre anchor (review tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-TCB-REV-1-1 (M) | **FIXED** | `reschedule_current_inner` demote arm re-queued `Running → Ready` with no `dying` consult (`scheduler.rs` :1927-1956) | `scheduler.rs` :1961-1963 | The demote arm consults `entry.tcb.dying` **before** the re-queue: a marked current is parked `entry.tcb.state = ThreadState::Inactive` — the exact shape the reaper's probe collects (`Some(entry) if entry.tcb.dying && entry.tcb.state == ThreadState::Inactive` :4732) — and `state_is_running` stays false, so neither the same-CPU `push_ready_back_inner` nor the migration handoff runs for it; the pass drains the mailbox, picks, and switches away exactly as an ordinary exit-park does (`do_switch_inner` stamps `switch_out_pending`, `clear_last_switched_out` clears it, the sweep's probe fires). A `dying` current can no longer produce `dying && Ready`: never picked (`pick_next_inner`'s `!dying` :1896), never in `block_current`'s blockable set, never deletable under the committed-exit gate. `block_current(Inactive)` remains the backstop for the no-IRQ path (`s == state` admits the already-Inactive thread). |
| F-TCB-REV-1-2 (m) | **FIXED** | `set_affinity`/`migrate_thread_core` re-checked `expected_gen` in probe holds; mutation holds skipped it (`begin_remote_migration` took no `expected_generation`) | `scheduler.rs` :1131 sig, :1162-1166 recheck; :3359-3365/:3432-3438/:3467-3473 set_affinity holds; :3529 call; :4991 call | `begin_remote_migration` gains `expected_generation: Option<u64>` and re-checks `entry.tcb.generation != expected_gen` **inside** its THREADS mutation hold, before the candidate tuple — the docstrings' "checked inside the mutation hold" is now true. `set_affinity`'s three mutation holds (Ready-migrate arm :3359 hold, direct-write arm :3432 hold, same-CPU arm :3467 hold) each gained the same re-check — the ensure_fpu_saved/second-acquisition window between probe and mutation can no longer carry a recycled slot's occupant. All four begin callers forward an incarnation witness: `migrate_thread_core` and `set_affinity` pass `expected_generation`, the demote handoff passes `Some(incumbent_gen)` captured under the same hold that validated the arm, the steal path captures `candidate_gen` inside its `Ready && !migrating && !dying && mask` filter and passes `Some(stolen_gen)`. |
| F-TCB-REV-1-3 (n) | **DOCUMENTED-INERT** | ungated unblock-shape arms: IPC-timeout sweep :2382/:2408; fastpath reply legs `syscall.rs` :917/:948 (+pushes :939/:1003); `request_current_thread_migration` :3582 | unchanged — disposition recorded | The arms keep the reviewed shape; the gate class is closed by the `dying` write census, not by new consults. `dying && BlockedOn*` exists only inside a delete's transient mark→gate window, and the marking delete always resolves it: it either erases the occupant (any state) or refuses and restores `was_dying \|\| pending_exit_committed` — in which case the woken/re-enabled thread is a *live* waiter whose delivered reply or elapsed deadline legitimately stands. Gating the wake instead would strand exactly that live waiter: a refused delete would leave a popped-out-of-queue `BlockedOn*` thread whose reply/timeout was already consumed — a new lost-wake wedge in place of a provably inert arm. `request_current_thread_migration` writes only `pending_migration_target` (self-only, gen+Running-shaped already): a committed-dying current never reaches userspace to invoke it, and a transiently-marked one is now parked `Inactive` by the demote consult before the target is consumed. |
| F-TCB-REV-1-4 (n) | **FIXED** | `teardown_booted_component` bare-`None` residual; "14 held guards" vs mechanical 11; 8/6/0 census unpinned | `consumer.rs` :674 unchanged — disposition recorded; `r_tcb_r1_corr::dying_write_census_8_6_0` | (a) `teardown_booted_component`'s `delete_thread(booted.thread_idx, None)` is dispositioned **safe-by-construction**: the spawn-unwind runs as the single actor on a component half-built by the same caller — no other door can name the fresh idx before the bind completes (same shape as the CREATE rollback callers the review's Axis-4 already cleared); the delete's own typed refusals still apply. (b) the doc's "14 held guards" is corrected — the mechanical `generation != expected_gen` held-guard count is **15** on this tree (11 + begin + 3 set_affinity holds); the pin cells assert it. (c) the 8/6/0 `dying` write census is re-pinned in `r_tcb_r1_corr`. |

## Re-admission census (verbatim — the class is closed)

Mechanical enumeration of every `→Ready` write / `push` / `enqueue` /
`demote` site in `scheduler.rs` + `ipc/` + `cap/` + `arch/x86_64/syscall.rs`
(`rg 'state = ThreadState::Ready'`, `rg 'push_ready_back_inner|enqueue_remote_ready'`),
each gated on `dying` or provably-inert documented:

| # | site | shape | disposition |
|---|------|-------|-------------|
| 1 | `reschedule_current_inner` demote arm + pushes :1961-2035 | `Running → Ready` re-queue on preemption (`timer_tick`/`yield_now`) | **GATED — this lane**: `if entry.tcb.dying { state = Inactive } else { state_is_running = true; state = Ready; …push }` — a marked current parks collectable, never re-linked |
| 2 | `drain_expired_timer_events` IPC sweep :2424/:2450 | `BlockedOnSend\|Receive → Ready` + push on (deadline, wait_seq) match | **inert** — `dying && BlockedOn*` only inside a delete's transient mark→gate window; the wake is either consumed by the delete's erase (any state erases) or needed by the post-refuse live waiter — gating would strand it |
| 3 | fastpath reply leg (client) `arch/x86_64/syscall.rs` :917/:939 | `BlockedOnSend → Ready` + push on reply delivery | **inert** — same transient-window proof as #2 |
| 4 | fastpath reply leg (next_client) :948/:1003 | `BlockedOnSend → Ready` + push | **inert** — same |
| 5 | `unblock_thread` :2936/:2940 | `BlockedOn* → Ready` + push | **gated** — `if entry.tcb.dying { break; }` precedes every write; all `unblock_thread` callers (syscall/mod ×17, cap/space ×4, interrupts ×1) and `wake_with_object_destroyed` funnel through it |
| 6 | `resume_thread` :3286/:3289 | `Suspended → Ready` + push | **gated** — `"cannot resume a dying thread"` |
| 7 | `start_thread` :3719/:3723 | `Inactive\|Suspended → Ready` + push | **gated** — `"cannot start a dying thread"` |
| 8 | `fault_reply_thread` :3807/:3839/:3888/:3897 | `Faulted\|BlockedOnException → Ready` + push | **gated** — `"cannot fault-reply a dying thread"` + gen |
| 9 | `rollback_timed_out` re-push :1274 | wait-arm abort restore | **gated** — `still_dying` consult skips the push |
| 10 | `drain_push_mailbox` accept :1589 | remote-ready delivery | **gated** — 8-leg tuple incl. `!dying` + `generation == message.generation` + mask |
| 11 | `set_thread_priority` re-push :3104 | Ready re-order under hold | **n/a** — re-links an already-Ready node it just removed; not an admission |
| 12 | `set_affinity` migration repushes :3393/:3410 | begin/enqueue-failure restores | **gated** — behind the Ready-arm compound (`state/assigned/migrating/dying` + gen recheck) and `begin_remote_migration` |
| 13 | `enqueue_remote_ready` callsites :3405/:3535/:4693 | remote mailbox enqueue | **gated** — every producer funnels through `begin_remote_migration`'s held tuple (`!dying` + Ready + assigned + gen) |
| 14 | `migrate_thread_core` rollback :3537 | enqueue-failure restore | **gated** — same begin funnel |
| 15 | staged-publish accept :4693/:4700 | `clear_last_switched_out` mailbox drain | **gated** — re-enqueues begin's stamped message under the same validation |
| 16 | steal repushes :4988/:5001/:5009 | steal-failure restores | **gated** — candidate filter `Ready && !migrating && !dying && mask` + `candidate_gen` bound into begin |
| 17 | `create_user_thread` :1754-1774 | fresh TCB `tcb.state = Ready` + push | **n/a** — slot fabricated locally, `dying == false` by construction |
| 18 | `Tcb::configure_kernel`/`configure_user` `tcb.rs` :563/:577 | fresh TCB init | **n/a** — runs pre-publication on a fresh slot |
| 19 | `sched/mod.rs` :381/:551, `pi_selftest.rs` :255 | `#[cfg(test)]` fixtures | **n/a** — not syscall-reachable |
| 20 | `request_current_thread_migration` :3547-3589 | `pending_migration_target` stamp (self-only) | **inert** — never writes `Ready`, never pushes; the demote arm consumes the target on the next gated handoff |
| — | `suspend_thread` Ready arm :3166 | `Ready → Suspended` remove | **n/a** — removes a node, never admits one |
| — | `SYS_*` self-blocks (`BlockedOn*` writes in `syscall/mod.rs`, `ipc/notification.rs` :339) | self-park transitions | **n/a** — admissions run the reverse direction only |

`ipc/endpoint.rs` + `cap/space.rs` contain **no** `state = Ready` writes and
no ready-queue pushes (the endpoint's wake surface is entirely through
the gated `unblock_thread`); `wake_with_object_destroyed` delegates to it.

## `dying` write census (post-fix — unchanged by this lane)

8 `entry.tcb.dying =` writes (:3922 delete-mark, :4424 commit-mark, 6
conditional restores `was_dying || pending_exit_committed(thread_idx)`
:3975/:3987/:3998/:4020/:4030/:4040), 0 `entry.tcb.dying = false` on TCBs
(the 4 `space.rs` hits are `vcpu.latch` — a different object). This lane
adds **no** `dying` writes — the demote consult is read-only, and the
gen re-checks never touch the mark.

## Generation plumbing delta (post-fix)

- `expected_generation: Option<u64>` signatures: 12 → **13**
  (`begin_remote_migration` gained the parameter).
- `generation != expected_gen` held re-checks: 11 → **15**
  (+1 begin hold, +3 `set_affinity` mutation holds). The doc's prior
  "14 held guards" was an overcount of the mechanical 11; the corrected
  figure is 15 on this tree and is pinned at that value.
- begin callers: `Some(incumbent_gen)` (demote handoff, captured under
  the validating hold), `expected_generation` (`set_affinity`,
  `migrate_thread_core`), `Some(stolen_gen)` (steal, captured inside
  the candidate filter).
- 11 `(target_idx, target_gen)` door probes and `Some(target_gen)` ≥ 20
  mutator forwards unchanged.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (merged 11423210) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 145,828 | **145,914** (+86) |
| lexical unsafe | 564 | 564 |
| `asm!` | 133 | 133 |

Delta: `sched/scheduler` +86 — the demote consult + gate comment,
`begin_remote_migration`'s parameter + recheck + docstring, the three
`set_affinity` hold rechecks, the `incumbent_gen`/`candidate_gen`
captures, and the reformatted callers; everything else unchanged.

Recount commands (verbatim): `find kernel/src -name '*.rs' -exec cat {} + |
wc -l` → 145,914; `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src |
wc -l` → 564; `grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+ |
bc` → 133; `find kernel/src -name '*.rs' | wc -l` → 248. Doc tails carry the
row: `## tcb-r1-corr recount row` appended to UNSAFE_INVENTORY /
RING0_COMPONENT_INVENTORY / KERNEL_INVARIANTS + hop (xxviii) in R0_14 §2 +
§1/§3 cells.

## Gates (recorded verbatim in `kernel/logs/solo-integration/tcb-r1-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail.
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; every refusal reuses the existing `&'static str` typed convention — zero wire-shape changes).
- `cargo check -p veridian-kernel` — PASS.

## Pins

- `kernel/tests/r01a-host/src/r_tcb_r1_corr.rs` (+7 at lib.rs END): the
  demote-arm gated shape + reaper-probe/`s == state` backstop anchors;
  the wedge-composition needles (pick `!dying`, committed-exit ×2, exit
  ordering unchanged); the closed re-admission census (8 Ready-write
  sites each gated or justified-inert, drain/steal/begin/set_affinity
  tuples, fresh-TCB + cfg(test) dispositions, non-admissions); the
  gen-in-mutation-holds anchors (begin signature + hold-ordered
  recheck + all four forwarding callers + set_affinity ×4); the 13/15
  surface census; note dispositions (inert arms' shapes preserved +
  corr-doc names them; bare-`None` teardown dispositioned);
  re-pinned 8/6/0 write census; report + ledger-END + sidecar fields;
  mechanical recount cells.
- `r_tcb_rev1.rs` re-aimed at equal-or-greater strength: the demote pin
  asserts the consult + `Inactive` park (was: absence); the split-hold
  pin asserts the begin signature + in-hold recheck + set_affinity ×4
  (was: 1/absent); the gen surface pin re-counts 12/11 → 13/15; the
  ledger-END pin widened to the successor whitelist.
- `r_tcb_corr.rs` re-aimed: `f_tcb_1_4_gen_in_tuple_census` re-counts
  12/11 → 13/15 (`Some(target_gen)` ≥ 20, door probes 11 unchanged).
- `r42_2` / `r42_6` recount cells re-aimed to 145,914/564/133; the
  three inventory doc tails + R0_14 (hop xxviii, §1/§3 cells) carry
  the same figure.
