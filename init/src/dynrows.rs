//! Lane-03 dynamic-spawn row model — pure bookkeeping, no syscalls.
//!
//! The spawn service (`init/src/main.rs` spawn-srv block) owns one
//! `DynRows` table on its service thread; every request serializes on
//! the spawn endpoint so the table is single-accessor. This module is
//! the *decision* half of the lifecycle only — which row to hand out,
//! which state transitions a kill/exit/sweep drives — kept free of cap
//! syscalls so the exact state machine is host-testable
//! (`init/tests/exec-loader-host` mounts this file by `#[path]`).
//!
//! Lifecycle contract:
//!   FREE ──alloc_row──▶ LIVE ──kill()/dead-probe──▶ DRAINING ──reap──▶ FREE
//!                                                   │
//!                                          N failed reaps
//!                                                   ▼
//!                                            DEAD (terminal)
//!
//! - `FREE`: allocatable. `alloc_row` hands out the LOWEST free index so
//!   a killed row 0 is the next row granted — the kill→spawn slot-reuse
//!   proof rides on this ordering.
//! - `LIVE`: a bound child thread exists. `mark_live` records the name;
//!   `tcb_warm` says the row's TCB cap (251+row*10) already holds an
//!   unbound-but-live TCB *object* from a previous generation — TCB
//!   objects are scheduler-managed and never freed, so respawn rebinds
//!   it via `tcb_create` instead of leaking a registry slot per cycle.
//! - `DRAINING`: the thread is dead (deleted or exited) but authority
//!   removal is in flight — the child CNode subtree plus the init-side
//!   endpoint/scratch mint roots still need their revokes confirmed.
//!   `finish_drain` graduates the row back to FREE once the caller's
//!   revoke pass reports clean. While DRAINING the row is invisible to
//!   `alloc_row` (a spawn can never alias a dying generation's caps)
//!   and refuses a second `kill` — the in-flight drain already owns
//!   the teardown, so `spawn_op_kill` answers SPAWN_REPLY_DRAINING
//!   instead of running a concurrent revoke pass.
//! - `DEAD`: terminal. The revoke pass reported a refusal
//!   (`u64::MAX`) on `DRAIN_RETRY_MAX` consecutive sweeps. Every
//!   u64::MAX the kernel's `SYS_CNODE_REVOKE` can return names a
//!   PERMANENT condition — "target slot is empty", "no CDT node",
//!   "invalid CDT node", "slot out of range" (cap/space.rs
//!   `revoke_cap_in_slot` has no transient refusal: CAP_SPACE is
//!   serialized per-syscall, so there is no lock-contention retry
//!   class). Worse, an already-cleared slot keeps answering "empty"
//!   on every later pass, so one MAX on pass 1 guarantees MAX on
//!   every pass — an unbounded DRAINING row would be a livelock, not
//!   a grace period. `note_reap_failure` counts the failed passes
//!   and transitions DRAINING → DEAD at the bound: the row is never
//!   reallocated (a stale cap could still occupy its slots and would
//!   collide with retype), stops burning sweep syscalls, and `tasks`
//!   reports the honest verdict instead of an eternal "draining".
//!
//! Exit-cause reporting (lane-03 round-4):
//!   The kernel's post-mortem surface is deliberately thin: once a
//!   thread generation dies, the only observable residue is the dead
//!   TCB *binding* (the sweep's `spawn_row_alive` probe). A dead
//!   binding cannot distinguish SYS_PROCESS_EXIT from an external
//!   SYS_TCB_DELETE — the pending-exit record (`PENDING_EXIT_VSPACES`)
//!   carries (thread_idx, generation, vspace) only, no cause bit, and
//!   is kernel-internal anyway. What IS distinguishable is WHO drove
//!   the teardown on this table's single accessor: `spawn_op_kill`
//!   records `DYN_CAUSE_KILLED` when its SYS_TCB_DELETE succeeds; the
//!   sweep's dead-probe records `DYN_CAUSE_EXITED` — a binding that
//!   died with no kill in flight is a self-exit (or an external
//!   teardown init did not drive — both honestly read "exited").
//!   `last_*` snapshots the dying generation's name+cause at the
//!   LIVE→DRAINING edge so `tasks` can render
//!   `  [1]  (free)  last: hello exited` after the row is reclaimed,
//!   and `last: killed` on a DEAD row whose drain never converged.
//!
//!   A *faulted* component is a different shape entirely: the kernel
//!   parks it `ThreadState::Faulted` with a `fault_snapshot` on its
//!   TCB and the binding stays ALIVE — the dead-probe can never see
//!   it, and it is not an exit (the thread is resumable via
//!   SYS_TCB_FAULT_REPLY, reapable via SYS_TCB_DELETE). The row stays
//!   LIVE; the `faulted` flag + vector/rip — fed by the
//!   `SYS_TCB_FAULT_GET_SNAPSHOT` probe `spawn_op_tasks` runs on LIVE
//!   rows — let `tasks` render `faulted` instead of a lying
//!   `spawned`. A supervisor `kill` on a parked-faulted row then
//!   records KILLED like any other.
//!
//!   Lane-07 (mid-request-death closure): a parked-faulted component
//!   is also the one remaining wedge window for its own callers — a
//!   client blocked mid-request on the component's endpoint has no
//!   wake edge until the thread is reaped (the kernel's typed
//!   SYS_ERR_IPC_PEER_DEAD is keyed to SYS_TCB_DELETE, not to the
//!   fault edge). `run` components never carry a fault handler, so
//!   nothing can FAULT_REPLY them out of the park: the spawn-srv
//!   sweep counts consecutive faulted observations via the recorded
//!   `tid` (`SYS_TCB_STATE`, the quiet cap-free probe — the snapshot
//!   probe logs a refusal per empty read and cannot poll) and reaps
//!   at `FAULT_REAP_GRACE` ticks, recording `DYN_CAUSE_FAULTED`. A
//!   handler-resumed component clears its tick count on the next
//!   healthy probe; a deleted one leaves the park through the same
//!   begin_drain edge a kill does.

