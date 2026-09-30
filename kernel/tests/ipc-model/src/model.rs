//! IPC Fase 0 — the reduced formal model.
//!
//! Configuration (program spec): 3 TCB slots (index+generation
//! recycling), 2 endpoints, 1 notification.
//!
//! Normative wait-lifecycle states (the ABI contract's Fase-0
//! section): `Queued`, `Popped`, `Validated`, `Deposited`, `Pending`,
//! `Delivered`, `Cancelled`, `Destroyed`, `TimedOut`. `Detached` is a
//! model-internal structural state: the waiter's node is unlinked but
//! the owner stays blocked — production reaches it when a delivery
//! aborts post-pop or when a CALL sender re-blocks for the reply (the
//! reply wait is queue-less, resolved by the reply link). `Erred` is
//! the second internal resolution: the `pending_send_error` wake — a
//! deposit-rejected send resolves to its typed error, not to
//! `Delivered`.
//!
//! ## Locks
//!
//! The model reproduces the production lock order `CAP_SPACE ->
//! THREADS[i]` exactly: every action names the locks its hold takes,
//! and while a multi-step hold (commit window, destroy drain) is open
//! only actions with a disjoint lock set may interpose. `THREADS[t]`
//! covers everything keyed on the slot: state, flags, pending, binding.
//!
//! ## Per-instance identity
//!
//! Flags are stored on the *thread* (as in production TCB fields) but
//! stamped with the `seq` (`ipc_block_seq`) of the wait instance that
//! set them — so a stale flag landing on a later wait is detectable,
//! never silently correct.

/// Threads (TCB slots) in the reduced config.
pub const N_THREADS: usize = 3;
/// Endpoints in the reduced config.
pub const N_ENDPOINTS: usize = 2;
/// Notifications in the reduced config.
pub const N_NOTIFS: usize = 1;
/// Wait-record table bound — one record per syscall that ever waits;
/// a bind beyond the bound is not enumerated (finite exploration).
pub const MAX_WAITS: usize = 10;
/// Syscall-attempt budget across a trace (binds + instant matches).
pub const MAX_ATTEMPTS: usize = 8;
/// Deferred-purge backlog bound (production uses an 8-slot collect).
pub const MAX_PURGES: usize = 4;
/// Per-slot re-incarnation bound.
pub const MAX_RECYCLES: u8 = 2;
/// DFS depth bound — longest honest trace is far under it.
pub const MAX_DEPTH: usize = 80;

/// IPC-FASE1 — `SYS_ERR_IPC_NO_RECV_SLOTS` (the decision-A error).
pub const ERR_NO_RECV_SLOTS: u64 = u64::MAX - 20;
/// IPC-FASE1 — the reply leg's nominal cap count for the caller-window
/// consult (rule 6: a reply whose caps do not fit the client's
/// declared window refuses the server outright).
pub const REPLY_CAPS: u8 = 1;
/// IPC-FASE1 — capacities enumerated by `SetWindow`: a bound buffer's
/// declared window may hold 0 or 1 slots in the reduced config (2 +
/// would fit every modeled send — `caps <= 2` — and explores nothing
/// new past `Some(1)` vs a send of 2, so the boundary is `Some(1)`).
pub const WINDOW_CAPS: [Option<u8>; 3] = [None, Some(0), Some(1)];

pub type Tid = usize;
pub type WaitId = usize;
pub type Seq = u64;

/// IPC object identity (endpoint/notification registry slot).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Obj {
    Endpoint(usize),
    Notif(usize),
}

/// Queue side / wait kind.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dir {
    Send,
    Recv,
    /// SYS_CALL — a send whose delivery leaves the caller reply-blocked.
    Call,
    /// Notification wait.
    Wait,
}

/// Wait lifecycle states. The nine normative names are the spec's;
/// `Detached` is the model-internal "still blocked, node unlinked"
/// (post-abort orphan and the queue-less reply wait).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WaitState {
    Queued,
    Popped,
    Validated,
    Deposited,
    Pending,
    Detached,
    Delivered,
    Cancelled,
    Destroyed,
    TimedOut,
    /// Model-internal resolution: the `pending_send_error` wake — the
    /// send/call's deposit was rejected pre-commit, so the waiter
    /// resolves to the typed error rather than a delivery.
    Erred,
}

impl WaitState {
    pub const SPEC: &'static [WaitState] = &[
        WaitState::Queued,
        WaitState::Popped,
        WaitState::Validated,
        WaitState::Deposited,
        WaitState::Pending,
        WaitState::Delivered,
        WaitState::Cancelled,
        WaitState::Destroyed,
        WaitState::TimedOut,
    ];

    /// Terminal resolutions — once consumed, absorbing.
    pub fn terminal(self) -> bool {
        matches!(
            self,
            WaitState::Delivered
                | WaitState::Cancelled
                | WaitState::Destroyed
                | WaitState::TimedOut
                | WaitState::Erred
        )
    }
}

/// Owner run-state (the model needs only what IPC consults).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RunState {
    Ready,
    Blocked,
    Suspended,
}

/// One wait instance — created at bind, keyed by (owner slot, seq).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Wait {
    pub owner: Tid,
    /// Owner incarnation at bind — the `PoppedPeer.generation` partner.
    pub owner_gen: u64,
    /// `ipc_block_seq` stamped at bind — the wait-instance key.
    pub seq: Seq,
    pub on: Obj,
    pub dir: Dir,
    pub state: WaitState,
    /// The intrusive node is physically on `on`'s queue.
    pub linked: bool,
    /// Deadline armed at bind (`arm_ipc_timeout`/`ipc_deadline`).
    pub armed: bool,
    /// Caps this delivery carries (deposit count; 0 for notif waits).
    pub caps: u8,
    /// This wait is the caller's queue-less reply wait.
    pub reply: bool,
    /// This send wait came through SYS_CALL — its delivery re-blocks
    /// the caller as a reply wait instead of completing.
    pub is_call: bool,
    /// The popper was a SYS_CALL: the wait's owner receives the call
    /// and owes the popper a reply (the reply wait spawns at commit).
    pub peer_call: bool,
    /// The peer that popped it (delivery attribution).
    pub peer: Option<Tid>,
    /// The popper's incarnation at pop — the reply-spawn revalidation.
    pub peer_gen: Option<u64>,
    /// `deposit_ipc_caps_leg` ran — caps sit in `installed_on`'s cspace.
    pub caps_installed: bool,
    pub installed_on: Option<Tid>,
    /// The commit closure ran (pending/reply link installed).
    pub committed: bool,
    /// Generation observed by the commit hold — the I2 evidence cell.
    pub gen_at_commit: Option<u64>,
    /// Resolution flag the owner will consume (seq-stamped).
    pub marked_timeout: bool,
    /// Consume result for delivered waits (Some(false) = C3 copyout loss).
    pub copyout_ok: Option<bool>,
    /// Notification word delivered to this wait's owner.
    pub notif_word: Option<u64>,
}

/// Deferred identity-gated unlink (production's deferred timeout purge
/// and the suspend path's post-hold `remove_thread_from_ipc_queues`
/// share the shape: consult the thread's *current* binding).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Purge {
    pub thread: Tid,
    /// Object identity captured at stamp time (`blocked_on`).
    pub on: Obj,
    /// Wait-instance key captured at stamp time (`ipc_block_seq`) — a
    /// rebind stamps a fresh seq, so a stale purge refuses.
    pub seq: Seq,
    /// The wait the purge was stamped for — bookkeeping for the audit.
    pub stamped_for: WaitId,
}

/// A TCB slot.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Thread {
    /// Slot incarnation — `tcb.generation`.
    pub generation: u64,
    pub recycles: u8,
    /// Slot occupied by a live incarnation.
    pub occupied: bool,
    pub run: RunState,
    /// The wait this thread is currently resolving (`blocked_on`'s
    /// model form — the binding, seq included).
    pub bound_wait: Option<WaitId>,
    /// `ipc_block_seq` — bumped per bind.
    pub block_seq: Seq,
    /// Wake flags — `ipc_timed_out` / `ipc_object_destroyed` /
    /// `ipc_wait_cancelled`, each stamped with the seq of the wait
    /// instance it names (model audit fields; production clears the
    /// booleans at bind).
    pub flag_timeout: Option<Seq>,
    pub flag_destroyed: Option<Seq>,
    pub flag_cancelled: Option<Seq>,
    /// `pending_ipc` — names the committed wait it was installed for.
    pub pending: Option<WaitId>,
    /// `pending_send_error` — the error-wake class.
    pub pending_err: Option<u64>,
    /// IPC-FASE3 — `ipc_reply_lost`: the reply-loss wake class — the
    /// server this thread was reply-waiting on died, was suspended, or
    /// had the pairing torn before committing a reply
    /// (`SYS_ERR_IPC_REPLY_LOST` on consume). Stamped with the reply
    /// wait's seq like its siblings.
    pub flag_reply_lost: Option<Seq>,
    /// `reply_owed` — this thread owes a reply to the named caller.
    pub reply_owed: Option<Tid>,
    /// In-flight delivery: this thread popped `wait` and owes the
    /// Revalidate→Commit sequence (one syscall at a time per thread).
    pub in_flight: Option<WaitId>,
    /// Deposited-cap ledger — cspace contents for the I1/I6 audit.
    pub caps: u32,
    /// IPC-FASE1 — the bound IPC buffer's declared receive-window
    /// capacity (`Some(cap)` = buffered, `None` = unbuffered HYBRID —
    /// the legacy free-scan path that always fits). Consulted by the
    /// checked ops' veto exactly like `ipc_recv_window_fits` consults
    /// the live TCB binding; production refuses SET_IPC_BUFFER on an
    /// IPC-blocked TCB, so the word is stable while its owner is
    /// blocked on a wait — the veto read is authoritative.
    pub window: Option<u8>,
}

