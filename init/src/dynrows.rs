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
/// LANE-09 r6: `spawn_op_run` refused the generation AT SPAWN — its
/// whole mapped footprint (`need_pages`) exceeded the per-row quota
/// (`frameut::ROW_QUOTA_PAGES`). Not a lifecycle edge: no generation
/// ever ran on this row, nothing was carved, the row stays FREE. The
/// epitaph answers "what did the last `run` on this row do" the same
/// way `exited`/`killed` answer it for generations that did run.
pub const DYN_CAUSE_QUOTA: u8 = 3;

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
        DYN_CAUSE_QUOTA => "quota-refused",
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
    /// LANE-09 `mem`: the generation's mapped-page footprint, returned
    /// by `spawn_component` at commit (ELF PT_LOAD pages + 4 stack +
    /// heap_pages + argv page) and recorded by `spawn_op_run` right
    /// after `mark_live`. Residency class, not live RSS: every frame
    /// the spawn mapped, all carved from the slot-19 pool.
    pub mapped_pages: u64,
    /// LANE-09 r7 (growth-accounting seam): pages currently CHARGED to
    /// the row's `frameut::ROW_QUOTA_PAGES` budget — the spawn
    /// footprint at commit (`note_mapped` seeds it) plus any post-spawn
    /// growth a map-site grant admitted through `try_charge`. Equals
    /// `mapped_pages` while no growth path exists (`vspace-map-anon`
    /// is dev-only and OFF): the ledgers diverge only once a page
    /// source starts charging mid-life. This is the policy ledger
    /// `mem` renders — the kernel-side enforcement truth is the
    /// VSpace's live leaf count (`count_user_leaf_pages`), which this
    /// figure mirrors exactly as long as every grant routes through
    /// `try_charge`/`uncharge`.
    pub charged_pages: u64,
    /// LANE-09 r6 quota: the mapped-page demand of the last spawn this
    /// row refused for exceeding `frameut::ROW_QUOTA_PAGES` — the
    /// `need=` figure `tasks`/`mem` render next to `quota-refused`.
    /// Written only by `note_quota_refused` (a FREE-row event, never a
    /// lifecycle edge); `mark_live` zeroes it like the other epitaph
    /// fields so a stale figure cannot shadow a new generation.
    pub quota_need: u64,
    /// LANE-09 r10 `prio <idx> <n>`: the generation's CURRENT scheduler
    /// priority. The 250ms dead-probe sweep proves aliveness by
    /// re-setting the child's priority — before `prio` existed that
    /// write was always 128, but a reprioritised row must be re-set to
    /// ITS OWN value or the sweep silently un-starves it (the bug the
    /// `top` STARVED evidence exposed). `mark_live` resets to the
    /// spawn default so a recycled row cannot inherit a lowered prio.
    pub priority: u8,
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
    mapped_pages: 0,
    charged_pages: 0,
    quota_need: 0,
    priority: 128,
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
        r.faulted = false;
        r.fault_vec = 0;
        r.fault_rip = 0;
        r.mapped_pages = 0;
        r.charged_pages = 0;
        r.quota_need = 0;
        // Spawn always commits at the default 128 (spawn_op_run's
        // tcb_set_priority call); a recycled row must not inherit the
        // previous generation's `prio` verdict.
        r.priority = 128;
    }

    /// `prio <idx> <n>` (SPAWN_OP_PRIO) records the row's new base
    /// priority after the kernel accepts it — the 250ms dead-probe
    /// sweep re-sets THIS value, not the spawn default.
    pub fn note_priority(&mut self, row: usize, prio: u8) {
        if self.rows[row].state == DYN_ROW_LIVE {
            self.rows[row].priority = prio;
        }
    }

    /// The generation's current scheduler priority (see `priority`).
    pub fn priority(&self, row: usize) -> u8 {
        self.rows[row].priority
    }

    /// `spawn_op_run` records the new generation's mapped-page count
    /// (the `Ok` payload `spawn_component` returned at commit) for the
    /// `mem` render. Called only right after `mark_live` on a LIVE
    /// row; still gated on LIVE so a stray call cannot resurrect the
    /// figure onto a draining generation.
    pub fn note_mapped(&mut self, row: usize, pages: u64) {
        if self.rows[row].state == DYN_ROW_LIVE {
            self.rows[row].mapped_pages = pages;
            // LANE-09 r7: the spawn footprint IS the row's first charge —
            // the ledger any later growth must extend (a generation can
            // never hold uncharged mapped pages under the quota design).
            self.rows[row].charged_pages = pages;
        }
    }

    /// LANE-09 r7 seam: charge `pages` of post-spawn growth against the
    /// row's `frameut::ROW_QUOTA_PAGES` ledger — the init-side half of
    /// the map-site gate the `SYS_VSPACE_MAP_ANON` arm now runs
    /// kernel-side under its dev feature (`count_user_leaf_pages` +
    /// `MAP_ANON_VSPACE_BUDGET`). LIVE rows only — a FREE/DRAINING/DEAD
    /// row has no generation to charge, so a late grant can never
    /// resurrect or shadow one. Returns true and commits the charge on
    /// `charged + pages <= ROW_QUOTA_PAGES`; false without mutating —
    /// the caller must then refuse the map (fail-closed on u64 wrap
    /// too: `checked_add` treats overflow as over-quota).
    ///
    /// SEAM, deliberately unwired today: nothing can grow a LIVE row's
    /// footprint (the frameut audit block lists why — no reachable
    /// post-spawn frame source). The growth verb — whichever shape the
    /// untyped-debit design takes — MUST run `try_charge` before
    /// committing pages so `mem`'s rendered ledger keeps summing to
    /// the kernel's leaf truth; `uncharge` is the map-failure/rollback
    /// half. See docs/lane09-map-anon-quota-seam.md.
    #[allow(dead_code)]
    pub fn try_charge(&mut self, row: usize, pages: u64) -> bool {
        let r = &mut self.rows[row];
        if r.state != DYN_ROW_LIVE {
            return false;
        }
        match r.charged_pages.checked_add(pages) {
            Some(total) if total <= crate::frameut::ROW_QUOTA_PAGES => {
                r.charged_pages = total;
                true
            }
            _ => false,
        }
    }

    /// Roll back a `try_charge` (the map it paid for failed or was
    /// rolled back — the charge dies with it). Saturating: a ledger
    /// that somehow over-reports a release clamps at 0 rather than
    /// wrapping below it.
    #[allow(dead_code)]
    pub fn uncharge(&mut self, row: usize, pages: u64) {
        let r = &mut self.rows[row];
        r.charged_pages = r.charged_pages.saturating_sub(pages);
    }

    /// The row's live charge — `mapped_pages` plus admitted growth —
    /// what `mem` renders as `mapped=N/256`; 0 on any non-LIVE state
    /// (a dead generation's pages died with its VSpace).
    pub fn charged_pages(&self, row: usize) -> u64 {
        if self.rows[row].state == DYN_ROW_LIVE {
            self.rows[row].charged_pages
        } else {
            0
        }
    }

    /// LANE-09 r6: `spawn_op_run` refused a generation at spawn — its
    /// `need_pages` exceeded the per-row quota. Records the refusal as
    /// the row's `last:` epitaph (`quota-refused`) so `tasks`/`mem`
    /// surface it, exactly where an exited/killed generation would
    /// report. NOT a lifecycle edge: the row stays FREE, `in_use` does
    /// not move, and a later successful `mark_live` clears the epitaph
    /// (fresh claim = fresh history). No-op on any non-FREE row — a
    /// refusal cannot rewrite a live/draining generation's epitaph.
    pub fn note_quota_refused(&mut self, row: usize, name: &[u8], need: u64) {
        if self.rows[row].state != DYN_ROW_FREE {
            return;
        }
        let r = &mut self.rows[row];
        let n = name.len().min(SPAWN_NAME_MAX);
        r.last_cause = DYN_CAUSE_QUOTA;
        r.last_name_len = n as u8;
        r.last_name[..n].copy_from_slice(&name[..n]);
        r.quota_need = need;
    }

    /// The mapped-page demand of the row's last quota-refused spawn —
    /// the `need=` figure rendered next to `quota-refused`; 0 if the
    /// last event on the row was not a quota refusal.
    pub fn quota_need(&self, row: usize) -> u64 {
        if self.rows[row].last_cause == DYN_CAUSE_QUOTA {
            self.rows[row].quota_need
        } else {
            0
        }
    }

    /// Mapped-page footprint of the row's live generation (0 on any
    /// non-LIVE state or before the first `note_mapped`). The spawn
    /// half of the ledger — `mem` renders `charged_pages` (spawn +
    /// admitted growth); this stays for the host mount and any caller
    /// that wants the at-commit figure alone.
    #[allow(dead_code)]
    pub fn mapped_pages(&self, row: usize) -> u64 {
        if self.rows[row].state == DYN_ROW_LIVE {
            self.rows[row].mapped_pages
        } else {
            0
        }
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

    /// LANE-09 spawn-pool cycle gate: may a whole-pool
    /// `SYS_UNTYPED_RESET` even be attempted? A LIVE or DRAINING row
    /// can still own objects carved out of the slot-19 spawn pool (a
    /// live generation's frames are mapped; a draining row's revokes
    /// are in flight), so the attempt is skipped entirely and the
    /// pool keeps draining. A DEAD row does NOT gate: its residue is
    /// a permanently refusing slot, not a generation in flight —
    /// whether its objects still pin the pool is exactly what the
    /// syscall's live-children check answers (busy -> retried on the
    /// next sweep; clean -> reset).
    pub fn pool_resettable(&self) -> bool {
        !self
            .rows
            .iter()
            .any(|r| r.state == DYN_ROW_LIVE || r.state == DYN_ROW_DRAINING)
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
                    if self.last_cause(row) == DYN_CAUSE_QUOTA {
                        // The refused generation's whole mapped
                        // footprint — the number the cap rejected.
                        emit_all(emit, b" need=");
                        emit_dec(emit, self.quota_need(row));
                        emit_all(emit, b"pg");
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