/// Row states.
pub const DYN_ROW_FREE: u8 = 0;
pub const DYN_ROW_LIVE: u8 = 1;
pub const DYN_ROW_DRAINING: u8 = 2;
/// Terminal state: the drain-retry bound fired — the row is retired,
/// never reallocated, never re-probed by the sweep.
pub const DYN_ROW_DEAD: u8 = 3;

/// Consecutive failed `spawn_reap_row` passes before a DRAINING row is
/// declared DEAD. One pass runs on every spawn-srv wake (request or the
/// 250ms sweep deadline), so 8 failed passes span ≥2s of wall time —
/// orders of magnitude past any plausible in-flight kernel transition,
/// short enough that a truly stuck row retires quickly.
pub const DRAIN_RETRY_MAX: u8 = 8;

/// Component name wire limit (spawn request words 1..=7, NUL-padded).
pub const SPAWN_NAME_MAX: usize = 48;

/// Dynamic-spawn row capacity — (cnode, tcb) pairs live at
/// 250+row*10 / 251+row*10 and (endpoint, scratch) at
/// 144+row*4 / 145+row*4.
pub const DYN_SPAWN_MAX: usize = 4;

/// Bounded copy of the spawn arg tail kept per row for the `tasks`
/// render. The child gets the full tail via the argv page; this tag is
/// display-only -- the operator sees the first ARGV_TAG_MAX bytes of a
/// LIVE row's argv (plus `...` when the tail is longer), enough to tell
/// `run hello a b` from `run hello x y` at a glance.
pub const DYN_ARGV_TAG_MAX: usize = 24;

/// No completed teardown recorded on this row (never spawned, or the
/// record was cleared by `mark_live` when a new generation took over).
pub const DYN_CAUSE_NONE: u8 = 0;
/// The generation's TCB binding died with no kill in flight — the
/// sweep's dead-probe found it dead on a LIVE row. Covers self-exit
/// (`SYS_PROCESS_EXIT`) and any external teardown init did not drive;
/// the dead binding alone cannot distinguish them (see module doc).
pub const DYN_CAUSE_EXITED: u8 = 1;
/// `spawn_op_kill` issued the row's SYS_TCB_DELETE — supervisor kill.
pub const DYN_CAUSE_KILLED: u8 = 2;
/// The sweep found the row parked `ThreadState::Faulted` for
/// `FAULT_REAP_GRACE` consecutive wakes and reaped it — a crash the
/// operator did not drive. `last:` renders `faulted`.
pub const DYN_CAUSE_FAULTED: u8 = 3;