impl Thread {
    const fn new() -> Self {
        Self {
            generation: 0,
            recycles: 0,
            occupied: true,
            run: RunState::Ready,
            bound_wait: None,
            block_seq: 0,
            flag_timeout: None,
            flag_destroyed: None,
            flag_cancelled: None,
            pending: None,
            pending_err: None,
            flag_reply_lost: None,
            reply_owed: None,
            in_flight: None,
            caps: 0,
            window: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Endpoint {
    pub alive: bool,
    pub send_q: Vec<WaitId>,
    pub recv_q: Vec<WaitId>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Notif {
    pub alive: bool,
    pub wait_q: Vec<WaitId>,
    pub word: u64,
}

/// A multi-step hold currently open — the commit window
/// (`CAP_SPACE -> THREADS[peer]`) or the destroy drain (`CAP_SPACE`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hold {
    Commit { wait: WaitId, peer: Tid },
    Destroy { obj: Obj },
}

/// Transition log — the invariant audit trail.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Event {
    Bind { wait: WaitId, owner: Tid, on: Obj, dir: Dir, seq: Seq },
    Pop { wait: WaitId, by: Tid },
    RevalidateOk { wait: WaitId },
    RevalidateFail { wait: WaitId },
    Deposit { wait: WaitId, on_target: Tid },
    DepositAbort { wait: WaitId },
    Commit { wait: WaitId, gen_at_commit: u64 },
    Unblock { wait: WaitId },
    Consume { wait: WaitId, resolution: WaitState },
    TimerFire { wait: WaitId, seq: Seq },
    PurgeArm { wait: WaitId, on: Obj, seq: Seq },
    PurgeHit { wait: WaitId, on: Obj, seq: Seq },
    PurgeStale { on: Obj, seq: Seq, found: Option<Seq> },
    Suspend { owner: Tid, wait: Option<WaitId> },
    Resume { owner: Tid },
    DestroyBegin { obj: Obj },
    DrainWake { wait: WaitId },
    DestroyDone { obj: Obj },
    Recycle { slot: Tid, old_gen: u64, new_gen: u64 },
    Signal { notif: usize },
    ReplySpawn { call: WaitId, reply_wait: WaitId },
    ReplyDeliver { wait: WaitId },
    ErrorWake { wait: WaitId },
    /// IPC-FASE1 — the window veto: the checked op refused at the
    /// pre-pop consult (rules 1/2/5 — the receiver stays queued, the
    /// sender/caller resolves `SYS_ERR_IPC_NO_RECV_SLOTS`).
    /// `queue_len`/`receiver_caps` are the I7 evidence snapshot.
    WindowRefused {
        wait: WaitId,
        receiver: Tid,
        queue_len: usize,
        receiver_caps: u32,
    },
    /// IPC-FASE1 rule 6 — the reply leg refused at the client's
    /// window: the server learns `NO_RECV_SLOTS` immediately and the
    /// reply target is not consumed.
    ReplyRefused { wait: WaitId },
    /// IPC-FASE1 — `SYS_TCB_SET_IPC_BUFFER` (re)binding applied.
    SetWindow { t: Tid, window: Option<u8> },
    /// IPC-FASE2 — the `SYS_NBSEND`/`SYS_NBRECV` poll's refusal
    /// evidence: no deliverable peer and the caller was NEVER bound
    /// — no wait record queued, no deadline armed, `bound_wait`/`run`
    /// untouched (the `Erred` terminal record marks the resolved
    /// syscall; the I8 check reads this event).
    NbWouldBlock { t: Tid, on: Obj, dir: Dir },
    /// IPC-FASE3 — the reply-loss sweep/discard: `wait`'s pairing to
    /// `server` was torn (server suspended/recycled, or the reply
    /// leg's commit found the pairing dead). The waiter's
    /// `flag_reply_lost` is armed and its deadline disarmed; a Blocked
    /// owner unblocks, a Suspended one resolves at resume.
    ReplyLost { wait: WaitId, server: Tid },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Action {
    /// A syscall entry on `t` — resolves to enqueue-or-match inside
    /// `step` exactly like `send`/`receive`/`wait`/`call`.
    Attempt { t: Tid, obj: Obj, dir: Dir },
    /// Commit-window entry: the T4c recheck under the combined hold.
    Revalidate { wait: WaitId },
    /// `deposit_ipc_caps_leg` inside the hold.
    Deposit { wait: WaitId },
    /// The pre-deposit plan rejection (nondeterministic fault arm).
    AbortDeposit { wait: WaitId },
    /// The commit closure — installs pending / reply link; closes hold.
    Commit { wait: WaitId },
    /// `unblock_thread` on the wait's owner.
    Unblock { wait: WaitId },
    /// The resumed owner's flag/pending consume.
    Consume { wait: WaitId },
    /// The C3 copyout-failure consume arm (recv waits only).
    ConsumeCopyoutFail { wait: WaitId },
    /// Timer drain: mark `ipc_timed_out` + Ready on an armed waiter.
    TimerFire { wait: WaitId },
    /// Fire one deferred purge (index into `purges`).
    FirePurge { idx: usize },
    /// `suspend_thread` mark on a blocked thread.
    Suspend { t: Tid },
    /// The suspend mark's post-hold queue unlink (CAP_SPACE-bound).
    UnlinkWaiter { t: Tid },
    /// `resume_thread` on a suspended thread.
    Resume { t: Tid },
    /// Object destroy — opens the drain hold.
    Destroy { obj: Obj },
    /// One waiter drained under the destroy hold.
    DrainWait { wait: WaitId },
    /// Drain complete — closes the destroy hold.
    DestroyComplete { obj: Obj },
    /// TCB slot delete + re-incarnation (generation bump).
    Recycle { t: Tid },
    /// `signal`/`signal_and_consume` on a notification.
    Signal { notif: usize },
    /// A receiver's reply delivery into a caller's reply wait.
    ReplyDeliver { wait: WaitId },
    /// IPC-FASE1 — `SYS_TCB_SET_IPC_BUFFER`: bind or unbind the
    /// receiver's declared window (`None` = unbind). Refused on an
    /// IPC-blocked TCB (production rejects a target already waiting).
    SetWindow { t: Tid, window: Option<u8> },
    /// IPC-FASE2 — `SYS_NBSEND`/`SYS_NBRECV` entry: the
    /// deliver-or-refuse poll (dir ∈ {Send, Recv} only — there is no
    /// SYS_NBCALL/SYS_NBWAIT). Same consults as `Attempt` (window
    /// veto, refused-sender sweep), but the no-peer arm resolves to
    /// `Erred` + `NbWouldBlock` with NO bind.
    NbAttempt { t: Tid, obj: Obj, dir: Dir },
}

/// The full model state.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Model {
    pub threads: [Thread; N_THREADS],
    pub endpoints: [Endpoint; N_ENDPOINTS],
    pub notifs: [Notif; N_NOTIFS],
    pub waits: Vec<Option<Wait>>,
    pub purges: Vec<Purge>,
    /// Post-suspend unlink obligations (thread indices).
    pub unlinks: Vec<Tid>,
    pub hold: Option<Hold>,
    pub attempts: u8,
    pub log: Vec<Event>,
}

/// Lock set an action's hold takes: CAP_SPACE plus zero or more
/// THREADS[i] — the production order `CAP_SPACE -> THREADS[i]`.
#[derive(Clone, Copy)]
struct Locks {
    cap_space: bool,
    threads: [bool; N_THREADS],
}

impl Locks {
    const NONE: Self = Locks { cap_space: false, threads: [false; N_THREADS] };
    const fn cs(mut self) -> Self { self.cap_space = true; self }
    const fn t(mut self, i: usize) -> Self { self.threads[i] = true; self }
}

impl Model {
    pub fn new() -> Self {
        Self {
            threads: [const { Thread::new() }; N_THREADS],
            endpoints: std::array::from_fn(|_| Endpoint {
                alive: true,
                send_q: Vec::new(),
                recv_q: Vec::new(),
            }),
            notifs: std::array::from_fn(|_| Notif {
                alive: true,
                wait_q: Vec::new(),
                word: 0,
            }),
            waits: Vec::new(),
            purges: Vec::new(),
            unlinks: Vec::new(),
            hold: None,
            attempts: 0,
            log: Vec::new(),
        }
    }

    pub fn wait(&self, w: WaitId) -> Option<&Wait> {
        self.waits.get(w).and_then(|o| o.as_ref())
    }

    fn wait_mut(&mut self, w: WaitId) -> Option<&mut Wait> {
        self.waits.get_mut(w).and_then(|o| o.as_mut())
    }

    pub(crate) fn queue(&self, on: Obj, dir: Dir) -> &Vec<WaitId> {
        match (on, dir) {
            (Obj::Endpoint(e), Dir::Send | Dir::Call) => &self.endpoints[e].send_q,
            (Obj::Endpoint(e), _) => &self.endpoints[e].recv_q,
            (Obj::Notif(n), _) => &self.notifs[n].wait_q,
        }
    }

    fn queue_mut(&mut self, on: Obj, dir: Dir) -> &mut Vec<WaitId> {
        match (on, dir) {
            (Obj::Endpoint(e), Dir::Send | Dir::Call) => {
                &mut self.endpoints[e].send_q
            }
            (Obj::Endpoint(e), _) => &mut self.endpoints[e].recv_q,
            (Obj::Notif(n), _) => &mut self.notifs[n].wait_q,
        }
    }

    /// A linked node whose owner's CURRENT binding no longer names it
    /// — dead links `pop_*` skips. Production's pop consults
    /// `is_bound_here` (`blocked_on` == this object) + `dying` ONLY:
    /// wake marks (`ipc_timed_out`, `ipc_wait_cancelled`, the
    /// Suspended run-state) do NOT unpop — the doomed peer is handed
    /// out exactly once and refused at the commit recheck
    /// (`|| tcb.ipc_timed_out`).
    fn dead_link(&self, id: WaitId, w: &Wait) -> bool {
        let t = &self.threads[w.owner];
        w.owner_gen != t.generation || !t.occupied || t.bound_wait != Some(id)
    }

    /// Locks this action's hold needs — used only for single-step
    /// actions (multi-step holds are checked at their open step and
    /// released at their close step).
    fn locks(&self, a: &Action) -> Locks {
        match *a {
            Action::Attempt { t, .. } | Action::NbAttempt { t, .. } => {
                Locks::NONE.cs().t(t)
            }
            Action::Revalidate { wait } => match self.wait(wait) {
                Some(w) => Locks::NONE.cs().t(w.owner),
                None => Locks::NONE.cs(),
            },
            Action::Unblock { wait } => match self.wait(wait) {
                Some(w) => Locks::NONE.t(w.owner),
                None => Locks::NONE,
            },
            Action::Consume { wait } | Action::ConsumeCopyoutFail { wait } => {
                match self.wait(wait) {
                    Some(w) => {
                        let mut l = Locks::NONE.t(w.owner);
                        // The consume-side `remove_thread_from_ipc_queues`
                        // runs under CAP_SPACE only when the node is still
                        // physically linked.
                        if w.linked {
                            l = l.cs();
                        }
                        l
                    }
                    None => Locks::NONE,
                }
            }
            Action::TimerFire { wait } => match self.wait(wait) {
                Some(w) => Locks::NONE.t(w.owner),
                None => Locks::NONE,
            },
            Action::FirePurge { .. } => Locks::NONE.cs(),
            Action::Suspend { t } => Locks::NONE.t(t),
            Action::UnlinkWaiter { .. } => Locks::NONE.cs(),
            Action::Resume { t } => Locks::NONE.t(t),
            Action::Destroy { .. } | Action::DestroyComplete { .. } => {
                Locks::NONE.cs()
            }
            Action::DrainWait { wait } => match self.wait(wait) {
                Some(w) => Locks::NONE.cs().t(w.owner),
                None => Locks::NONE.cs(),
            },
            Action::Recycle { t } => Locks::NONE.cs().t(t),
            Action::Signal { notif } => {
                let mut l = Locks::NONE.cs();
                if let Some(w) = self
                    .notifs[notif]
                    .wait_q
                    .iter()
                    .find(|id| {
                        self.wait(**id)
                            .map(|w| !self.dead_link(**id, w) && !w.state.terminal())
                            .unwrap_or(false)
                    })
                    .and_then(|id| self.wait(*id))
                {
                    l = l.t(w.owner);
                }
                l
            }
            Action::ReplyDeliver { wait } => match self.wait(wait) {
                Some(w) => Locks::NONE.cs().t(w.owner),
                None => Locks::NONE.cs(),
            },
            // `SYS_TCB_SET_IPC_BUFFER` — CAP_SPACE -> THREADS[target],
            // the standing order.
            Action::SetWindow { t, .. } => Locks::NONE.cs().t(t),
            // Inside-hold steps — the hold itself gates them.
            Action::Deposit { .. }
            | Action::AbortDeposit { .. }
            | Action::Commit { .. } => Locks::NONE,
        }
    }

    /// Whether `a` may run under the currently open hold (the held lock
    /// set must be disjoint from the action's).
    fn lock_ok(&self, a: &Action) -> bool {
        match self.hold {
            None => true,
            Some(Hold::Commit { wait, peer }) => match a {
                Action::Deposit { wait: w }
                | Action::AbortDeposit { wait: w }
                | Action::Commit { wait: w } => *w == wait,
                // the destroy pipeline's steps belong to a Destroy
                // hold — never runnable inside a Commit window.
                Action::DrainWait { .. } | Action::DestroyComplete { .. } => false,
                _ => {
                    let l = self.locks(a);
                    !l.cap_space && !l.threads[peer]
                }
            },
            Some(Hold::Destroy { obj }) => match a {
                Action::DrainWait { wait } => self
                    .wait(*wait)
                    .map(|w| w.on == obj)
                    .unwrap_or(false),
                Action::DestroyComplete { obj: o } => *o == obj,
                // the commit pipeline's steps belong to a Commit hold
                // — never runnable inside a Destroy window (an
                // AbortDeposit here would re-link into a dead queue).
                Action::Deposit { .. } | Action::AbortDeposit { .. } | Action::Commit { .. } => {
                    false
                }
                // Under the destroy hold CAP_SPACE is held — only
                // non-CAP_SPACE actions interpose.
                _ => !self.locks(a).cap_space,
            },
        }
    }

    /// Predicate form of [`Self::enabled`]'s per-action guards — the
    /// same preconditions and the same `lock_ok` tail, expressed
    /// allocation-free for the kani harness (where enumerating a Vec
    /// per step is infeasible). Locked to `enabled()` by the
    /// `is_enabled_matches_enabled` equivalence test, which replays
    /// explored states through both forms.
    pub fn is_enabled(&self, a: &Action) -> bool {
        let pre = match *a {
            Action::Attempt { t, obj, dir } => {
                if t >= N_THREADS
                    || match obj {
                        Obj::Endpoint(e) => e >= N_ENDPOINTS,
                        Obj::Notif(n) => n >= N_NOTIFS,
                    }
                {
                    return false;
                }
                let th = &self.threads[t];
                if !th.occupied
                    || th.run != RunState::Ready
                    || th.bound_wait.is_some()
                    || th.in_flight.is_some()
                    || usize::from(self.attempts) >= MAX_ATTEMPTS
                {
                    return false;
                }
                match obj {
                    Obj::Endpoint(e) => {
                        if !self.endpoints[e].alive {
                            return false;
                        }
                        match dir {
                            Dir::Call => self.waits.len() < MAX_WAITS,
                            Dir::Send => match self.first_live_recv(e) {
                                None => self.waits.len() < MAX_WAITS,
                                // A fitting head pops without a record;
                                // a refused head still consumes one
                                // (the terminal `Erred` evidence).
                                Some(w) => {
                                    self.window_fits(self.wait(w).unwrap().owner, 2)
                                        || self.waits.len() < MAX_WAITS
                                }
                            },
                            Dir::Recv => {
                                self.first_live_send_recv(e).is_none()
                                    || self.waits.len() < MAX_WAITS
                            }
                            _ => false,
                        }
                    }
                    Obj::Notif(n) => {
                        if !self.notifs[n].alive || dir != Dir::Wait {
                            return false;
                        }
                        self.notifs[n].word != 0 || self.waits.len() < MAX_WAITS
                    }
                }
            }
            Action::NbAttempt { t, obj, dir } => {
                // IPC-FASE2 — endpoint doors only (Send/Recv): there is
                // no SYS_NBCALL/SYS_NBWAIT.
                let Obj::Endpoint(e) = obj else {
                    return false;
                };
                if !matches!(dir, Dir::Send | Dir::Recv) {
                    return false;
                }
                if e >= N_ENDPOINTS || t >= N_THREADS {
                    return false;
                }
                let th = &self.threads[t];
                if !th.occupied
                    || th.run != RunState::Ready
                    || th.bound_wait.is_some()
                    || th.in_flight.is_some()
                    || usize::from(self.attempts) >= MAX_ATTEMPTS
                    || !self.endpoints[e].alive
                {
                    return false;
                }
                // The refused-head (Send veto) and no-peer
                // (NbWouldBlock) arms each push a terminal `Erred`
                // record; the pop arm doesn't. For Recv the sweep
                // evicts every non-fitting head first — the poll only
                // delivers when a live sender survives whose caps the
                // caller's window holds.
                let needs_record = match dir {
                    Dir::Send => match self.first_live_recv(e) {
                        None => true,
                        Some(w) => {
                            !self.window_fits(self.wait(w).unwrap().owner, 2)
                        }
                    },
                    _ => !self.endpoints[e].send_q.iter().copied().any(|id| {
                        self.wait(id)
                            .map(|w| {
                                !self.dead_link(id, w)
                                    && !w.state.terminal()
                                    && self.window_fits(t, w.caps)
                            })
                            .unwrap_or(false)
                    }),
                };
                !needs_record || self.waits.len() < MAX_WAITS
            }
            Action::Suspend { t } => {
                t < N_THREADS
                    && self.threads[t].occupied
                    && self.threads[t].run == RunState::Blocked
                    && !self.unlinks.contains(&t)
            }
            Action::Resume { t } => {
                t < N_THREADS
                    && self.threads[t].occupied
                    && self.threads[t].run == RunState::Suspended
                    && !self.unlinks.contains(&t)
            }
            Action::Recycle { t } => {
                if t >= N_THREADS {
                    return false;
                }
                let th = &self.threads[t];
                th.occupied
                    && th.recycles < MAX_RECYCLES
                    && (th.bound_wait.is_some()
                        || th.pending.is_some()
                        || th.in_flight.is_some()
                        || th.flag_timeout.is_some()
                        || th.flag_cancelled.is_some()
                        || th.flag_destroyed.is_some()
                        || th.flag_reply_lost.is_some()
                        // IPC-FASE3: a live `reply_owed` is IPC state
                        // — recycling a server tears its clients'
                        // pairings (the reply-loss sweep).
                        || th.reply_owed.is_some())
            }
            Action::UnlinkWaiter { t } => {
                t < N_THREADS && self.unlinks.contains(&t)
            }
            Action::FirePurge { idx } => idx < self.purges.len(),
            Action::TimerFire { wait } => match self.wait(wait) {
                Some(w) => {
                    // The drain consults the THREAD only —
                    // `state ∈ {BlockedOnSend, BlockedOnReceive}` +
                    // `(ipc_deadline, ipc_wait_seq)` — so a mark lands
                    // anywhere the owner is still blocked-on the wait:
                    // queued, mid-commit-window (Popped), or a
                    // queue-less reply wait (Detached). Validated /
                    // Deposited exist only inside the commit hold,
                    // which serializes the drain out.
                    matches!(
                        w.state,
                        WaitState::Queued | WaitState::Popped | WaitState::Detached
                    ) && w.armed
                        && (!w.committed || w.reply)
                        && !w.marked_timeout
                        && self.threads[w.owner].run == RunState::Blocked
                        && self.threads[w.owner].bound_wait == Some(wait)
                }
                None => false,
            },
            Action::Revalidate { wait } => {
                matches!(self.wait(wait), Some(w) if w.state == WaitState::Popped)
            }
            Action::Deposit { wait } | Action::AbortDeposit { wait } => {
                matches!(self.wait(wait), Some(w)
                    if w.state == WaitState::Validated && w.caps > 0)
            }
            Action::Commit { wait } => {
                matches!(self.wait(wait), Some(w)
                    if (w.state == WaitState::Validated && w.caps == 0)
                        || w.state == WaitState::Deposited)
            }
            Action::Unblock { wait } => {
                matches!(self.wait(wait), Some(w) if w.state == WaitState::Pending)
            }
            Action::Consume { wait } | Action::ConsumeCopyoutFail { wait } => {
                let Some(w) = self.wait(wait) else { return false };
                let t = &self.threads[w.owner];
                if w.state.terminal()
                    || w.state == WaitState::Validated
                    || w.state == WaitState::Deposited
                    || t.run != RunState::Ready
                    || t.bound_wait != Some(wait)
                    || self.unlinks.contains(&w.owner)
                {
                    return false;
                }
                let armed = t.flag_timeout.is_some()
                    || t.flag_destroyed.is_some()
                    || t.flag_cancelled.is_some()
                    || t.flag_reply_lost.is_some()
                    || t.pending == Some(wait)
                    || t.pending_err.is_some();
                if matches!(a, Action::ConsumeCopyoutFail { .. }) {
                    armed && w.dir == Dir::Recv && t.pending == Some(wait)
                } else {
                    armed
                }
            }
            Action::ReplyDeliver { wait } => {
                let Some(w) = self.wait(wait) else { return false };
                if !w.reply || w.state != WaitState::Detached {
                    return false;
                }
                match w.peer {
                    Some(recv) => {
                        let r = &self.threads[recv];
                        r.occupied && r.reply_owed == Some(w.owner)
                    }
                    None => false,
                }
            }
            Action::DrainWait { wait } => {
                let Some(w) = self.wait(wait) else { return false };
                matches!(self.hold, Some(Hold::Destroy { obj }) if w.on == obj)
                    && w.linked
                    && !w.state.terminal()
            }
            Action::DestroyComplete { obj } => {
                matches!(self.hold, Some(Hold::Destroy { obj: o }) if o == obj)
                    && self.queue(obj, Dir::Send).is_empty()
                    && self.queue(obj, Dir::Recv).is_empty()
                    && self.queue(obj, Dir::Wait).is_empty()
            }
            Action::Destroy { obj } => {
                self.hold.is_none()
                    && match obj {
                        Obj::Endpoint(e) => e < N_ENDPOINTS && self.endpoints[e].alive,
                        Obj::Notif(n) => n < N_NOTIFS && self.notifs[n].alive,
                    }
            }
            Action::Signal { notif } => {
                self.hold.is_none()
                    && notif < N_NOTIFS
                    && self.notifs[notif].alive
            }
            Action::SetWindow { t, .. } => {
                // SET_IPC_BUFFER refuses an IPC-blocked target — the
                // binding word is stable for as long as the owner is
                // parked on a wait.
                t < N_THREADS
                    && self.threads[t].occupied
                    && self.threads[t].run == RunState::Ready
                    && self.threads[t].bound_wait.is_none()
                    && self.threads[t].in_flight.is_none()
            }
        };
        pre && self.lock_ok(a)
    }

    /// Enumerate every enabled action at this state — the union of
    /// per-action precondition checks and the lock model.
    pub fn enabled(&self) -> Vec<Action> {
        let mut out = Vec::new();
        let mut push = |a: Action| out.push(a);

        for t in 0..N_THREADS {
            let th = &self.threads[t];
            if !th.occupied {
                continue;
            }
            // Syscall attempts — a Ready thread with no live wait and no
            // in-flight delivery.
            if th.run == RunState::Ready
                && th.bound_wait.is_none()
                && th.in_flight.is_none()
                && usize::from(self.attempts) < MAX_ATTEMPTS
            {
                for e in 0..N_ENDPOINTS {
                    if !self.endpoints[e].alive {
                        continue;
                    }
                    for dir in [Dir::Send, Dir::Recv] {
                        // Attempt only needs a free wait record when it
                        // will bind; the match-arm pops a peer instead.
                        // IPC-FASE1: a refused send also consumes a
                        // record (the terminal `Erred` evidence), so a
                        // fitting head receiver is the only no-record
                        // arm left.
                        let will_bind = match dir {
                            Dir::Send => match self.first_live_recv(e) {
                                None => true,
                                Some(w) => {
                                    !self.window_fits(self.wait(w).unwrap().owner, 2)
                                }
                            },
                            _ => self.first_live_send_recv(e).is_none(),
                        };
                        if !will_bind || self.waits.len() < MAX_WAITS {
                            push(Action::Attempt { t, obj: Obj::Endpoint(e), dir });
                        }
                        // IPC-FASE2 — the non-blocking doors: same
                        // consults, but the no-peer arm resolves
                        // would-block (a terminal Erred record, no
                        // bind). Only the refused-head / would-block
                        // arms need a free record.
                        let needs_record = match dir {
                            Dir::Send => match self.first_live_recv(e) {
                                None => true,
                                Some(w) => {
                                    !self.window_fits(self.wait(w).unwrap().owner, 2)
                                }
                            },
                            _ => !self.endpoints[e].send_q.iter().copied().any(|id| {
                                self.wait(id)
                                    .map(|w| {
                                        !self.dead_link(id, w)
                                            && !w.state.terminal()
                                            && self.window_fits(t, w.caps)
                                    })
                                    .unwrap_or(false)
                            }),
                        };
                        if !needs_record || self.waits.len() < MAX_WAITS {
                            push(Action::NbAttempt { t, obj: Obj::Endpoint(e), dir });
                        }
                    }
                    // CALL: binds a send wait (is_call) or instantly
                    // delivers + spawns the reply wait — one extra
                    // record either way.
                    if self.waits.len() < MAX_WAITS {
                        push(Action::Attempt { t, obj: Obj::Endpoint(e), dir: Dir::Call });
                    }
                }
                for n in 0..N_NOTIFS {
                    if !self.notifs[n].alive {
                        continue;
                    }
                    let will_bind = self.notifs[n].word == 0;
                    if !will_bind || self.waits.len() < MAX_WAITS {
                        push(Action::Attempt { t, obj: Obj::Notif(n), dir: Dir::Wait });
                    }
                }
            }
            // suspend / resume.
            if th.run == RunState::Blocked && !self.unlinks.contains(&t) {
                push(Action::Suspend { t });
            }
            if th.run == RunState::Suspended && !self.unlinks.contains(&t) {
                push(Action::Resume { t });
            }
            // recycle a slot that still carries IPC state.
            if th.recycles < MAX_RECYCLES
                && (th.bound_wait.is_some()
                    || th.pending.is_some()
                    || th.in_flight.is_some()
                    || th.flag_timeout.is_some()
                    || th.flag_cancelled.is_some()
                    || th.flag_destroyed.is_some()
                    || th.flag_reply_lost.is_some()
                    || th.reply_owed.is_some())
            {
                push(Action::Recycle { t });
            }
            // `SYS_TCB_SET_IPC_BUFFER` — bind/unbind the declared
            // window; refused while the TCB carries a live wait or an
            // in-flight delivery (the checked ops' consult must read
            // one stable word inside their hold).
            if th.occupied
                && th.run == RunState::Ready
                && th.bound_wait.is_none()
                && th.in_flight.is_none()
            {
                for window in WINDOW_CAPS {
                    push(Action::SetWindow { t, window });
                }
            }
        }
        for &t in self.unlinks.iter() {
            push(Action::UnlinkWaiter { t });
        }
        for (i, _) in self.purges.iter().enumerate() {
            push(Action::FirePurge { idx: i });
        }
        for (id, w) in self.waits.iter().enumerate() {
            let Some(w) = w else { continue };
            match w.state {
                // The markable surface: queued, popped-but-uncommitted
                // (the commit window — the drain consults the thread,
                // never the queue position), and queue-less reply
                // waits. A stale event (owner rebound, suspended,
                // consumed, or a send-side wait already committed)
                // dies unmatched — the `ipc_wait_seq == evt.wait_seq`
                // consult.
                WaitState::Queued | WaitState::Popped | WaitState::Detached => {
                    if w.armed
                        && (!w.committed || w.reply)
                        && !w.marked_timeout
                        && self.threads[w.owner].run == RunState::Blocked
                        && self.threads[w.owner].bound_wait == Some(id)
                    {
                        push(Action::TimerFire { wait: id });
                    }
                    if w.state == WaitState::Popped {
                        push(Action::Revalidate { wait: id });
                    }
                }
                WaitState::Validated => {
                    if w.caps > 0 {
                        push(Action::Deposit { wait: id });
                        push(Action::AbortDeposit { wait: id });
                    } else {
                        push(Action::Commit { wait: id });
                    }
                }
                WaitState::Deposited => {
                    push(Action::Commit { wait: id });
                }
                WaitState::Pending => {
                    push(Action::Unblock { wait: id });
                }
                _ => {}
            }
            // consume — owner Ready, still resolving this wait.
            if !w.state.terminal()
                && w.state != WaitState::Validated
                && w.state != WaitState::Deposited
                && self.threads[w.owner].run == RunState::Ready
                && self.threads[w.owner].bound_wait == Some(id)
                && !self.unlinks.contains(&w.owner)
            {
                let t = &self.threads[w.owner];
                if t.flag_timeout.is_some()
                    || t.flag_destroyed.is_some()
                    || t.flag_cancelled.is_some()
                    || t.flag_reply_lost.is_some()
                    || t.pending == Some(id)
                    || t.pending_err.is_some()
                {
                    push(Action::Consume { wait: id });
                    if w.dir == Dir::Recv && t.pending == Some(id) {
                        push(Action::ConsumeCopyoutFail { wait: id });
                    }
                }
            }
            // reply delivery into a caller's reply wait — queue-less
            // waits are born committed; delivery is the only exit.
            if w.reply && w.state == WaitState::Detached {
                // enabled iff a live receiver holds reply_owed to owner
                if let Some(recv) = w.peer {
                    let r = &self.threads[recv];
                    if r.occupied && r.reply_owed == Some(w.owner) {
                        push(Action::ReplyDeliver { wait: id });
                    }
                }
            }
        }
        // destroy holds and fresh destroys.
        match self.hold {
            Some(Hold::Destroy { obj }) => {
                for (id, w) in self.waits.iter().enumerate() {
                    if let Some(w) = w {
                        if w.on == obj && w.linked && !w.state.terminal() {
                            push(Action::DrainWait { wait: id });
                        }
                    }
                }
                // completion is the drain's close: the object's queues
                // must be fully emptied first (production pops every
                // linked waiter under the same hold before release).
                let drained = self.queue(obj, Dir::Send).is_empty()
                    && self.queue(obj, Dir::Recv).is_empty()
                    && self.queue(obj, Dir::Wait).is_empty();
                if drained {
                    push(Action::DestroyComplete { obj });
                }
            }
            _ => {
                if self.hold.is_none() {
                    for e in 0..N_ENDPOINTS {
                        if self.endpoints[e].alive {
                            push(Action::Destroy { obj: Obj::Endpoint(e) });
                        }
                    }
                    for n in 0..N_NOTIFS {
                        if self.notifs[n].alive {
                            push(Action::Destroy { obj: Obj::Notif(n) });
                        }
                    }
                }
            }
        }
        if self.hold.is_none() {
            for n in 0..N_NOTIFS {
                if self.notifs[n].alive {
                    push(Action::Signal { notif: n });
                }
            }
        }

        out.into_iter().filter(|a| self.lock_ok(a)).collect()
    }

    fn first_live_recv(&self, e: usize) -> Option<WaitId> {
        self.endpoints[e]
            .recv_q
            .iter()
            .copied()
            .find(|id| {
                self.wait(*id)
                    .map(|w| !self.dead_link(*id, w) && !w.state.terminal())
                    .unwrap_or(false)
            })
    }

    fn first_live_send_recv(&self, e: usize) -> Option<WaitId> {
        self.endpoints[e]
            .send_q
            .iter()
            .copied()
            .find(|id| {
                self.wait(*id)
                    .map(|w| !self.dead_link(*id, w) && !w.state.terminal())
                    .unwrap_or(false)
            })
    }

    /// Apply one enabled action. Caller must pass an `enabled()` entry.
    pub fn step(&mut self, a: Action) {
        match a {
            Action::Attempt { t, obj, dir } => self.attempt(t, obj, dir),
            Action::NbAttempt { t, obj, dir } => self.nb_attempt(t, obj, dir),
            Action::Revalidate { wait } => self.revalidate(wait),
            Action::Deposit { wait } => self.deposit(wait),
            Action::AbortDeposit { wait } => self.abort_deposit(wait),
            Action::Commit { wait } => self.commit(wait),
            Action::Unblock { wait } => self.unblock(wait),
            Action::Consume { wait } => self.consume(wait, true),
            Action::ConsumeCopyoutFail { wait } => self.consume(wait, false),
            Action::TimerFire { wait } => self.timer_fire(wait),
            Action::FirePurge { idx } => self.fire_purge(idx),
            Action::Suspend { t } => self.suspend(t),
            Action::UnlinkWaiter { t } => self.unlink_waiter(t),
            Action::Resume { t } => self.resume(t),
            Action::Destroy { obj } => {
                match obj {
                    Obj::Endpoint(e) => self.endpoints[e].alive = false,
                    Obj::Notif(n) => self.notifs[n].alive = false,
                }
                self.hold = Some(Hold::Destroy { obj });
                self.log.push(Event::DestroyBegin { obj });
            }
            Action::DrainWait { wait } => {
                if let Some(w) = self.wait_mut(wait) {
                    w.linked = false;
                }
                self.queue_mut_of(wait);
                let w = self.wait(wait).unwrap().clone();
                let t = &mut self.threads[w.owner];
                t.flag_destroyed = Some(w.seq);
                t.run = RunState::Ready;
                self.log.push(Event::DrainWake { wait });
            }
            Action::DestroyComplete { obj } => {
                self.hold = None;
                self.log.push(Event::DestroyDone { obj });
            }
            Action::Recycle { t } => self.recycle(t),
            Action::Signal { notif } => self.signal(notif),
            Action::ReplyDeliver { wait } => self.reply_deliver(wait),
            Action::SetWindow { t, window } => {
                self.threads[t].window = window;
                self.log.push(Event::SetWindow { t, window });
            }
        }
    }

    /// IPC-FASE1 — `ipc_recv_window_fits`: an unbuffered receiver
    /// always fits (HYBRID — the deposit free-scans its root); a
    /// buffered one fits iff its declared window covers `caps`. The
    /// reduced config binds a valid root with every buffer, so the
    /// consult collapses to the capacity compare.
    fn window_fits(&self, receiver: Tid, caps: u8) -> bool {
        match self.threads[receiver].window {
            None => true,
            Some(cap) => caps <= cap,
        }
    }

    fn queue_mut_of(&mut self, wait: WaitId) {
        let w = self.waits[wait].as_ref().unwrap();
        let on = w.on;
        let dir = w.dir;
        self.queue_mut(on, dir).retain(|id| *id != wait);
    }

    /// `send`/`receive`/`wait`/`call`: enqueue a new wait or match a
    /// peer's. The pop arm skips dead links exactly like production.
    fn attempt(&mut self, t: Tid, obj: Obj, dir: Dir) {
        self.attempts += 1;
        match (obj, dir) {
            (Obj::Endpoint(e), Dir::Send | Dir::Call) => {
                // match a blocked receiver first — but ONLY after the
                // window veto: rules 1/2/5 peek the head receiver and
                // refuse inside the same atomic step, so a refused
                // receiver is never popped, requeued, or skipped. A
                // refused SEND/CALL resolves the syscall with
                // `SYS_ERR_IPC_NO_RECV_SLOTS` — the sender never
                // blocks (rule 5: a CALL client never reaches the
                // reply wait on a refusal).
                if let Some(w) = self.first_live_recv(e) {
                    if !self.window_fits(self.wait(w).unwrap().owner, 2) {
                        let receiver = self.wait(w).unwrap().owner;
                        let receiver_caps = self.threads[receiver].caps;
                        let queue_len = self.queue(Obj::Endpoint(e), Dir::Recv).len();
                        self.log.push(Event::WindowRefused {
                            wait: w,
                            receiver,
                            queue_len,
                            receiver_caps,
                        });
                        // The refused syscall's terminal record —
                        // `Erred` like the notif consume-now arm: the
                        // sender never parked, so no wait ever queues.
                        let owner_gen = self.threads[t].generation;
                        let seq = self.threads[t].block_seq;
                        self.waits.push(Some(Wait {
                            owner: t,
                            owner_gen,
                            seq,
                            on: obj,
                            dir,
                            state: WaitState::Erred,
                            linked: false,
                            armed: false,
                            caps: 0,
                            reply: false,
                            is_call: dir == Dir::Call,
                            peer_call: false,
                            peer: None,
                            peer_gen: None,
                            caps_installed: false,
                            installed_on: None,
                            committed: true,
                            gen_at_commit: None,
                            marked_timeout: false,
                            copyout_ok: None,
                            notif_word: None,
                        }));
                    } else {
                        self.pop_wait(w, t);
                        // the arriving message's payload rides on the
                        // popped wait as the delivery record (the sender's
                        // caps, deposited into the receiver at Deposit).
                        let wm = self.wait_mut(w).unwrap();
                        wm.caps = 2;
                        wm.peer_call = dir == Dir::Call;
                    }
                } else {
                    let is_call = dir == Dir::Call;
                    self.bind(t, obj, Dir::Send, 2, true, is_call);
                }
            }
            (Obj::Endpoint(e), Dir::Recv) => {
                // rule 3 — the refused-sender sweep: a buffered
                // receiver first walks the send queue head and evicts
                // every sender whose caps its window cannot hold
                // (`pending_send_error` + wake; RECV never errors
                // because of a sender), then pops or blocks against
                // the remainder. An unbuffered receiver sweeps
                // nothing — the consult fits by construction.
                loop {
                    let Some(head) = self.first_live_send_recv(e) else {
                        break;
                    };
                    let hcaps = self.wait(head).unwrap().caps;
                    if self.window_fits(t, hcaps) {
                        break;
                    }
                    self.queue_mut(Obj::Endpoint(e), Dir::Send).retain(|id| *id != head);
                    let owner = self.wait(head).unwrap().owner;
                    if let Some(wm) = self.wait_mut(head) {
                        wm.linked = false;
                        wm.state = WaitState::Pending;
                    }
                    let th = &mut self.threads[owner];
                    th.pending_err = Some(ERR_NO_RECV_SLOTS);
                    th.run = RunState::Ready;
                    self.log.push(Event::ErrorWake { wait: head });
                }
                if let Some(w) = self.first_live_send_recv(e) {
                    self.pop_wait(w, t);
                } else {
                    self.bind(t, obj, Dir::Recv, 0, true, false);
                }
            }
            (Obj::Notif(n), Dir::Wait) => {
                if self.notifs[n].word != 0 {
                    // consume-now: word taken, never enqueued — record a
                    // terminal Delivered wait for audit uniformity.
                    let word = self.notifs[n].word;
                    self.notifs[n].word = 0;
                    let owner_gen = self.threads[t].generation;
                    let seq = self.threads[t].block_seq;
                    let id = self.waits.len();
                    self.waits.push(Some(Wait {
                        owner: t,
                        owner_gen,
                        seq,
                        on: obj,
                        dir: Dir::Wait,
                        state: WaitState::Delivered,
                        linked: false,
                        armed: false,
                        caps: 0,
                        reply: false,
                        is_call: false,
                        peer_call: false,
                        peer: None,
                        peer_gen: None,
                        caps_installed: false,
                        installed_on: None,
                        committed: true,
                        gen_at_commit: None,
                        marked_timeout: false,
                        copyout_ok: Some(true),
                        notif_word: Some(word),
                    }));
                    self.log.push(Event::Consume {
                        wait: id,
                        resolution: WaitState::Delivered,
                    });
                } else {
                    self.bind(t, obj, Dir::Wait, 0, false, false);
                }
            }
            _ => unreachable!("attempt dir/object mismatch"),
        }
    }

    /// IPC-FASE2 — `send_nb`/`receive_nb`: the deliver-or-refuse poll.
    /// The window veto and the refused-sender sweep are byte-identical
    /// to `attempt`'s; the only difference is the empty-queue arm —
    /// instead of `bind`, the caller resolves to `NbWouldBlock` + a
    /// terminal `Erred` record and is never parked.
    fn nb_attempt(&mut self, t: Tid, obj: Obj, dir: Dir) {
        self.attempts += 1;
        match (obj, dir) {
            (Obj::Endpoint(e), Dir::Send) => {
                if let Some(w) = self.first_live_recv(e) {
                    if !self.window_fits(self.wait(w).unwrap().owner, 2) {
                        let receiver = self.wait(w).unwrap().owner;
                        let receiver_caps = self.threads[receiver].caps;
                        let queue_len = self.queue(Obj::Endpoint(e), Dir::Recv).len();
                        self.log.push(Event::WindowRefused {
                            wait: w,
                            receiver,
                            queue_len,
                            receiver_caps,
                        });
                        self.mark_erred(t, obj, dir);
                    } else {
                        self.pop_wait(w, t);
                        let wm = self.wait_mut(w).unwrap();
                        wm.caps = 2;
                        wm.peer_call = false;
                    }
                } else {
                    self.log.push(Event::NbWouldBlock { t, on: obj, dir });
                    self.mark_erred(t, obj, dir);
                }
            }
            (Obj::Endpoint(e), Dir::Recv) => {
                // rule 3 — the refused-sender sweep runs identically:
                // a buffered caller still evicts every sender its
                // window cannot hold before the poll consults the
                // queue.
                loop {
                    let Some(head) = self.first_live_send_recv(e) else {
                        break;
                    };
                    let hcaps = self.wait(head).unwrap().caps;
                    if self.window_fits(t, hcaps) {
                        break;
                    }
                    self.queue_mut(Obj::Endpoint(e), Dir::Send).retain(|id| *id != head);
                    let owner = self.wait(head).unwrap().owner;
                    if let Some(wm) = self.wait_mut(head) {
                        wm.linked = false;
                        wm.state = WaitState::Pending;
                    }
                    let th = &mut self.threads[owner];
                    th.pending_err = Some(ERR_NO_RECV_SLOTS);
                    th.run = RunState::Ready;
                    self.log.push(Event::ErrorWake { wait: head });
                }
                if let Some(w) = self.first_live_send_recv(e) {
                    self.pop_wait(w, t);
                } else {
                    self.log.push(Event::NbWouldBlock { t, on: obj, dir });
                    self.mark_erred(t, obj, dir);
                }
            }
            _ => unreachable!("nb_attempt dir/object mismatch"),
        }
    }

    /// The resolved-with-error terminal record — the same evidence
    /// `attempt`'s window-veto arm pushes for a refused blocking
    /// syscall, reused for both `NbWouldBlock` arms.
    fn mark_erred(&mut self, t: Tid, on: Obj, dir: Dir) {
        let owner_gen = self.threads[t].generation;
        let seq = self.threads[t].block_seq;
        self.waits.push(Some(Wait {
            owner: t,
            owner_gen,
            seq,
            on,
            dir,
            state: WaitState::Erred,
            linked: false,
            armed: false,
            caps: 0,
            reply: false,
            is_call: dir == Dir::Call,
            peer_call: false,
            peer: None,
            peer_gen: None,
            caps_installed: false,
            installed_on: None,
            committed: true,
            gen_at_commit: None,
            marked_timeout: false,
            copyout_ok: None,
            notif_word: None,
        }));
    }

    /// Bind+push a fresh wait — `prepare_waiter` + push under CAP_SPACE:
    /// the per-instance seq bump, the `blocked_on` binding, and the
    /// stale-flag clear all happen here.
    fn bind(&mut self, t: Tid, on: Obj, dir: Dir, caps: u8, armed: bool, is_call: bool) {
        let th = &mut self.threads[t];
        th.block_seq += 1;
        let seq = th.block_seq;
        // prepare_waiter: stale flags die at bind (F-IPC-1-*).
        th.flag_timeout = None;
        th.flag_destroyed = None;
        th.flag_cancelled = None;
        th.flag_reply_lost = None;
        th.pending_err = None;
        th.run = RunState::Blocked;
        let id = self.waits.len();
        th.bound_wait = Some(id);
        self.waits.push(Some(Wait {
            owner: t,
            owner_gen: th.generation,
            seq,
            on,
            dir,
            state: WaitState::Queued,
            linked: true,
            armed,
            caps,
            reply: false,
            is_call,
            peer_call: false,
            peer: None,
            peer_gen: None,
            caps_installed: false,
            installed_on: None,
            committed: false,
            gen_at_commit: None,
            marked_timeout: false,
            copyout_ok: None,
            notif_word: None,
        }));
        self.queue_mut(on, dir).push(id);
        self.log.push(Event::Bind { wait: id, owner: t, on, dir, seq });
    }

    /// `pop_*` — splice dead links off the head, then remove the first
    /// live wait's node and capture `(idx, generation)` for the recheck.
    fn pop_wait(&mut self, w: WaitId, by: Tid) {
        let (on, dir) = (self.wait(w).unwrap().on, self.wait(w).unwrap().dir);
        // drop dead links ahead of the popped node — the production
        // skip-loop unlinks them as it walks.
        loop {
            let head = self.queue(on, dir).first().copied();
            match head {
                Some(id) if id != w => {
                    self.queue_mut(on, dir).remove(0);
                    if let Some(wm) = self.wait_mut(id) {
                        wm.linked = false;
                    }
                }
                _ => break,
            }
        }
        self.queue_mut(on, dir).retain(|id| *id != w);
        let by_gen = self.threads[by].generation;
        let w_mut = self.wait_mut(w).unwrap();
        w_mut.linked = false;
        w_mut.state = WaitState::Popped;
        w_mut.peer = Some(by);
        w_mut.peer_gen = Some(by_gen);
        self.threads[by].in_flight = Some(w);
        self.log.push(Event::Pop { wait: w, by });
    }

    /// T4c recheck under the combined `CAP_SPACE -> THREADS[owner]`
    /// hold: same incarnation, still IPC-blocked, not timed out.
    fn revalidate(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        let owner = &self.threads[wait.owner];
        let ok = owner.occupied
            && owner.generation == wait.owner_gen
            && owner.run == RunState::Blocked
            && owner.bound_wait == Some(w)
            && !wait.marked_timeout
            && owner.flag_timeout.is_none()
            && owner.flag_cancelled.is_none()
            && owner.flag_destroyed.is_none();
        if ok {
            self.wait_mut(w).unwrap().state = WaitState::Validated;
            self.hold = Some(Hold::Commit { wait: w, peer: wait.owner });
            self.log.push(Event::RevalidateOk { wait: w });
        } else {
            // delivery aborted pre-deposit: the node is already
            // unlinked; the owner stays blocked and resolves through
            // its own timeout/cancel path (production never requeues an
            // expired peer).
            self.wait_mut(w).unwrap().state = WaitState::Detached;
            let peer = wait.peer.unwrap();
            self.threads[peer].in_flight = None;
            self.log.push(Event::RevalidateFail { wait: w });
        }
    }

    fn deposit(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        // dir=Recv wait → caps land on the wait's owner (the receiver);
        // dir=Send wait → caps land on the popper (the receiver).
        let target = match wait.dir {
            Dir::Recv => wait.owner,
            _ => wait.peer.unwrap(),
        };
        self.threads[target].caps += wait.caps as u32;
        let wm = self.wait_mut(w).unwrap();
        wm.caps_installed = true;
        wm.installed_on = Some(target);
        wm.state = WaitState::Deposited;
        self.log.push(Event::Deposit { wait: w, on_target: target });
    }

    /// Pre-deposit plan rejection — the send side requeues the popped
    /// receiver at the queue front; the recv side error-wakes the
    /// popped sender. Runs inside the hold; closes it.
    fn abort_deposit(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        let peer = wait.peer.unwrap();
        match wait.dir {
            Dir::Recv => {
                let alive = match wait.on {
                    Obj::Endpoint(e) => self.endpoints[e].alive,
                    Obj::Notif(n) => self.notifs[n].alive,
                };
                if alive {
                    // `push_recv_front` via `with_endpoint_mut`: same
                    // wait instance re-linked at the head (no rebind —
                    // seq unchanged).
                    let wm = self.wait_mut(w).unwrap();
                    wm.state = WaitState::Queued;
                    wm.linked = true;
                    wm.peer = None;
                    self.queue_mut(wait.on, wait.dir).insert(0, w);
                } else {
                    // the cap re-resolve refuses a destroyed object —
                    // no requeue; the popped wait detaches and its
                    // owner resolves through its own armed deadline /
                    // cancel path (it is no longer queue-visible).
                    let wm = self.wait_mut(w).unwrap();
                    wm.state = WaitState::Detached;
                    wm.peer = None;
                }
            }
            Dir::Send | Dir::Call => {
                // `pending_send_error` + unblock — resolves the sender's
                // blocked syscall with the typed error.
                let wm = self.wait_mut(w).unwrap();
                wm.state = WaitState::Pending;
                wm.marked_timeout = false;
                let owner = &mut self.threads[wait.owner];
                owner.pending_err = Some(u64::MAX);
                owner.run = RunState::Ready;
                self.log.push(Event::ErrorWake { wait: w });
            }
            _ => {}
        }
        self.threads[peer].in_flight = None;
        self.hold = None;
        self.log.push(Event::DepositAbort { wait: w });
    }

    fn commit(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        let owner = wait.owner;
        let peer = wait.peer.unwrap();
        let gen_at_commit = self.threads[owner].generation;
        let call_reblock = wait.dir == Dir::Send && wait.is_call;
        let mut spawn_reply_wait = false;
        {
            let wm = self.wait_mut(w).unwrap();
            wm.committed = true;
            wm.gen_at_commit = Some(gen_at_commit);
            wm.marked_timeout = false; // commit disarms the deadline consult
            if call_reblock {
                // CALL sender re-blocks: the wait becomes the caller's
                // queue-less reply wait; the receiver records the
                // debt. The reply phase keeps the deadline armed —
                // production re-arms `arm_ipc_timeout_from_frame`
                // before `block_current(BlockedOnReceive)`
                // (syscall/mod.rs), so the reply wait can lapse.
                wm.state = WaitState::Detached;
                wm.reply = true;
                wm.linked = false;
            } else {
                wm.state = WaitState::Pending;
            }
        }
        if call_reblock {
            // CALL sender re-blocks: the wait becomes the caller's
            // queue-less reply wait; the receiver records the debt.
            self.threads[peer].reply_owed = Some(owner);
            self.log.push(Event::ReplySpawn { call: w, reply_wait: w });
        } else {
            self.threads[owner].pending = Some(w);
            if wait.peer_call {
                // The popper called: the delivered receiver owes it a
                // reply — but only while the popper is still the same
                // incarnation mid-syscall (Ready, unbound, unflagged).
                // A recycled/rebound caller's pop context died with it.
                let caller = peer;
                let ct = &self.threads[caller];
                let caller_ok = ct.occupied
                    && Some(ct.generation) == wait.peer_gen
                    && ct.run == RunState::Ready
                    && ct.bound_wait.is_none()
                    && ct.flag_timeout.is_none()
                    && ct.flag_destroyed.is_none()
                    && ct.flag_cancelled.is_none();
                if caller_ok {
                    spawn_reply_wait = true;
                }
            }
            if spawn_reply_wait {
                let caller = peer;
                let seq = self.threads[caller].block_seq + 1;
                self.threads[caller].block_seq = seq;
                let id = self.waits.len();
                self.waits.push(Some(Wait {
                    owner: caller,
                    owner_gen: self.threads[caller].generation,
                    seq,
                    on: wait.on,
                    dir: Dir::Wait,
                    state: WaitState::Detached,
                    linked: false,
                    armed: true,
                    caps: 0,
                    reply: true,
                    is_call: false,
                    peer_call: false,
                    peer: Some(owner),
                    peer_gen: Some(self.threads[owner].generation),
                    caps_installed: false,
                    installed_on: None,
                    // born mid-commit: the reply leg's own commit is
                    // `reply_deliver`, still ahead of it.
                    committed: false,
                    gen_at_commit: Some(gen_at_commit),
                    marked_timeout: false,
                    copyout_ok: None,
                    notif_word: None,
                }));
                let ct = &mut self.threads[caller];
                ct.run = RunState::Blocked;
                ct.bound_wait = Some(id);
                self.threads[owner].reply_owed = Some(caller);
                self.log.push(Event::ReplySpawn { call: w, reply_wait: id });
            }
        }
        self.threads[peer].in_flight = None;
        self.hold = None;
        self.log.push(Event::Commit { wait: w, gen_at_commit });
    }

    fn unblock(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        let owner = &mut self.threads[wait.owner];
        if owner.run == RunState::Blocked {
            owner.run = RunState::Ready;
        }
        self.log.push(Event::Unblock { wait: w });
    }

    /// The resumed owner's consume — the syscall-resume flag order is
    /// `timeout -> destroyed -> cancelled -> pending` (production clears
    /// the sibling wake classes at each consume). `copyout_ok=false` is
    /// the C3 arm: caps stay installed, the message is lost.
    fn consume(&mut self, w: WaitId, copyout_ok: bool) {
        let wait = self.wait(w).unwrap().clone();
        let t = wait.owner;
        // consume-side unlink of a still-linked node.
        if wait.linked {
            self.queue_mut_of(w);
            if let Some(wm) = self.wait_mut(w) {
                wm.linked = false;
            }
        }
        let th = &self.threads[t];
        let resolution = if th.flag_timeout.is_some() {
            WaitState::TimedOut
        } else if th.flag_destroyed.is_some() {
            WaitState::Destroyed
        } else if th.flag_cancelled.is_some() {
            // F-SCH-REV-1-4: a committed install outranks the cancel
            // flag — the flag is consumed stale and the payload stands.
            if th.pending.is_some() { WaitState::Delivered } else { WaitState::Cancelled }
        } else if th.flag_reply_lost.is_some() {
            // IPC-FASE3: the reply-loss wake — after the cancel class,
            // before the payload classes: a reply wait whose server
            // pairing tore resolves to `SYS_ERR_IPC_REPLY_LOST` even
            // when a stale flag names it (mutual exclusion clears the
            // losers).
            WaitState::Erred
        } else if th.pending == Some(w) {
            WaitState::Delivered
        } else if th.pending_err.is_some() {
            // the `pending_send_error` wake — a typed error, not a
            // delivery.
            WaitState::Erred
        } else {
            unreachable!("consume enabled without a resolution");
        };
        // A mid-delivery consume: the owner's own resolution wins and
        // the in-flight peer's commit-leg recheck is refused on the
        // same evidence (post-consume the owner is unbound / unflagged
        // — `tcb.state != expected_state` fails either way). Tear the
        // doomed delivery down with it.
        if wait.state == WaitState::Popped {
            if let Some(peer) = wait.peer {
                self.threads[peer].in_flight = None;
                self.log.push(Event::RevalidateFail { wait: w });
            }
            if matches!(self.hold, Some(Hold::Commit { wait: hw, .. }) if hw == w) {
                self.hold = None;
            }
        }
        let th = &mut self.threads[t];
        th.pending = None;
        th.pending_err = None;
        // the wake classes are mutually exclusive — consume clears all.
        th.flag_timeout = None;
        th.flag_destroyed = None;
        th.flag_cancelled = None;
        th.flag_reply_lost = None;
        th.bound_wait = None;
        if resolution == WaitState::Delivered {
            if let Some(wm) = self.wait_mut(w) {
                wm.copyout_ok = Some(copyout_ok);
            }
        }
        if let Some(wm) = self.wait_mut(w) {
            wm.state = resolution;
        }
        self.log.push(Event::Consume { wait: w, resolution });
    }

    /// Timer drain: mark `ipc_timed_out` + Ready on a still-blocked
    /// armed wait; the node itself is not touched here (production
    /// defers the unlink to the (blocked_on, seq)-keyed purge backlog,
    /// and the consume's own unlink is the backstop).
    fn timer_fire(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        let th = &mut self.threads[wait.owner];
        th.flag_timeout = Some(wait.seq);
        th.run = RunState::Ready;
        let wm = self.wait_mut(w).unwrap();
        wm.marked_timeout = true;
        if wm.linked && self.purges.len() < MAX_PURGES {
            self.purges.push(Purge {
                thread: wait.owner,
                on: wait.on,
                seq: wait.seq,
                stamped_for: w,
            });
            self.log.push(Event::PurgeArm { wait: w, on: wait.on, seq: wait.seq });
        }
        self.log.push(Event::TimerFire { wait: w, seq: wait.seq });
    }

    /// Fire one deferred purge — applies only while the thread's
    /// CURRENT binding still names `(on, seq)`; a same-object rebind
    /// (fresh seq) refuses the stale purge.
    fn fire_purge(&mut self, idx: usize) {
        let p = self.purges.remove(idx);
        let th = &self.threads[p.thread];
        let hit = th
            .bound_wait
            .and_then(|w| self.wait(w))
            .filter(|w| w.on == p.on && w.seq == p.seq)
            .map(|w| (w.on, w.seq));
        match hit {
            Some((on, _seq)) => {
                let w = th.bound_wait.unwrap();
                self.queue_mut_of(w);
                if let Some(wm) = self.wait_mut(w) {
                    wm.linked = false;
                }
                self.log.push(Event::PurgeHit { wait: w, on, seq: p.seq });
            }
            None => {
                let found = th
                    .bound_wait
                    .and_then(|w| self.wait(w).map(|w| w.seq));
                self.log.push(Event::PurgeStale { on: p.on, seq: p.seq, found });
            }
        }
    }

    /// `suspend_thread` on a blocked thread — marks Suspended under
    /// CQ+THREADS[t]; the queue unlink is the post-hold CAP_SPACE step
    /// (`unlinks` obligation), so the mark can land inside a foreign
    /// commit hold exactly as production allows.
    fn suspend(&mut self, t: Tid) {
        let bound = self.threads[t].bound_wait;
        // IPC-FASE3 (F-IPC3-REV-1): a reply-bound wait IS a committed
        // install — production's suspend gate refuses the cancel arm
        // while `reply_thread.is_some()` (scheduler.rs:3459), so the
        // model's `committed` term covers `w.reply`.
        let committed = bound
            .and_then(|w| self.wait(w))
            .map(|w| w.committed || w.reply)
            .unwrap_or(false);
        let wait_seq = bound.and_then(|w| self.wait(w).map(|w| w.seq));
        let linked = bound
            .and_then(|w| self.wait(w).map(|w| w.linked))
            .unwrap_or(false);
        let th = &mut self.threads[t];
        th.run = RunState::Suspended;
        // F-SCH-REV-1-4: a committed install outranks the cancel —
        // no flag when pending is already installed.
        if bound.is_some() && !committed && th.pending.is_none() {
            th.flag_cancelled = wait_seq;
        }
        if linked {
            self.unlinks.push(t);
        }
        self.log.push(Event::Suspend { owner: t, wait: bound });
        // IPC-FASE3: suspending a server kills its reply channel —
        // the post-hold `wake_reply_waiters_of` sweep arms the typed
        // REPLY_LOST wake on every client still paired to it.
        self.lose_reply_waiters(t);
    }

    /// The suspend mark's post-hold unlink — `remove_thread_from_ipc_queues`
    /// consults the thread's CURRENT `blocked_on` (object identity, no seq).
    fn unlink_waiter(&mut self, t: Tid) {
        self.unlinks.retain(|x| *x != t);
        let Some(w) = self.threads[t].bound_wait else { return };
        if self.wait(w).map(|w| w.linked).unwrap_or(false) {
            self.queue_mut_of(w);
            self.wait_mut(w).unwrap().linked = false;
        }
    }

    fn resume(&mut self, t: Tid) {
        self.threads[t].run = RunState::Ready;
        self.log.push(Event::Resume { owner: t });
    }

    /// `delete_thread` + re-incarnation: every live wait of the old
    /// generation dies unlinked; the slot restarts at `generation+1`.
    fn recycle(&mut self, t: Tid) {
        let old_gen = self.threads[t].generation;
        // nodes die with the owner — production purges the links at
        // delete; collect then drop every queue entry naming this
        // slot's old-incarnation waits.
        let dead: Vec<WaitId> = self
            .waits
            .iter()
            .enumerate()
            .filter_map(|(id, o)| {
                o.as_ref().and_then(|w| {
                    (w.owner == t && w.owner_gen == old_gen && !w.state.terminal())
                        .then_some(id)
                })
            })
            .collect();
        for ep in self.endpoints.iter_mut() {
            ep.send_q.retain(|id| !dead.contains(id));
            ep.recv_q.retain(|id| !dead.contains(id));
        }
        for nf in self.notifs.iter_mut() {
            nf.wait_q.retain(|id| !dead.contains(id));
        }
        for id in dead {
            self.waits[id] = None;
        }
        // An in-flight delivery the slot was mid-way through dies with
        // the syscall context: the popped wait detaches (its owner
        // resolves through its own armed deadline/cancel path).
        if let Some(w) = self.threads[t].in_flight {
            if let Some(wm) = self.wait_mut(w) {
                if wm.state == WaitState::Popped {
                    wm.state = WaitState::Detached;
                    wm.peer = None;
                    wm.peer_gen = None;
                }
            }
        }
        // IPC-FASE3: the slot's death sweeps its reply waiters BEFORE
        // the incarnation resets — `wake_reply_waiters_of` under
        // delete/mark_dying/fault-reply arms REPLY_LOST on every client
        // whose pairing still names this slot.
        self.lose_reply_waiters(t);
        let th = &mut self.threads[t];
        th.generation += 1;
        th.recycles += 1;
        th.run = RunState::Ready;
        th.bound_wait = None;
        th.flag_timeout = None;
        th.flag_destroyed = None;
        th.flag_cancelled = None;
        th.flag_reply_lost = None;
        th.pending = None;
        th.pending_err = None;
        th.reply_owed = None;
        th.in_flight = None;
        // the buffer binding dies with the TCB slot.
        th.window = None;
        // stale purge backlog entries die — they name the old
        // incarnation's waits and can only refuse from here on.
        self.purges.retain(|p| p.thread != t);
        self.unlinks.retain(|x| *x != t);
        self.log.push(Event::Recycle { slot: t, old_gen, new_gen: th.generation });
    }

    /// `signal`: OR the word, then drain the first live waiter —
    /// `signal_and_consume` runs the consume under the same hold.
    fn signal(&mut self, n: usize) {
        self.notifs[n].word |= 1;
        // splice dead links off the head exactly like pop_wait.
        while let Some(&id) = self.notifs[n].wait_q.first() {
            let w = self.wait(id).unwrap().clone();
            if self.dead_link(id, &w) || w.state.terminal() {
                self.notifs[n].wait_q.remove(0);
                self.wait_mut(id).unwrap().linked = false;
                continue;
            }
            break;
        }
        if let Some(&id) = self.notifs[n].wait_q.first() {
            self.notifs[n].wait_q.remove(0);
            let word = self.notifs[n].word;
            self.notifs[n].word = 0;
            let wm = self.wait_mut(id).unwrap();
            wm.linked = false;
            wm.notif_word = Some(word);
            wm.committed = true;
            wm.state = WaitState::Pending;
            let owner = wm.owner;
            let th = &mut self.threads[owner];
            th.pending = Some(id);
            if th.run == RunState::Blocked {
                th.run = RunState::Ready;
            }
            self.log.push(Event::Signal { notif: n });
        }
    }

    /// A receiver's reply resolves the caller's queue-less reply wait —
    /// the same generation/state recheck as any commit.
    fn reply_deliver(&mut self, w: WaitId) {
        let wait = self.wait(w).unwrap().clone();
        // IPC-FASE1 rule 6 — the caller's window is consulted before
        // anything else: a reply whose caps do not fit refuses the
        // leg outright — the server resolves `NO_RECV_SLOTS`
        // immediately, the reply target is NOT consumed
        // (`reply_owed` stands), and a `SYS_REPLY_RECV` never reaches
        // its receive half on this refusal.
        if !self.window_fits(wait.owner, REPLY_CAPS) {
            self.log.push(Event::ReplyRefused { wait: w });
            return;
        }
        let owner = &self.threads[wait.owner];
        let ok = owner.occupied
            && owner.generation == wait.owner_gen
            && owner.run == RunState::Blocked
            && owner.bound_wait == Some(w)
            && !wait.marked_timeout
            && owner.flag_timeout.is_none()
            && owner.flag_cancelled.is_none()
            && owner.flag_destroyed.is_none();
        if let Some(recv) = wait.peer {
            self.threads[recv].reply_owed = None;
        }
        if ok {
            let wm = self.wait_mut(w).unwrap();
            wm.committed = true;
            wm.state = WaitState::Pending;
            let th = &mut self.threads[wait.owner];
            th.pending = Some(w);
            th.run = RunState::Ready;
            self.log.push(Event::ReplyDeliver { wait: w });
        } else {
            // IPC-FASE3: the reply leg's discard arm — the owed
            // binding was already consumed; when the client's pairing
            // still names the server (its bound wait is this reply
            // wait) tear it down: `reply_thread` consumed
            // (`w.peer = None`), `ipc_reply_lost` armed, the armed
            // deadline disarmed. A suspended owner keeps the flag and
            // resolves it at resume; a blocked one unblocks now.
            let owner = wait.owner;
            if self.threads[owner].bound_wait == Some(w) {
                // IPC-FASE3 (F-IPC3-REV-2): the pairing tears for every
                // matching target, but the loss wake arms only while
                // the owner is still parked in the wait — Suspended is
                // the only in-wait state this arm can meet (a live
                // Blocked owner satisfies `ok` above and delivers; an
                // exited owner gets no flag — it would fire on its
                // next unrelated wait).
                let th = &mut self.threads[owner];
                if th.run == RunState::Suspended {
                    th.flag_reply_lost = Some(wait.seq);
                }
                if th.run == RunState::Blocked {
                    th.run = RunState::Ready;
                }
                if let Some(wm) = self.wait_mut(w) {
                    wm.peer = None;
                    wm.armed = false;
                }
                if let Some(recv) = wait.peer {
                    self.log.push(Event::ReplyLost { wait: w, server: recv });
                }
            }
        }
    }

    /// IPC-FASE3 — `wake_reply_waiters_of`: arm the reply-loss wake on
    /// every client whose reply pairing still names `server`
    /// (`reply_thread == Some(server)` ≡ `w.reply && Detached &&
    /// w.peer == Some(server)` and the owner still bound to the wait —
    /// a consumed client's pairing died at its consume). The flag is
    /// armed and the pairing consumed inside the mark; only a Blocked
    /// owner unblocks (the suspended arm resolves at its resume).
    fn lose_reply_waiters(&mut self, server: Tid) {
        let waiters: Vec<WaitId> = self
            .waits
            .iter()
            .enumerate()
            .filter_map(|(id, o)| {
                o.as_ref().and_then(|w| {
                    (w.reply
                        && w.state == WaitState::Detached
                        && w.peer == Some(server)
                        && self.threads[w.owner].occupied
                        && self.threads[w.owner].bound_wait == Some(id)
                        && matches!(
                            self.threads[w.owner].run,
                            RunState::Blocked | RunState::Suspended
                        ))
                    .then_some(id)
                })
            })
            .collect();
        for id in waiters {
            let owner = self.wait(id).unwrap().owner;
            let seq = self.wait(id).unwrap().seq;
            {
                let wm = self.wait_mut(id).unwrap();
                wm.peer = None;
                // the sweep disarms the armed deadline under the same
                // mark — a queued TimerEvent dies unmatched.
                wm.armed = false;
            }
            let th = &mut self.threads[owner];
            th.flag_reply_lost = Some(seq);
            if th.run == RunState::Blocked {
                th.run = RunState::Ready;
            }
            self.log.push(Event::ReplyLost { wait: id, server });
        }
    }
}

#[cfg(test)]
mod smoke {
    use super::*;

    #[test]
    fn fresh_model_enables_attempts_and_destroys_only() {
        let m = Model::new();
        let acts = m.enabled();
        assert!(acts.iter().all(|a| matches!(
            a,
            Action::Attempt { .. }
                | Action::NbAttempt { .. }
                | Action::Destroy { .. }
                | Action::Signal { .. }
                | Action::SetWindow { .. }
        )));
    }

    #[test]
    fn simple_rendezvous_delivers() {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        // receiver's wait got popped by the send.
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Pending);
        m.step(Action::Unblock { wait: 0 });
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Delivered);
        assert_eq!(m.threads[0].caps, 2); // sender delivered 2 caps to receiver
    }

