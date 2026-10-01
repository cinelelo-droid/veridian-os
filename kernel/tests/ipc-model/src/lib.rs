//! IPC Fase 0 + Fase 1 + Fase 2 + Fase 3 + Fase 4 + Fase 5 + Fase 6 —
//! executable formal model of the VeridianOS IPC wait lifecycle (ADRs
//! `docs/adr/IPC-FASE0.md`, `IPC-FASE1.md`, `IPC-FASE2.md`,
//! `IPC-FASE3.md`, `IPC-FASE4.md`, `IPC-FASE5.md`, `IPC-FASE6.md`).
//!
//! Reduced configuration (per the program spec): **3 TCB slots** with
//! index+generation recycling, **2 endpoints**, **1 notification**. The
//! model is a deterministic transition system: [`Model::enabled`]
//! enumerates every atomic step a production lock-hold allows and
//! [`Model::step`] applies one; [`explore`] walks the whole reachable
//! graph and runs the eight standing invariants at every visited state.
//!
//! ## Faithfulness map (production → model)
//!
//! | production (kernel)                              | model action            |
//! |--------------------------------------------------|-------------------------|
//! | `ep.send`/`ep.receive`/`Notification::wait` bind | `Action::Attempt`       |
//! | `pop_send`/`pop_recv`/`pop_wait` (CAP_SPACE)     | `Attempt` pop arm       |
//! | T4c recheck + `ipc_deposit_*` plan (hold entry)  | `Action::Revalidate`    |
//! | `deposit_ipc_caps_leg`                           | `Action::Deposit`       |
//! | `commit` closure / `commit_pending_ipc`          | `Action::Commit`        |
//! | `unblock_thread`                                 | `Action::Unblock`       |
//! | resume + `take_*` consume                        | `Action::Consume`       |
//! | timer drain mark (`ipc_timed_out`, `Ready`)      | `Action::TimerFire`     |
//! | deferred `(blocked_on, block_seq)` purge         | `Purge` + `FirePurge`   |
//! | `suspend_thread` mark (CQ+THREADS)               | `Action::Suspend`       |
//! | its post-hold `remove_thread_from_ipc_queues`    | `Action::UnlinkWaiter`  |
//! | `resume_thread`                                  | `Action::Resume`        |
//! | object destroy drain + `wake_with_object_destroyed` | `Action::Destroy` + `DrainWait` |
//! | TCB delete + slot re-incarnation (gen bump)      | `Action::Recycle`       |
//! | `signal`/`signal_and_consume`                    | `Action::Signal`        |
//! | IRQ drain / P37 fault signal legs (Fase 4 corr)  | `Action::KernelSignal`  |
//! | reply delivery to a CALL sender                  | `Action::ReplyDeliver`  |
//! | `SYS_TCB_SET_IPC_BUFFER` (re)binding (Fase 1)    | `Action::SetWindow`     |
//! | the checked ops' pre-pop window consult (Fase 1) | the veto arm inside `Attempt` |
//! | `ipc_skip_refused_senders` + `pending_send_error`(Fase 1) | the sweep inside `Attempt` Recv |
//! | reply-leg window consult (Fase 1, rule 6)        | the refused arm of `ReplyDeliver` |
//! | `SYS_NBSEND`/`SYS_NBRECV` deliver-or-refuse (Fase 2) | `Action::NbAttempt` |
//! | `SYS_ERR_IPC_WOULD_BLOCK` (Fase 2)               | `Event::NbWouldBlock` + `Erred` |
//! | `wake_reply_waiters_of` — suspend/delete sweep (Fase 3) | `lose_reply_waiters` inside `Suspend`/`Recycle` |
//! | the reply leg's torn-pairing discard (Fase 3)    | `ReplyDeliver`'s `!ok` arm        |
//! | `SYS_ERR_IPC_REPLY_LOST` (Fase 3)                | `flag_reply_lost` + `Event::ReplyLost` + `Erred` |
//! | `local_ticks`/`sched_now_us` publish + tick (Fase 5) | `Model.now` + `Action::Tick` + `Event::Tick` |
//! | R15 = absolute instant conversion at arm (Fase 5)  | `Attempt{deadline}` + `Wait.deadline` + `call_deadline` |
//! | `IPC_TIMEOUT_LAPSED` arm-refuse (Fase 5)           | `Event::BindLapsed` (flag arm, no TimerEvent, no park) |
//! | drain consult `deadline <= now` (Fase 5)           | `TimerFire`'s deadline gate + `Event::TimerFire{at}` + I10 |
//! | "never park on a lapsed wait" (Fase 5)             | I11 |
//! | `SYS_WAIT` refusing R15≠0 (Fase 5)                 | the `deadline.is_none()` gate on `Obj::Notif` attempts |
//! | ordered delivery under `pi-inheritance-order` (Fase 6) | unmodelled — see below |
//!
//! The modeled locks are exactly the production order `CAP_SPACE ->
//! THREADS[i]`: every action names the locks its hold takes; while a
//! multi-step hold (commit window, destroy drain) is open, only
//! actions whose lock set is disjoint may interpose — the same
//! freedom the real scheduler has.
//!
//! Selection order is deliberately unmodelled (IPC Fase 6): the pop
//! arm names the FIRST live waiter as the canonical representative of
//! "a deliverable waiter". Under `pi-inheritance-order` production may
//! deliver any live waiter (by `effective_priority`), but every
//! invariant quantifies over the wait lifecycle — binding, generation,
//! per-instance flags, deposit-commit, purge — never over which waiter
//! the selection picked, so ordered delivery introduces no transition
//! this model does not already enumerate. Priorities are likewise
//! unmodelled. The try_lock-abort outcome -- a caller parked while
//! live opposite-side peers stay queued on both endpoint queues -- is
//! likewise unmodelled: the bind arms fire only when `first_live_*`
//! returns `None` (see `model.rs` ## Selection order).
//!
//! Later phases extend this file (new states, new actions, new
//! invariants) — see ADR §Decisão item 6.

pub mod explore;
#[cfg(kani)]
pub mod kani_proofs;
#[cfg(all(loom, test))]
pub mod loom_model;
pub mod model;

pub use explore::{explore, explore_bounded, Exploration, Violation};
pub use model::*;