/// Consecutive `SYS_TCB_STATE == Faulted` observations before the
/// spawn-srv sweep reaps a parked-faulted row. One probe runs per
/// sweep wake (~250ms), so the grace spans ~1s — long enough for a
/// hypothetical out-of-band FAULT_REPLY to resume the thread and clear
/// the count, short enough that a crashed component's blocked callers
/// resolve to SYS_ERR_IPC_PEER_DEAD on a bounded wall-clock window.
/// `run` components never carry a fault handler (loader sets none), so
/// in practice the park is terminal and the reap always lands.
pub const FAULT_REAP_GRACE: u8 = 4;

/// Printable verdict word for a recorded cause — the `tasks` `last:`
/// field renders exactly these.
pub fn cause_str(cause: u8) -> &'static str {
    match cause {
        DYN_CAUSE_EXITED => "exited",
        DYN_CAUSE_KILLED => "killed",
        DYN_CAUSE_FAULTED => "faulted",
        _ => "unknown",
    }
}

#[derive(Clone, Copy)]
pub struct DynRow {
    pub state: u8,
    /// Slot 251+row*10 holds a TCB-object cap left over from a previous
    /// generation on this row — respawn skips the retype and rebinds.
    pub tcb_warm: bool,
    /// Consecutive `spawn_reap_row` passes that reported an unfinished
    /// drain while this row is DRAINING. Reset on every lifecycle edge;
    /// at `DRAIN_RETRY_MAX` the row transitions DRAINING → DEAD.
    pub drain_fails: u8,
    pub name_len: u8,
    pub name: [u8; SPAWN_NAME_MAX],
    /// Display tag: first DYN_ARGV_TAG_MAX bytes of the tail the shell
    /// staged for this generation; `argv_len > DYN_ARGV_TAG_MAX` means
    /// the stored span is a truncation (`tasks` renders `...`).
    pub argv_len: u8,
    pub argv: [u8; DYN_ARGV_TAG_MAX],
    /// How the row's last completed generation ended — `DYN_CAUSE_*`.
    /// Recorded at the LIVE→DRAINING edge (kill path or dead-probe
    /// sweep), rendered by `tasks` while the row is FREE/DEAD, and
    /// cleared by `mark_live` when a new generation claims the row.
    pub last_cause: u8,
    /// The last completed generation's name, snapshotted at the same
    /// edge — `name` itself is cleared by `finish_drain` (the row is
    /// free), but the `last:` epitaph must still name what died.
    pub last_name_len: u8,
    pub last_name: [u8; SPAWN_NAME_MAX],
    /// A LIVE row whose bound TCB carries a kernel `fault_snapshot` —
    /// the thread is parked `ThreadState::Faulted`, not dead, so the
    /// dead-probe can never see it. Set/cleared by the
    /// `SYS_TCB_FAULT_GET_SNAPSHOT` probe `spawn_op_tasks` runs at
    /// render time; cleared on the drain edge (a dead thread is no
    /// longer parked) and on `mark_live`.
    pub faulted: bool,
    /// Snapshot fields kept for the `tasks` render: exception vector
    /// and faulting RIP.
    pub fault_vec: u64,
    pub fault_rip: u64,
    /// The generation's kernel thread id — returned by SYS_TCB_CREATE
    /// and recorded at `mark_live`. Feeds the sweep's quiet
    /// `SYS_TCB_STATE` probe: `ThreadState::Faulted` (7) counts a
    /// fault tick, anything else clears it. 0 means "tid unknown"
    /// (never recorded) — the sweep skips the probe, never guesses.
    /// TIDs are monotonic: a recycled index can never alias the probe
    /// target.
    pub tid: u64,
    /// Consecutive sweep probes that found this LIVE row Faulted —
    /// the fault-reap grace counter. At `FAULT_REAP_GRACE` the sweep
    /// issues the row's SYS_TCB_DELETE; a healthy probe resets it.
    pub fault_ticks: u8,
}

