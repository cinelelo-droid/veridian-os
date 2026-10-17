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
//!   `alloc_row` (a spawn must never alias a dying generation's caps)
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
}

const DYN_ROW_EMPTY: DynRow = DynRow {
    state: DYN_ROW_FREE,
    tcb_warm: false,
    drain_fails: 0,
    name_len: 0,
    name: [0; SPAWN_NAME_MAX],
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

    /// Successful spawn commits the row: LIVE, name recorded, and the
    /// TCB cap is now warm for the rest of the row's existence.
    /// `name` is truncated to SPAWN_NAME_MAX defensively (the spawn op
    /// already validates length).
    pub fn mark_live(&mut self, row: usize, name: &[u8]) {
        let n = name.len().min(SPAWN_NAME_MAX);
        let r = &mut self.rows[row];
        r.state = DYN_ROW_LIVE;
        r.tcb_warm = true;
        r.drain_fails = 0;
        r.name_len = n as u8;
        r.name[..n].copy_from_slice(&name[..n]);
    }

    /// The row's thread is confirmed dead (SYS_TCB_DELETE succeeded, or
    /// the TCB-binding probe failed on a live row — natural exit reaped
    /// by the kernel). Authority removal begins: LIVE → DRAINING, and a
    /// fresh drain cycle gets the full `DRAIN_RETRY_MAX` budget.
    /// No-op on non-LIVE rows (a stale kill reply can never resurrect).
    pub fn begin_drain(&mut self, row: usize) -> bool {
        if self.rows[row].state != DYN_ROW_LIVE {
            return false;
        }
        self.rows[row].state = DYN_ROW_DRAINING;
        self.rows[row].drain_fails = 0;
        true
    }

    /// The revoke pass on the row's cap slots completed — the slots are
    /// empty (authority gone) even if object reclamation still defers.
    /// DRAINING → FREE; the name clears so `tasks` shows `(free)`.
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

    /// Count of non-FREE rows (the `tasks` header figure).
    pub fn in_use(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.state != DYN_ROW_FREE)
            .count()
    }
}