    // ── IPC-FASE1 — the window veto + I7 directed interleavings ─────

    /// Veto BEFORE the timeout mark: the check consults a still-queued
    /// receiver, refuses, and the receiver's later timeout proceeds
    /// untouched (queue and CSpace never moved).
    #[test]
    fn directed_veto_before_timeout_receiver_unmoved() {
        let mut m = Model::new();
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        // the veto: sender's 2 caps vs window 0 → refused, no pop.
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert!(matches!(
            m.log.last(),
            Some(Event::WindowRefused { wait: 0, receiver: 0, queue_len: 1, receiver_caps: 0 })
        ));
        // I7 evidence: receiver still Queued+linked, sender Erred.
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        assert!(m.wait(0).unwrap().linked);
        assert_eq!(m.wait(1).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[0].caps, 0);
        // the armed receiver's timeout then proceeds untouched.
        m.step(Action::TimerFire { wait: 0 });
        m.step(Action::FirePurge { idx: 0 });
        assert!(!m.wait(0).unwrap().linked);
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::TimedOut);
        // a fresh buffered receiver with room receives normally.
        m.step(Action::SetWindow { t: 0, window: Some(1) });
        // window 1 < 2 still refuses; unbind instead.
        m.step(Action::SetWindow { t: 0, window: None });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(2).unwrap().state, WaitState::Popped);
    }

    /// Timeout mark BEFORE the veto consult: the doomed receiver is
    /// still the head candidate (production pops consult `is_bound_here`
    /// + `dying` only), so the veto still refuses against it; the
    /// deferred purge then unlinks it and the next send binds.
    #[test]
    fn directed_timeout_then_veto_dead_candidate_still_vetoes() {
        let mut m = Model::new();
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::TimerFire { wait: 0 });
        // the mark landed, the node still heads the queue — the veto
        // consults it (the purge is deferred, the consume not run).
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert!(matches!(
            m.log.last(),
            Some(Event::WindowRefused { wait: 0, .. })
        ));
        m.step(Action::FirePurge { idx: 0 });
        assert!(!m.wait(0).unwrap().linked);
        // now the queue is empty — a retry binds as a blocked send.
        m.step(Action::Attempt { t: 2, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(2).unwrap().state, WaitState::Queued);
        assert_eq!(m.threads[2].run, RunState::Blocked);
    }

    /// The refused-sender sweep (rule 3): a buffered receiver whose
    /// window cannot hold the head sender's caps evicts it with
    /// `pending_send_error`, then blocks against the emptied queue.
    #[test]
    fn directed_recv_sweep_wakes_refused_sender_receiver_blocks() {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued); // sender parked
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        // the sender was swept out with the typed error…
        assert_eq!(m.wait(0).unwrap().state, WaitState::Pending);
        assert_eq!(m.threads[1].pending_err, Some(ERR_NO_RECV_SLOTS));
        assert_eq!(m.threads[1].run, RunState::Ready);
        // …and the receiver blocked — RECV never errors on a sender.
        let recv_wait = (0..m.waits.len()).find(|id| {
            m.wait(*id).map(|w| w.dir == Dir::Recv).unwrap_or(false)
        });
        assert_eq!(recv_wait, Some(1));
        assert_eq!(m.wait(1).unwrap().state, WaitState::Queued);
        // the swept sender consumes its typed error.
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Erred);
    }

    /// Rule 6 — the reply leg's window consult: a client whose window
    /// cannot hold the reply caps refuses the leg; the reply target
    /// stands unconsumed.
    #[test]
    fn directed_reply_leg_window_refused_target_stands() {
        let mut m = Model::new();
        // client binds a small window, calls; server is blocked in recv.
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Call });
        // the call delivered (call's own caps fit? caps=2 > window 0 —
        // the CALL's own delivery consults the RECEIVER's window, not
        // the caller's: receiver 1 is unbuffered → fits).
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        // caller re-blocked as a reply wait (queue-less).
        let reply_id = (0..m.waits.len())
            .find(|id| m.wait(*id).map(|w| w.reply).unwrap_or(false))
            .expect("reply wait spawned");
        assert_eq!(m.wait(reply_id).unwrap().state, WaitState::Detached);
        // the server's reply consults the CLIENT's window — 0 < 1
        // refuses the leg; the reply target is not consumed.
        m.step(Action::ReplyDeliver { wait: reply_id });
        assert!(matches!(m.log.last(), Some(Event::ReplyRefused { .. })));
        assert_eq!(m.wait(reply_id).unwrap().state, WaitState::Detached);
        assert_eq!(m.threads[1].reply_owed, Some(0));
    }

    // ── IPC-FASE3 — reply-loss wake + torn-pairing discard ─────────

    /// Call-and-pair helper: client t=0 calls a blocked server t=1;
    /// returns the spawned reply wait's id. Post-state: server's recv
    /// wait Pending (not yet consumed), client's reply wait Detached,
    /// `threads[1].reply_owed == Some(0)`.
    fn call_pair() -> (Model, WaitId) {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Call });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        let reply_id = (0..m.waits.len())
            .find(|id| m.wait(*id).map(|w| w.reply).unwrap_or(false))
            .expect("reply wait spawned");
        assert_eq!(m.wait(reply_id).unwrap().state, WaitState::Detached);
        assert_eq!(m.threads[1].reply_owed, Some(0));
        assert_eq!(m.threads[0].run, RunState::Blocked);
        (m, reply_id)
    }

    /// Server suspended while the client reply-waits: the sweep arms
    /// `flag_reply_lost` on the client, tears the pairing, disarms the
    /// armed deadline, and unblocks the client — the consume resolves
    /// the typed error (Erred), never a wait-forever.
    #[test]
    fn directed_reply_lost_server_suspend_wakes_client() {
        let (mut m, rw) = call_pair();
        let seq = m.wait(rw).unwrap().seq;
        // the server is still blocked on its pending recv wait — the
        // suspend mark + the post-hold reply-loss sweep are one step.
        m.step(Action::Suspend { t: 1 });
        assert_eq!(m.threads[1].run, RunState::Suspended);
        assert!(matches!(
            m.log.last(),
            Some(Event::ReplyLost { wait, server: 1 }) if *wait == rw
        ));
        assert_eq!(m.threads[0].flag_reply_lost, Some(seq));
        assert_eq!(m.wait(rw).unwrap().peer, None);
        assert!(!m.wait(rw).unwrap().armed);
        assert_eq!(m.threads[0].run, RunState::Ready);
        // the torn pairing can never deliver — ReplyDeliver is dead.
        assert!(!m.is_enabled(&Action::ReplyDeliver { wait: rw }));
        m.step(Action::Consume { wait: rw });
        assert_eq!(m.wait(rw).unwrap().state, WaitState::Erred);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// Same shape via slot recycle (server death): the client's reply
    /// wait resolves REPLY_LOST, the recycled slot owes nothing.
    #[test]
    fn directed_reply_lost_server_recycle_wakes_client() {
        let (mut m, rw) = call_pair();
        let seq = m.wait(rw).unwrap().seq;
        m.step(Action::Recycle { t: 1 });
        // the sweep's arm precedes the Recycle event it ran inside.
        assert!(m.log.iter().any(|e| matches!(
            e,
            Event::ReplyLost { wait, server: 1 } if *wait == rw
        )));
        assert_eq!(m.threads[0].flag_reply_lost, Some(seq));
        assert_eq!(m.threads[0].run, RunState::Ready);
        assert_eq!(m.threads[1].reply_owed, None);
        assert!(!m.is_enabled(&Action::ReplyDeliver { wait: rw }));
        m.step(Action::Consume { wait: rw });
        assert_eq!(m.wait(rw).unwrap().state, WaitState::Erred);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// Torn-pairing discard: the reply leg's commit consult finds the
    /// client suspended — the reply-bound wait is a committed install
    /// so no cancel flag arms (production's `reply_thread.is_none()`
    /// gate). The discard tears the pairing and arms the reply-loss
    /// flag; the suspended client resolves `SYS_ERR_IPC_REPLY_LOST`
    /// (Erred) at its resume consume.
    #[test]
    fn directed_reply_discard_on_torn_pairing() {
        let (mut m, rw) = call_pair();
        m.step(Action::Suspend { t: 0 });
        assert_eq!(m.threads[0].run, RunState::Suspended);
        assert!(m.threads[0].flag_cancelled.is_none());
        // the server's reply leg still sees the owed binding — it runs
        // the discard arm: pairing torn, loss flag armed on the
        // suspended client (resolves at resume).
        m.step(Action::ReplyDeliver { wait: rw });
        assert!(matches!(
            m.log.last(),
            Some(Event::ReplyLost { wait, server: 1 }) if *wait == rw
        ));
        assert_eq!(m.wait(rw).unwrap().peer, None);
        assert!(m.threads[0].flag_reply_lost.is_some());
        assert_eq!(m.threads[0].run, RunState::Suspended);
        assert_eq!(m.threads[1].reply_owed, None);
        m.step(Action::Resume { t: 0 });
        m.step(Action::Consume { wait: rw });
        // the reply-loss class owns the consume — no cancel flag ever
        // armed on a reply-bound wait (production resolves
        // SYS_ERR_IPC_REPLY_LOST = WaitState::Erred).
        assert_eq!(m.wait(rw).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[0].flag_reply_lost, None);
        assert!(crate::explore::check(&m).is_empty());
    }

    // ── IPC-FASE2 — the non-blocking doors + I8 directed pins ───────

    /// NBSEND on an empty endpoint resolves would-block: the caller
    /// never parks — `Ready`+unbound, the only evidence a terminal
    /// `Erred` record and the `NbWouldBlock` event.
    #[test]
    fn directed_nb_send_would_block_caller_untouched() {
        let mut m = Model::new();
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert!(matches!(
            m.log.last(),
            Some(Event::NbWouldBlock { t: 0, on: Obj::Endpoint(0), dir: Dir::Send })
        ));
        assert_eq!(m.wait(0).unwrap().state, WaitState::Erred);
        assert!(!m.wait(0).unwrap().linked);
        assert!(!m.wait(0).unwrap().armed);
        assert_eq!(m.threads[0].run, RunState::Ready);
        assert_eq!(m.threads[0].bound_wait, None);
        assert!(m.endpoints[0].send_q.is_empty());
        assert!(crate::explore::check(&m).is_empty());
    }

    /// NBRECV on an empty endpoint — same refusal shape.
    #[test]
    fn directed_nb_recv_would_block_caller_untouched() {
        let mut m = Model::new();
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert!(matches!(
            m.log.last(),
            Some(Event::NbWouldBlock { t: 0, dir: Dir::Recv, .. })
        ));
        assert_eq!(m.wait(0).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[0].run, RunState::Ready);
        assert_eq!(m.threads[0].bound_wait, None);
        assert!(m.endpoints[0].recv_q.is_empty());
        assert!(crate::explore::check(&m).is_empty());
    }

    /// An NB send to a parked receiver delivers verbatim — the same
    /// pop → revalidate → commit pipeline as the blocking door.
    #[test]
    fn directed_nb_send_delivers_through() {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        m.step(Action::NbAttempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        // the NB sender left no record — it resolved immediately.
        assert_eq!(m.threads[1].run, RunState::Ready);
        assert_eq!(m.threads[1].bound_wait, None);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        m.step(Action::Unblock { wait: 0 });
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Delivered);
        assert_eq!(m.threads[0].caps, 2);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// An NB recv pops a parked sender — the sweep fits, the same
    /// commit pipeline delivers.
    #[test]
    fn directed_nb_recv_pops_queued_sender() {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Popped);
        assert_eq!(m.threads[0].run, RunState::Ready);
        m.step(Action::Revalidate { wait: 0 });
        m.step(Action::Deposit { wait: 0 });
        m.step(Action::Commit { wait: 0 });
        m.step(Action::Unblock { wait: 0 });
        m.step(Action::Consume { wait: 0 });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Delivered);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// The window veto fires identically on the NB door: a buffered
    /// receiver whose window refuses is never popped — NO_RECV_SLOTS,
    /// not WOULD_BLOCK.
    #[test]
    fn directed_nb_send_window_veto_identical() {
        let mut m = Model::new();
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::Attempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        m.step(Action::NbAttempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert!(matches!(
            m.log.last(),
            Some(Event::WindowRefused { wait: 0, receiver: 0, .. })
        ));
        // receiver still queued; the NB sender resolved refused.
        assert_eq!(m.wait(0).unwrap().state, WaitState::Queued);
        assert_eq!(m.wait(1).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[1].run, RunState::Ready);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// The refused-sender sweep runs on NBRECV too: a buffered caller
    /// evicts the non-fitting sender, then finds the queue empty and
    /// resolves would-block — the sender still learns NO_RECV_SLOTS.
    #[test]
    fn directed_nb_recv_sweep_then_would_block() {
        let mut m = Model::new();
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        m.step(Action::SetWindow { t: 0, window: Some(0) });
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        // swept sender parked-error'd exactly like RECV's sweep…
        assert_eq!(m.wait(0).unwrap().state, WaitState::Pending);
        assert_eq!(m.threads[1].pending_err, Some(ERR_NO_RECV_SLOTS));
        // …and the NB caller resolved would-block, never parked.
        assert!(matches!(
            m.log.last(),
            Some(Event::NbWouldBlock { t: 0, dir: Dir::Recv, .. })
        ));
        assert_eq!(m.wait(1).unwrap().state, WaitState::Erred);
        assert_eq!(m.threads[0].run, RunState::Ready);
        assert_eq!(m.threads[0].bound_wait, None);
        assert!(crate::explore::check(&m).is_empty());
    }

    /// NB attempts exist only on endpoint Send/Recv — Call/Wait dirs
    /// and notification objects are never enabled.
    #[test]
    fn directed_nb_attempt_surface_is_send_recv_only() {
        let m = Model::new();
        for dir in [Dir::Call, Dir::Wait] {
            assert!(!m.is_enabled(&Action::NbAttempt {
                t: 0,
                obj: Obj::Endpoint(0),
                dir
            }));
        }
        assert!(!m.is_enabled(&Action::NbAttempt {
            t: 0,
            obj: Obj::Notif(0),
            dir: Dir::Wait
        }));
        assert!(!m.is_enabled(&Action::NbAttempt {
            t: 0,
            obj: Obj::Notif(0),
            dir: Dir::Recv
        }));
    }

    /// A would-blocked caller is immediately re-attemptable — the poll
    /// left nothing behind (I8's the poll's own evidence).
    #[test]
    fn directed_nb_would_block_then_retry_succeeds() {
        let mut m = Model::new();
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert_eq!(m.wait(0).unwrap().state, WaitState::Erred);
        // a send parks…
        m.step(Action::Attempt { t: 1, obj: Obj::Endpoint(0), dir: Dir::Send });
        assert_eq!(m.wait(1).unwrap().state, WaitState::Queued);
        // …and the SAME caller polls again — now it delivers.
        m.step(Action::NbAttempt { t: 0, obj: Obj::Endpoint(0), dir: Dir::Recv });
        assert_eq!(m.wait(1).unwrap().state, WaitState::Popped);
        m.step(Action::Revalidate { wait: 1 });
        m.step(Action::Deposit { wait: 1 });
        m.step(Action::Commit { wait: 1 });
        m.step(Action::Unblock { wait: 1 });
        m.step(Action::Consume { wait: 1 });
        assert_eq!(m.wait(1).unwrap().state, WaitState::Delivered);
        assert!(crate::explore::check(&m).is_empty());
    }
}