const DYN_ROW_EMPTY: DynRow = DynRow {
    state: DYN_ROW_FREE,
    tcb_warm: false,
    drain_fails: 0,
    name_len: 0,
    name: [0; SPAWN_NAME_MAX],
    argv_len: 0,
    argv: [0; DYN_ARGV_TAG_MAX],
    last_cause: DYN_CAUSE_NONE,
    last_name_len: 0,
    last_name: [0; SPAWN_NAME_MAX],
    faulted: false,
    fault_vec: 0,
    fault_rip: 0,
    tid: 0,
    fault_ticks: 0,
};

pub struct DynRows {
    rows: [DynRow; DYN_SPAWN_MAX],
}

impl DynRows {
    pub const fn new() -> Self {
        Self {
            rows: [DYN_ROW_EMPTY; DYN_SPAWN_MAX],
        }
    }

    pub fn state(&self, row: usize) -> u8 {
        self.rows[row].state
    }

    pub fn tcb_warm(&self, row: usize) -> bool {
        self.rows[row].tcb_warm
    }

    pub fn name(&self, row: usize) -> &[u8] {
        &self.rows[row].name[..self.rows[row].name_len as usize]
    }

    /// Lowest FREE row, or None when the table is exhausted.
    ///
    /// ALLOC CONTRACT (lane-03 alloc-vs-drain): ONLY `DYN_ROW_FREE` is
    /// claimable. A DRAINING row is mid-teardown — its TCB cap,
    /// endpoint/scratch mints, and banked frame caps are being revoked
    /// by the in-flight reap — so handing it to `run` would let the
    /// new generation alias the dying component's TCB/VSpace/frames.
    /// A DEAD row is permanently retired (a stale cap may still occupy
    /// its slots and would collide with retype). Both stay invisible
    /// to allocation; the 250ms sweep's `finish_drain` is the only
    /// path back to claimable. With every row non-FREE the honest
    /// bounded answer is `None` → SPAWN_REPLY_TABLE_FULL, never a
    /// wait for a drain to converge.
    pub fn alloc_row(&self) -> Option<usize> {
        self.rows
            .iter()
            .position(|r| r.state == DYN_ROW_FREE)
    }

    /// Successful spawn commits the row: LIVE, name recorded, the
    /// display-only argv tag stored (first DYN_ARGV_TAG_MAX tail
    /// bytes; `argv_len` keeps the real length so a truncated tag
    /// renders `...`), the TCB cap is now warm for the rest of the
    /// row's existence, and `tid` (the SYS_TCB_CREATE return) is the
    /// generation's identity for the sweep's fault probe. `name` is
    /// truncated to SPAWN_NAME_MAX defensively (the spawn op already
    /// validates length). Row reuse clears the previous generation's
    /// exit epitaph -- the `last:` field answers "how did the
    /// component on this row end" only until a new one claims it.
    pub fn mark_live(&mut self, row: usize, name: &[u8], argv: &[u8], tid: u64) {
        let n = name.len().min(SPAWN_NAME_MAX);
        let a = argv.len().min(u8::MAX as usize) as u8;
        let tag = (a as usize).min(DYN_ARGV_TAG_MAX);
        let r = &mut self.rows[row];
        r.state = DYN_ROW_LIVE;
        r.tcb_warm = true;
        r.drain_fails = 0;
        r.name_len = n as u8;
        r.name[..n].copy_from_slice(&name[..n]);
        r.argv_len = a;
        r.tid = tid;
        r.fault_ticks = 0;
        // The tail is verbatim operator bytes; the `tasks` render emits
        // them unescaped, so the tag is coerced to printable ASCII here
        // (anything else renders `?`) -- a staged CR/ESC in argv must
        // not become a terminal-control injection into `tasks` output.
        for i in 0..tag {
            let b = argv[i];
            r.argv[i] = if (0x20..=0x7e).contains(&b) { b } else { b'?' };
        }
        r.last_cause = DYN_CAUSE_NONE;
        r.last_name_len = 0;
        r.faulted = false;
        r.fault_vec = 0;
        r.fault_rip = 0;
    }

