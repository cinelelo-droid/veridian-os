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

/// EXIT STATUS (lane-03 round-5): `wait` reports cause AND status.
/// The end-to-end contract, top to bottom:
///   * userland delivers the status word to `SYS_PROCESS_EXIT` in RDI
///     (`libveridian::syscalls::process_exit_code`); the kernel
///     bounds it to u32 fail-closed (a larger word refuses the exit
///     before any teardown) and records it on `PENDING_EXIT_VSPACES` —
///     the pending-exit tuple is now (idx, generation, vspace,
///     Option<u32>);
///   * the post-switch reaper stamps a `Some` status onto every TCB
///     object still bound to the dying generation STRICTLY BEFORE
///     `delete_thread` unbinds it — so a dead binding implies the word
///     is already readable (the sweep's dead-probe can never observe
///     death ahead of the stamp);
///   * the sweep's dead-probe edge reads the word back through
///     `SYS_TCB_GET_EXIT_STATUS` on the supervisor cap at
///     `251 + row*10` and records it here as `last_status` on the same
///     LIVE→DRAINING edge that records the cause;
///   * `spawn_op_wait` packs it into the reply word's status field —
///     the wire decode below — and `mark_live` clears it when a new
///     generation claims the row (same lifecycle as `last_cause`).
/// Honest absences: a KILLED row never carries a status (the kill path
/// records `None` — no fake status is fabricated), and an EXITED row
/// whose generation left no record (e.g. a teardown init did not drive
/// that skipped SYS_PROCESS_EXIT) reports `exited` bare.

/// `wait <idx>` verdicts (lane-03 round-3 wait verb): the join primitive
/// is a NON-BLOCKING status query the shell re-polls, not a parked
/// reply — the kernel reply model gives a server exactly one
/// outstanding reply (`reply_thread` is overwritten when the next
/// request is delivered and consumed by the following SYS_REPLY_RECV),
/// so spawn-srv cannot hold this caller while answering other ops.
/// The verdict tells the poller which case it observed:
///   RUNNING  — row is LIVE (a fault-parked child counts: the binding
///              is alive, the thread resumable — `wait` keeps polling).
///   ENDED    — the generation is over; `last_cause` names how.
///              Covers DRAINING (the LIVE→DRAINING edge already
///              recorded the cause — the thread is dead, only cap
///              cleanup is in flight), FREE rows carrying an epitaph,
///              and terminal DEAD rows.
///   NO_TASK  — FREE with no recorded generation (never spawned, or
///              pre-epitaph): there is nothing to join. A typed
///              refusal, not a wait — the shell reports it like
///              `kill`'s NOT_RUNNING.
/// Semantics pinned: `wait` joins the ROW, not a pinned generation —
/// a row re-spawned mid-wait clears the epitaph (`mark_live`) and the
/// poll continues on the new generation. Single-waiter by
/// construction: the one interactive shell is the only spawn-endpoint
/// client and is itself blocked inside `wait` for the duration.
pub const WAIT_VERDICT_RUNNING: u8 = 0;
pub const WAIT_VERDICT_ENDED: u8 = 1;
pub const WAIT_VERDICT_NO_TASK: u8 = 2;