    /// The row's thread is confirmed dead (SYS_TCB_DELETE succeeded, or
    /// the TCB-binding probe failed on a live row — natural exit reaped
    /// by the kernel). Authority removal begins: LIVE → DRAINING, and a
    /// fresh drain cycle gets the full `DRAIN_RETRY_MAX` budget.
    /// `cause` (`DYN_CAUSE_*`) is recorded as the generation's exit
    /// epitaph — DYN_CAUSE_KILLED from `spawn_op_kill`, DYN_CAUSE_EXITED
    /// from the sweep's dead-probe — and the dying name is snapshotted
    /// into `last_name` for the post-reap `last:` render. The `faulted`
    /// flag clears: a dead thread is no longer parked.
    /// No-op on non-LIVE rows (a stale kill reply can never resurrect).
    pub fn begin_drain(&mut self, row: usize, cause: u8) -> bool {
        if self.rows[row].state != DYN_ROW_LIVE {
            return false;
        }
        let r = &mut self.rows[row];
        r.state = DYN_ROW_DRAINING;
        r.drain_fails = 0;
        r.last_cause = cause;
        r.last_name_len = r.name_len;
        r.last_name = r.name;
        r.faulted = false;
        // The generation is over: forget its tid and fault count so a
        // stale identity can never be probed against a recycled index
        // (defensive — the sweep only fault-probes LIVE rows).
        r.tid = 0;
        r.fault_ticks = 0;
        true
    }

    /// The revoke pass on the row's cap slots completed — the slots are
    /// empty (authority gone) even if object reclamation still defers.
    /// DRAINING → FREE; the live name clears so `tasks` shows `(free)`,
    /// while the `last_*` epitaph recorded at `begin_drain` persists so
    /// the freed row still reports `last: <name> <cause>`.
    /// No-op unless the row is DRAINING.
    pub fn finish_drain(&mut self, row: usize) -> bool {
        if self.rows[row].state != DYN_ROW_DRAINING {
            return false;
        }
        self.rows[row].state = DYN_ROW_FREE;
        self.rows[row].drain_fails = 0;
        self.rows[row].name_len = 0;
        true
    }

    /// A `spawn_reap_row` pass reported an unfinished drain (at least
    /// one slot's `SYS_CNODE_REVOKE` returned u64::MAX). Counts the
    /// failure against the DRAINING row; at `DRAIN_RETRY_MAX`
    /// consecutive failures the row transitions DRAINING → DEAD and the
    /// row is permanently retired — every MAX the kernel can return
    /// names a permanent condition, so the bound converts a guaranteed
    /// livelock into a bounded terminal verdict.
    ///
    /// Returns true on the transition edge (this call moved the row to
    /// DEAD) so the caller prints the verdict exactly once; false while
    /// still retrying, on a successful drain path, or for any non-
    /// DRAINING row (idempotent: extra calls on a DEAD row return
    /// false and never resurrect it).
    pub fn note_reap_failure(&mut self, row: usize) -> bool {
        if self.rows[row].state != DYN_ROW_DRAINING {
            return false;
        }
        self.rows[row].drain_fails = self.rows[row].drain_fails.saturating_add(1);
        if self.rows[row].drain_fails >= DRAIN_RETRY_MAX {
            self.rows[row].state = DYN_ROW_DEAD;
            return true;
        }
        false
    }

    /// Failed-reap count on a DRAINING row (the `tasks` drain display);
    /// 0 on any other state.
    pub fn drain_fails(&self, row: usize) -> u8 {
        if self.rows[row].state == DYN_ROW_DRAINING {
            self.rows[row].drain_fails
        } else {
            0
        }
    }

    /// Spawn-failure reset: a failed spawn's rollback journal revokes
    /// the row's TCB cap, so the next spawn must retype a fresh TCB —
    /// a stale warm marker would skip the retype and `tcb_create` would
    /// hit an empty slot. No-op on LIVE rows (a live generation's warm
    /// cap is never cleared under it).
    pub fn clear_tcb_warm(&mut self, row: usize) {
        if self.rows[row].state == DYN_ROW_LIVE {
            return;
        }
        self.rows[row].tcb_warm = false;
    }

    /// Recorded cause of the row's last completed generation
    /// (`DYN_CAUSE_*`) — `DYN_CAUSE_NONE` before the first teardown and
    /// after `mark_live` reclaims the row for a fresh generation.
    pub fn last_cause(&self, row: usize) -> u8 {
        self.rows[row].last_cause
    }

    /// Name of the row's last completed generation — the epitaph the
    /// `last:` field renders on FREE rows (on DEAD rows `name` still
    /// holds it; both fields were snapshotted from the same edge).
    pub fn last_name(&self, row: usize) -> &[u8] {
        &self.rows[row].last_name[..self.rows[row].last_name_len as usize]
    }

    /// `spawn_op_tasks`'s fault-snapshot probe found the LIVE row's
    /// bound TCB parked on a fault — record the vector/RIP for the
    /// render. No-op off LIVE (a DRAINING row's epitaph already carries
    /// how the generation ended).
    pub fn note_faulted(&mut self, row: usize, vector: u64, rip: u64) {
        if self.rows[row].state != DYN_ROW_LIVE {
            return;
        }
        self.rows[row].faulted = true;
        self.rows[row].fault_vec = vector;
        self.rows[row].fault_rip = rip;
    }

    /// The probe found no snapshot — the row renders `spawned`, not
    /// `faulted` (a previously parked thread whose handler resumed it
    /// clears back to healthy display). No-op off LIVE.
    pub fn clear_faulted(&mut self, row: usize) {
        if self.rows[row].state != DYN_ROW_LIVE {
            return;
        }
        self.rows[row].faulted = false;
    }

    /// Is the LIVE row's thread parked on a fault (vs. running)?
    /// Reads false on any non-LIVE state.
    pub fn faulted(&self, row: usize) -> bool {
        self.rows[row].state == DYN_ROW_LIVE && self.rows[row].faulted
    }

    /// The generation's recorded kernel tid — what `mark_live` stored
    /// from the SYS_TCB_CREATE return. 0 means unknown (row never
    /// recorded one or the generation ended); callers must skip the
    /// `SYS_TCB_STATE` probe on 0 rather than guess at an index.
    pub fn row_tid(&self, row: usize) -> u64 {
        self.rows[row].tid
    }

    /// The sweep's `SYS_TCB_STATE` probe found this LIVE row parked
    /// `ThreadState::Faulted` — count the observation. Returns true
    /// exactly once: on the edge where the count reaches
    /// `FAULT_REAP_GRACE` (the caller prints the verdict + runs the
    /// first delete); `fault_reap_due` stays true afterwards so later
    /// sweeps keep retrying a refused delete quietly. No-op off LIVE.
    pub fn note_faulted_tick(&mut self, row: usize) -> bool {
        if self.rows[row].state != DYN_ROW_LIVE {
            return false;
        }
        let r = &mut self.rows[row];
        if r.fault_ticks >= FAULT_REAP_GRACE {
            return false;
        }
        r.fault_ticks += 1;
        r.fault_ticks >= FAULT_REAP_GRACE
    }

    /// The fault-reap grace is exhausted: the sweep should issue the
    /// row's SYS_TCB_DELETE now (and keep retrying a refused one on
    /// later wakes — a parked thread's delete refusals are transient
    /// switch-slot windows, so the row stays reap-due until the
    /// delete lands or a healthy probe clears the count).
    pub fn fault_reap_due(&self, row: usize) -> bool {
        self.rows[row].state == DYN_ROW_LIVE
            && self.rows[row].fault_ticks >= FAULT_REAP_GRACE
    }

    /// A healthy (non-Faulted) probe result on this LIVE row — reset
    /// the grace count. A fault-handler-resumed component clears here
    /// and keeps its LIVE row; consecutive counting means one
    /// transient misread can never accrue toward a reap.
    /// No-op off LIVE.
    pub fn clear_faulted_tick(&mut self, row: usize) {
        if self.rows[row].state != DYN_ROW_LIVE {
            return;
        }
        self.rows[row].fault_ticks = 0;
    }