/// Printable verdict word for a recorded cause — the `tasks` `last:`
/// field renders exactly these.
pub fn cause_str(cause: u8) -> &'static str {
    match cause {
        DYN_CAUSE_EXITED => "exited",
        DYN_CAUSE_KILLED => "killed",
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
    /// The exit-status word the dead generation delivered to
    /// SYS_PROCESS_EXIT, read back from its TCB object at the drain
    /// edge (`SYS_TCB_GET_EXIT_STATUS` — see the EXIT STATUS block
    /// above). `Some` only while `last_cause == DYN_CAUSE_EXITED` —
    /// `note_exit_status` refuses to attach a status to any other
    /// cause, so a killed row can never grow one. Cleared by
    /// `mark_live` with the rest of the epitaph.
    pub last_status: Option<u32>,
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
    last_status: None,
    faulted: false,
    fault_vec: 0,
    fault_rip: 0,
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
    /// renders `...`), and the TCB cap is now warm for the rest of the
    /// row's existence. `name` is truncated to SPAWN_NAME_MAX
    /// defensively (the spawn op already validates length). Row reuse
    /// clears the previous generation's exit epitaph -- the `last:`
    /// field answers "how did the component on this row end" only
    /// until a new one claims it.
    pub fn mark_live(&mut self, row: usize, name: &[u8], argv: &[u8]) {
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
        r.last_status = None;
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

    /// Record the exit-status word on the row's epitaph — called at the
    /// drain edge right after `begin_drain(DYN_CAUSE_EXITED)`, carrying
    /// the value the dead generation's TCB object held
    /// (`SYS_TCB_GET_EXIT_STATUS`). Guarded: attaches ONLY to an EXITED
    /// epitaph and only the first record wins — a killed row stays
    /// status-free, and a late/duplicate probe cannot rewrite the
    /// edge's authoritative word. Returns true when the status was
    /// recorded.
    pub fn note_exit_status(&mut self, row: usize, status: u32) -> bool {
        let r = &mut self.rows[row];
        if r.last_cause != DYN_CAUSE_EXITED || r.last_status.is_some() {
            return false;
        }
        r.last_status = Some(status);
        true
    }

    /// The exit-status word recorded on the row's last completed
    /// generation — `Some(s)` only for an EXITED epitaph whose dead
    /// generation left a readable status; `None` for killed, for
    /// EXITED-without-record, and before the first teardown.
    pub fn last_status(&self, row: usize) -> Option<u32> {
        self.rows[row].last_status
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

    /// `wait <idx>` verdict — see the WAIT_VERDICT_* contract above.
    /// The caller runs `sweep_spawn_rows` first, so a row whose child
    /// exited since the last sweep already sits DRAINING/FREE here and
    /// reports ENDED, never a stale RUNNING. DRAINING is an END: the
    /// thread is provably dead (the drain edge is what proved it) —
    /// only cap-slot cleanup is still in flight, and the recorded
    /// `last_cause` survives whichever way the drain converges.
    pub fn wait_verdict(&self, row: usize) -> u8 {
        let r = &self.rows[row];
        match r.state {
            DYN_ROW_LIVE => WAIT_VERDICT_RUNNING,
            DYN_ROW_FREE if r.last_cause == DYN_CAUSE_NONE => WAIT_VERDICT_NO_TASK,
            _ => WAIT_VERDICT_ENDED,
        }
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
    ///             completed generation left an epitaph — an EXITED
    ///             cause with a recorded status appends ` status=N`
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
                    if let Some(status) = self.last_status(row) {
                        emit_all(emit, b" status=");
                        emit_dec(emit, status as u64);
                    }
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

// ── `wait` (bare) — all-rows join aggregate (lane-03 round-4) ──────────
/// Per-row probe result the bare `wait` verb's poll loop feeds the
/// aggregate — the normalized decode of one `SPAWN_OP_WAIT` reply.
/// `WaitAll::note_reply` performs the wire decode itself (the
/// SPAWN_REPLY_* numbers are the spawn protocol contract, matched as
/// literals here because they live in init/src/main.rs — the wire
/// comments below pin them).
#[allow(dead_code)]
pub const WPROBE_RUNNING: u8 = 0;
/// Terminal verdict — `last_cause = DYN_CAUSE_EXITED`.
#[allow(dead_code)]
pub const WPROBE_EXITED: u8 = 1;
/// Terminal verdict — `last_cause = DYN_CAUSE_KILLED`.
#[allow(dead_code)]
pub const WPROBE_KILLED: u8 = 2;
/// Terminal verdict — ENDED with no recorded cause (unreachable on
/// today's transition table; kept fail-distinct like the wire code).
#[allow(dead_code)]
pub const WPROBE_GONE: u8 = 3;
/// No generation to join — NOT_RUNNING (virgin FREE row) or
/// BAD_INDEX. Terminal for the all-rows walk: the row is skipped and
/// never reported.
#[allow(dead_code)]
pub const WPROBE_IDLE: u8 = 4;

/// Row state inside `WaitAll` before any terminal probe — the row is
/// still owed a verdict and keeps being probed. Distinct from every
/// WPROBE_* so `verdict()` can never report a verdict the wire did
/// not deliver.
#[allow(dead_code)]
const WALL_OPEN: u8 = u8::MAX;

/// Lane-03 exit-status wire contract (round-5): a `SPAWN_OP_WAIT`
/// reply word0 packs, above the unchanged code byte:
///   bits  0..=7  — the `SPAWN_REPLY_*` code (values unchanged: the
///                  wire codes stay stable — decoders mask `& 0xFF`)
///   bit   8      — `WAIT_REPLY_STATUS_FLAG`: set ONLY on a
///                  `SPAWN_REPLY_WAIT_EXITED` reply whose row recorded
///                  a real exit-status word
///   bits 16..=47 — the `u32` status word when the flag is set
/// Every other reply code keeps zero above the code byte — a killed
/// row can never grow a fake status — and a bare 15 still decodes as
/// `exited` with no recorded status (pre-status ABI shape).
pub const WAIT_REPLY_STATUS_FLAG: u64 = 1 << 8;

/// Split a `SPAWN_OP_WAIT` reply word0 into `(code, status)`: the low
/// byte is the `SPAWN_REPLY_*` code (15 = SPAWN_REPLY_WAIT_EXITED);
/// `Some(status)` rides bits 16..=47 only on an EXITED reply carrying
/// the flag. Host-testable decode — the shell payload spells the same
/// masks out by hand.
pub fn decode_wait_reply(reply: u64) -> (u64, Option<u32>) {
    let code = reply & 0xFF;
    let status = if code == 15 && reply & WAIT_REPLY_STATUS_FLAG != 0 {
        Some((reply >> 16) as u32)
    } else {
        None
    };
    (code, status)
}

/// `wait` (bare, no arg) — joins EVERY row the spawn table knows:
/// the shell probes each row's `SPAWN_OP_WAIT` per round and this
/// aggregate decides when the loop is done and what to print. It is
/// the same verdict channel `wait <idx>` consumes — no new wire op;
/// the join is client-side iteration, which is also why a bare wait
/// on a table with no live rows returns instantly (one probe round
/// finds nothing RUNNING).
///
/// Row lifecycle inside the aggregate:
///   OPEN     — start state, and where a RUNNING probe or an
///              unanswered probe (timeout/unknown) leaves the row:
///              the verdict is still owed, probe again next round.
///   EXITED / KILLED / GONE — a real wire verdict; the row closes
///              and its index is remembered for the report.
///   IDLE     — NOT_RUNNING/BAD_INDEX: nothing to join; the row
///              closes silently.
/// `still_joining()` is false only when every row closed — the shell
/// then prints `wait: task <i> exited|killed|ended` for each closed
/// row that produced a verdict, in row order (deterministic), or
/// `wait: no tasks running` when no row ever carried a generation.
///
/// Semantics pinned with `wait <idx>`: the join is on the ROW, not a
/// pinned generation — a respawn mid-wait (unreachable today: the
/// single spawn client is the shell, itself inside `wait`) would
/// re-mark the row LIVE and the next probe would report RUNNING,
/// re-opening it here. The aggregate does not special-case it.
#[allow(dead_code)]
pub struct WaitAll {
    rows: [u8; DYN_SPAWN_MAX],
    /// The status word decoded from the same EXITED reply that closed
    /// the row (round-5 wire contract above); `None` when the row's
    /// verdict carried no status (killed, gone, idle, or open).
    status: [Option<u32>; DYN_SPAWN_MAX],
}

#[allow(dead_code)]
impl WaitAll {
    pub fn new() -> Self {
        Self {
            rows: [WALL_OPEN; DYN_SPAWN_MAX],
            status: [None; DYN_SPAWN_MAX],
        }
    }

    /// Feed one `SPAWN_OP_WAIT` reply word0 for `row`. Wire decode
    /// (spawn protocol contract — values pin init/src/main.rs): the
    /// reply's LOW BYTE is the code (status bits ride above it —
    /// `decode_wait_reply`):
    ///   14 SPAWN_REPLY_WAIT_RUNNING -> row stays open (still LIVE)
    ///   15 SPAWN_REPLY_WAIT_EXITED  -> WPROBE_EXITED; a flagged reply
    ///       also records the u32 status word on `status[row]`
    ///   16 SPAWN_REPLY_WAIT_KILLED  -> WPROBE_KILLED
    ///   17 SPAWN_REPLY_WAIT_GONE    -> WPROBE_GONE
    ///    7 SPAWN_REPLY_BAD_INDEX    -> WPROBE_IDLE
    ///    8 SPAWN_REPLY_NOT_RUNNING  -> WPROBE_IDLE
    ///   u64::MAX-1 SYS_ERR_IPC_TIMEOUT -> unanswered; row stays open
    ///   anything else              -> unanswered; row stays open
    ///     (conservative — never close on a verdict the wire did not
    ///      deliver; the shell's own timeout bound is what turns a
    ///      permanently-silent service into 'unavailable')
    /// A reply on an already-closed row is ignored — the shell skips
    /// closed rows, so this is defensive idempotence.
    pub fn note_reply(&mut self, row: usize, reply: u64) {
        if row >= DYN_SPAWN_MAX {
            return;
        }
        if self.rows[row] != WALL_OPEN && self.rows[row] != WPROBE_RUNNING {
            return;
        }
        let (code, status) = decode_wait_reply(reply);
        match code {
            14 => self.rows[row] = WPROBE_RUNNING,
            15 => {
                self.rows[row] = WPROBE_EXITED;
                self.status[row] = status;
            }
            16 => self.rows[row] = WPROBE_KILLED,
            17 => self.rows[row] = WPROBE_GONE,
            7 | 8 => self.rows[row] = WPROBE_IDLE,
            _ => {} // timeout / unknown: stays open
        }
    }

    /// True while any row is still owed a verdict — RUNNING seen, or
    /// a probe that has not yet answered terminally. False only when
    /// every row closed (verdict or idle): the loop exits.
    pub fn still_joining(&self) -> bool {
        self.rows
            .iter()
            .any(|&s| s == WALL_OPEN || s == WPROBE_RUNNING)
    }

    /// The row's reportable verdict — `Some(WPROBE_EXITED/KILLED/GONE)`
    /// once the wire delivered a terminal verdict; None while the row
    /// is open or idled with nothing to join.
    pub fn verdict(&self, row: usize) -> Option<u8> {
        match self.rows.get(row) {
            Some(&WPROBE_EXITED) => Some(WPROBE_EXITED),
            Some(&WPROBE_KILLED) => Some(WPROBE_KILLED),
            Some(&WPROBE_GONE) => Some(WPROBE_GONE),
            _ => None,
        }
    }

    /// The exit-status word decoded alongside the row's EXITED verdict
    /// (the `wait: task N exited (status M)` report prints it); `None`
    /// for every non-EXITED outcome and for an EXITED reply that
    /// carried no recorded status.
    pub fn status(&self, row: usize) -> Option<u32> {
        self.status.get(row).copied().flatten()
    }

    /// True when NO row produced a reportable verdict — every row
    /// idle: the caller prints `wait: no tasks running`. (A row still
    /// RUNNING when asked also counts as non-empty — unreachable on
    /// the print path, which runs only once `still_joining` cleared,
    /// but a task that exists is never "no tasks".)
    pub fn empty(&self) -> bool {
        self.rows
            .iter()
            .all(|&s| s == WPROBE_IDLE || s == WALL_OPEN)
    }

    /// `wait <idx>`-style verdict word for the report line — the same
    /// three the single-row verb prints (`exited` / `killed` /
    /// `ended`).
    pub fn verdict_str(probe: u8) -> &'static str {
        match probe {
            WPROBE_EXITED => "exited",
            WPROBE_KILLED => "killed",
            _ => "ended",
        }
    }
}