    /// Count of non-FREE rows (the `tasks` header figure).
    pub fn in_use(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.state != DYN_ROW_FREE)
            .count()
    }

    /// Render this row's `tasks` line — the exact bytes
    /// `spawn_op_tasks` emits per row, kept here so the format is
    /// host-testable (`init/tests/exec-loader-host`):
    ///   FREE:     `  [i]  (free)` + `  last: <name> <cause>` when a
    ///             completed generation left an epitaph
    ///   LIVE:     `  [i]  <name>  tcb_slot=<251+i*10>  spawned`, or
    ///             `  faulted vec=<v> rip=0x<rip>` while parked
    ///   DRAINING: `  [i]  <name>  tcb_slot=<251+i*10>  draining f=n/8`
    ///   DEAD:     `  [i]  <name>  tcb_slot=<251+i*10>  DEAD (drain
    ///             retry bound - row retired)  last: <cause>`
    /// `emit` receives one byte at a time (SvcWriter::byte in
    /// main.rs); the line ends with CRLF.
    pub fn write_tasks_row(&self, row: usize, emit: &mut dyn FnMut(u8)) {
        let r = &self.rows[row];
        emit_all(emit, b"  [");
        emit_dec(emit, row as u64);
        emit_all(emit, b"]  ");
        match r.state {
            DYN_ROW_FREE => {
                emit_all(emit, b"(free)");
                if self.last_cause(row) != DYN_CAUSE_NONE {
                    emit_all(emit, b"  last: ");
                    emit_all(emit, self.last_name(row));
                    emit(b' ');
                    emit_all(emit, cause_str(self.last_cause(row)).as_bytes());
                }
            }
            DYN_ROW_LIVE => {
                emit_all(emit, self.name(row));
                emit_all(emit, b"  tcb_slot=");
                emit_dec(emit, 251 + row as u64 * 10);
                if self.faulted(row) {
                    emit_all(emit, b"  faulted vec=");
                    emit_dec(emit, r.fault_vec);
                    emit_all(emit, b" rip=");
                    emit_hex(emit, r.fault_rip);
                } else {
                    emit_all(emit, b"  spawned");
                }
                if r.argv_len > 0 {
                    emit_all(emit, b"  argv=\"");
                    emit_all(emit, &r.argv[..(r.argv_len as usize).min(DYN_ARGV_TAG_MAX)]);
                    if r.argv_len as usize > DYN_ARGV_TAG_MAX {
                        emit_all(emit, b"...");
                    }
                    emit(b'\"');
                }
            }
            DYN_ROW_DEAD => {
                emit_all(emit, self.name(row));
                emit_all(emit, b"  tcb_slot=");
                emit_dec(emit, 251 + row as u64 * 10);
                emit_all(emit, b"  DEAD (drain retry bound - row retired)");
                if self.last_cause(row) != DYN_CAUSE_NONE {
                    emit_all(emit, b"  last: ");
                    emit_all(emit, cause_str(self.last_cause(row)).as_bytes());
                }
            }
            _ => {
                emit_all(emit, self.name(row));
                emit_all(emit, b"  tcb_slot=");
                emit_dec(emit, 251 + row as u64 * 10);
                emit_all(emit, b"  draining f=");
                emit_dec(emit, self.drain_fails(row) as u64);
                emit_all(emit, b"/");
                emit_dec(emit, DRAIN_RETRY_MAX as u64);
            }
        }
        emit_all(emit, b"\r\n");
    }
}

fn emit_all(emit: &mut dyn FnMut(u8), s: &[u8]) {
    for &b in s {
        emit(b);
    }
}

/// Decimal digits, no padding.
fn emit_dec(emit: &mut dyn FnMut(u8), val: u64) {
    let mut buf = [0u8; 20];
    let mut n = 0usize;
    let mut v = val;
    if v == 0 {
        buf[0] = b'0';
        n = 1;
    }
    while v > 0 {
        buf[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
    }
    while n > 0 {
        n -= 1;
        emit(buf[n]);
    }
}

/// `0x`-prefixed lowercase hex (fault RIP render).
fn emit_hex(emit: &mut dyn FnMut(u8), val: u64) {
    emit(b'0');
    emit(b'x');
    if val == 0 {
        emit(b'0');
        return;
    }
    let mut started = false;
    let mut shift = 60i32;
    while shift >= 0 {
        let nib = ((val >> shift) & 0xF) as u8;
        if nib != 0 || started {
            started = true;
            emit(if nib < 10 { b'0' + nib } else { b'a' + nib - 10 });
        }
        shift -= 4;
    }
}
