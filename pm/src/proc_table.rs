//! Track U.5 (R-U-6): init's process table — the bookkeeping records
//! behind the `pm` door's LIST/STATUS. Every spawn the loader
//! completes records a row: boot-time agents (`spawn_agent` kinds),
//! the static `DRIVER_DOMAINS` rows, and the runtime pool programs the
//! door mints on RUN. Rows are append-only — there is no row removal
//! (the full lifecycle wire is U8's), and the state field is now
//! honest in both directions: `live` is what init corroborates at
//! spawn, `exited` is the RUN-time lazy sweep's record once the
//! domain's band TCB stops resolving (U-rev M-U-1b — a row's `live`
//! is still optimistic between the exit and the next RUN that reaps
//! the band). U8 adds `killed`: the KILL op's door-initiated record.
//! The state word carries the exit status — ADR-0013 amended
//! `SYS_PROCESS_EXIT` to take a caller-supplied code, and the kernel
//! records a `class<<32 | code` word the sweep reads via
//! `SYS_TCB_EXIT_STATUS`. Word 1 of the row packs
//! `state | exit_code<<32`: state stays the low-32 class (live /
//! exited / killed / faulted), the code rides the high half — a
//! pre-amendment reader still parses `state` exactly when code=0.
//!
//! The table is `static mut` with single-writer serialization: the
//! boot path records every row before the door thread starts, and the
//! door thread is the only post-boot accessor — the same ordering the
//! init slot map already relies on. Pure geometry — no syscalls, no
//! allocation (L3 3.2: when the table is full, `record` recycles the
//! oldest dead pool row — see `recycle_oldest_dead`); the host harness mounts this file by `#[path]` and
//! drives the record/row-word contract.

/// Process-table capacity — registry + 3 agent kinds + 8
/// `DRIVER_DOMAINS` rows + `MAX_SPAWNED_PROGRAMS` pool programs, plus
/// headroom; a full table records `0` pids for later rows (recording
/// is evidence, never a spawn refusal).
pub const PROC_TABLE_MAX: usize = 20;
/// Row name bound — the `ServiceName` 32-byte field, `.elf` stripped.
pub const PROC_NAME_BYTES: usize = 32;

/// One process-table row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProcRow {
    /// Monotonic pid — registration order, `1..`.
    pub pid: u64,
    /// `SPAWN_STATE_LIVE` (1) while the domain runs;
    /// `SPAWN_STATE_EXITED` (2) once the pool sweep reaps its band;
    /// `SPAWN_STATE_KILLED` (3) once KILL tears it down;
    /// `SPAWN_STATE_FAULTED` (4) once the kernel records a faulted
    /// status for the band's TCB.
    pub state: u64,
    /// ADR-0013: the low-32 code of the kernel-carried exit-status
    /// word — the `exit(code)` argument for EXITED rows, the
    /// kernel-assigned reason for KILLED/FAULTED. 0 when the row is
    /// live or the kernel record was already consumed/not recorded.
    /// Published as `state | exit_status<<32` in row word 1.
    pub exit_status: u64,
    /// Program name bytes (NUL-padded, `.elf` stripped at record).
    pub name: [u8; PROC_NAME_BYTES],
    /// The band/slot anchor the spawn consumed — the agent's frame
    /// base, the spec's stage-span base, or the pool band base.
    pub band_base: u64,
    /// corr/pm-internals-r1 (F-PMINT-2): row provenance — `true`
    /// only on a row the door recorded for a pool-band spawn,
    /// `false` on a seed row replayed from the delegation pack
    /// (init-root anchors). The pack's band_base numbers are
    /// init-side slot coordinates; the pool's are pm-root — the two
    /// namespaces coincide numerically (pm's own init-side stage
    /// span IS the pool's 3760..3888 territory), so KILL and the
    /// mark_* legs gate on this flag and never resolve a seed row's
    /// anchor through `band_index_of`.
    pub spawned: bool,
}

impl ProcRow {
    pub const EMPTY: Self = Self {
        pid: 0,
        state: 0,
        exit_status: 0,
        name: [0; PROC_NAME_BYTES],
        band_base: 0,
        spawned: false,
    };

    /// The row's name as a str (NUL-trimmed).
    pub fn name_str(&self) -> &str {
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(PROC_NAME_BYTES);
        core::str::from_utf8(&self.name[..len]).unwrap_or("")
    }
}

/// The pure-geometry table — the static instance lives in
/// `spawn_door` (single-writer serialization documented above).
pub struct ProcTable {
    rows: [ProcRow; PROC_TABLE_MAX],
    len: usize,
    next_pid: u64,
}

impl ProcTable {
    pub const fn new() -> Self {
        Self {
            rows: [ProcRow::EMPTY; PROC_TABLE_MAX],
            len: 0,
            next_pid: 1,
        }
    }

    /// Live row count.
    pub fn len(&self) -> usize {
        self.len
    }

    /// The row at `index` (`index < len`).
    pub fn row(&self, index: usize) -> &ProcRow {
        &self.rows[index]
    }

    /// The row carrying `pid`, when one exists.
    pub fn find(&self, pid: u64) -> Option<&ProcRow> {
        self.rows[..self.len].iter().find(|r| r.pid == pid)
    }

    /// Record a spawn: strips a trailing `.elf`, truncates to the
    /// name bound, assigns the next pid. `spawned` is the F-PMINT-2
    /// provenance flag — `true` only for a pool-band spawn the door
    /// itself committed; pack-seed replays pass `false` so a seed
    /// row's anchor can never resolve through `band_index_of`.
    /// Returns the pid, or `0` on a full table (recording is
    /// evidence, never a spawn refusal) — or when the packed name
    /// field carries a pull-sentinel word (corr/door-3-l1, L-D3R-1):
    /// every proc-row producer funnels through this record, so the
    /// `decode_name` mint gate's derived-set ruling is enforced at
    /// the funnel — the pack-seed replay and any future producer get
    /// the same refusal the RUN/RUNV decode applies. An unrecordable
    /// name mints no row, so its field words can never ride the
    /// LIST/STATUS pull. F-PMINT-7: a name that strips to empty
    /// (`".elf"`, `""`) is likewise refused — an empty row is
    /// never minted (interior NULs cannot reach the funnel: the
    /// door's `decode_name` dirty-tail rule and the pack seed's
    /// first-NUL `name_len` both stop before one).
    pub fn record(&mut self, name: &str, band_base: u64, spawned: bool) -> u64 {
        let stripped = name.strip_suffix(".elf").unwrap_or(name);
        if stripped.is_empty() {
            return 0;
        }
        let mut field = [0u8; PROC_NAME_BYTES];
        let n = stripped.len().min(PROC_NAME_BYTES);
        field[..n].copy_from_slice(&stripped.as_bytes()[..n]);
        if !name_field_pull_safe(&field) {
            return 0;
        }
        if self.len >= PROC_TABLE_MAX && !self.recycle_oldest_dead() {
            return 0;
        }
        // The pid rides word 0 of every LIST/STATUS row on the pull
        // stream, where DONE (0x78) / ERR (0x77) / lapse words are
        // stream control: a pid equal to one is a proven wire
        // collision (pid 119 read as `wait ... lapsed`). Skip those
        // values; pids stay monotone, just gapped.
        while pid_pull_hazard(self.next_pid) {
            self.next_pid += 1;
        }
        let pid = self.next_pid;
        self.next_pid += 1;
        self.rows[self.len] = ProcRow {
            pid,
            state: 1,
            exit_status: 0,
            name: field,
            band_base,
            spawned,
        };
        self.len += 1;
        pid
    }

    /// L3 3.2: the table was append-only, so a full table refused
    /// every later RUN with `proc-table-full` after 13 spawns (7 seed
    /// rows + 13 = PROC_TABLE_MAX) even with all pool bands free.
    /// Drop the OLDEST row that is provably dead AND was minted by the
    /// pool door (`spawned`, state != live). Seed rows and live rows
    /// are never recycled; newer dead rows (whose exit code a `wait`
    /// may still read) outlive older ones. Later rows shift down, so
    /// order and monotone pids are preserved. False when none exists.
    fn recycle_oldest_dead(&mut self) -> bool {
        let Some(victim) = self.rows[..self.len]
            .iter()
            .position(|r| r.spawned && r.state != 1)
        else {
            return false;
        };
        let mut i = victim;
        while i + 1 < self.len {
            self.rows[i] = self.rows[i + 1];
            i += 1;
        }
        self.len -= 1;
        self.rows[self.len] = ProcRow::EMPTY;
        true
    }

    /// One row's wire word `w` (`w < 6`): `[pid, state, name_w0..w3]`
    /// — the `ServiceName` little-endian-in-word layout the contract's
    /// `SPAWN_ROW_WORDS` shape publishes. ADR-0013: word 1 packs
    /// `state | exit_code<<32` — the kernel-carried status's low-32
    /// `code` rides the high half; live rows carry 0, so a
    /// pre-amendment reader still sees `state` exactly.
    pub fn row_word(&self, index: usize, w: usize) -> u64 {
        let row = &self.rows[index];
        match w {
            0 => row.pid,
            1 => row.state | (row.exit_status << 32),
            2..=5 => {
                let start = (w - 2) * 8;
                let mut buf = [0u8; 8];
                buf.copy_from_slice(&row.name[start..start + 8]);
                u64::from_le_bytes(buf)
            }
            _ => 0,
        }
    }
}

/// corr/door-3-l1 (L-D3R-1): does a packed 32-byte proc-row name
/// field stay clear of the pull's stream-control words? The refused
/// set is derived from the constants — a bare `SPAWN_OP_DONE` /
/// `SPAWN_OP_ERR` word or the kernel lapse band — the same ruling
/// `decode_name` applies to minted names (F-DOOR2-3). Applied at the
/// record funnel so the pack-seed replay (and any future producer)
/// cannot mint a row whose name words collide with stream control on
/// every LIST/STATUS pull.
fn pid_pull_hazard(pid: u64) -> bool {
    use veridian_shared::spawn_contract as sc;
    pid == sc::SPAWN_OP_DONE
        || pid == sc::SPAWN_OP_ERR
        || veridian_shared::syscall_abi::is_lapse_word(pid)
}

fn name_field_pull_safe(field: &[u8; PROC_NAME_BYTES]) -> bool {
    use veridian_shared::spawn_contract as sc;
    use veridian_shared::syscall_abi::is_lapse_word;
    !(0..PROC_NAME_BYTES / 8).any(|w| {
        let word =
            u64::from_le_bytes(field[w * 8..w * 8 + 8].try_into().unwrap());
        word == sc::SPAWN_OP_DONE || word == sc::SPAWN_OP_ERR || is_lapse_word(word)
    })
}

/// The init-owned table — `static mut` behind `addr_of!`/`addr_of_mut!`
/// accessors (edition-2024 `static_mut_refs`): the single-writer
/// serialization documented in the module header is what makes the
/// raw-pointer derefs sound — every boot-path record happens-before
/// the door thread's `tcb_start`, and the door thread is the only
/// post-boot accessor.
static mut PROC_TABLE: ProcTable = ProcTable::new();

/// Record a spawn — the pack's seed replay (`spawned = false`) and
/// the door's RUN/RUNV commit (`spawned = true`, F-PMINT-2).
pub(crate) fn record(name: &str, band_base: u64, spawned: bool) -> u64 {
    unsafe {
        (*core::ptr::addr_of_mut!(PROC_TABLE)).record(name, band_base, spawned)
    }
}

/// Live row count.
pub(crate) fn len() -> usize {
    unsafe { (*core::ptr::addr_of!(PROC_TABLE)).len() }
}

/// The row at `index` (`index < len()`).
pub(crate) fn row(index: usize) -> ProcRow {
    unsafe { *(*core::ptr::addr_of!(PROC_TABLE)).row(index) }
}

/// One row's wire word — the door's pull flattening.
pub(crate) fn row_word(index: usize, w: usize) -> u64 {
    unsafe { (*core::ptr::addr_of!(PROC_TABLE)).row_word(index, w) }
}

/// The index of the row carrying `pid`, when one exists.
pub(crate) fn find_pid(pid: u64) -> Option<usize> {
    (0..len()).find(|&i| row(i).pid == pid)
}

/// Mark the row anchored on `band_base` as dead from a sweep-observed
/// terminal transition — the pool sweep's only proc-side touch (a
/// spawned program's row is recorded with `band_base =
/// band.cnode_slot`). `kernel_status` is the kernel-carried status
/// word the sweep read via `tcb_exit_status`: `None` (no record /
/// already reaped) degrades to plain `exited` — the pre-amendment
/// record. Rows stay append-only, so a re-used band carries one dead
/// history row per prior life; the sweep targets the band's
/// still-live row — at most one exists (reap marks before release; a
/// failed spawn records no row).
pub(crate) fn mark_exited(band_base: u64, kernel_status: Option<u64>) {
    use veridian_shared::spawn_contract as sc;
    use veridian_shared::syscall_abi::{EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED};
    let table = unsafe { &mut *core::ptr::addr_of_mut!(PROC_TABLE) };
    let (state, code) = match kernel_status {
        Some(word) => {
            let class = word >> 32;
            (
                if class == EXIT_CLASS_FAULTED {
                    sc::SPAWN_STATE_FAULTED
                } else if class == EXIT_CLASS_KILLED {
                    // exit-status-r1-corr (F-ES1-5): a kernel KILLED
                    // record reaching the sweep (internal teardown,
                    // fault-reply park, or a raced door kill) publishes
                    // killed-with-code — the honest class, not a
                    // clean exit.
                    sc::SPAWN_STATE_KILLED
                } else {
                    // EXITED or an unknown class reaching the sweep —
                    // `exited` is the conservative dead-state.
                    sc::SPAWN_STATE_EXITED
                },
                word & 0xFFFF_FFFF,
            )
        }
        None => (sc::SPAWN_STATE_EXITED, 0),
    };
    if let Some(row) = table.rows[..table.len].iter_mut().find(|r| {
        // F-PMINT-2: spawned provenance only — a seed row's init-root
        // anchor may coincide numerically with a pm-root band base;
        // it must never take the mark meant for the band's row.
        r.spawned && r.band_base == band_base && r.state == sc::SPAWN_STATE_LIVE
    }) {
        row.state = state;
        row.exit_status = code;
    }
}

/// Mark the band's still-live row `SPAWN_STATE_KILLED` — the KILL
/// op's record: the death was door-initiated, not sweep-observed
/// (`exited`/`faulted` stay the sweep's marks). exit-status-r1-corr
/// (F-ES1-5): the published code is the consumed kernel record's own
/// low-32 reason — the kill the kernel actually recorded (a raced
/// kernel-internal kill reports its own reason, not TCB_DELETE) —
/// with `EXIT_REASON_TCB_DELETE` as the fallback only when the
/// bounded table dropped the record. Same
/// at-most-one-live-row-per-band invariant as `mark_exited`.
pub(crate) fn mark_killed(band_base: u64, kernel_status: Option<u64>) {
    let table = unsafe { &mut *core::ptr::addr_of_mut!(PROC_TABLE) };
    if let Some(row) = table.rows[..table.len].iter_mut().find(|r| {
        // F-PMINT-2: same provenance gate as mark_exited.
        r.spawned
            && r.band_base == band_base
            && r.state == veridian_shared::spawn_contract::SPAWN_STATE_LIVE
    }) {
        row.state = veridian_shared::spawn_contract::SPAWN_STATE_KILLED;
        row.exit_status = kernel_status
            .map(|word| word & 0xFFFF_FFFF)
            .unwrap_or(veridian_shared::syscall_abi::EXIT_REASON_TCB_DELETE);
    }
}

#[cfg(test)]
mod recycle_tests {
    use super::*;

    #[test]
    fn full_table_recycles_oldest_dead_pool_row_only() {
        let mut t = ProcTable::new();
        for i in 0..7 {
            assert_eq!(t.record("seed", i, false), i + 1);
        }
        // 13 pool rows fill the table; all live -> next record refused.
        for i in 0..13u64 {
            assert_eq!(t.record("bye", 100 + i, true), 8 + i);
        }
        assert_eq!(t.record("bye", 200, true), 0);
        // Seed rows are never recycled even when dead.
        t.rows[0].state = 2;
        assert_eq!(t.record("bye", 200, true), 0);
        // Kill two pool rows: the OLDEST dead one (pid 9) goes.
        t.rows[8].state = 2;
        t.rows[9].state = 3;
        let pid = t.record("hello", 201, true);
        assert_eq!(pid, 21);
        assert_eq!(t.len(), PROC_TABLE_MAX);
        assert!(t.find(9).is_none());
        assert!(t.find(10).is_some());
        assert_eq!(t.row(PROC_TABLE_MAX - 1).pid, 21);
    }

    #[test]
    fn pids_never_collide_with_pull_sentinels() {
        use veridian_shared::spawn_contract as sc;
        let mut t = ProcTable::new();
        let mut seen = 0u64;
        for i in 0..400u64 {
            let pid = t.record("hello", i, true);
            assert_ne!(pid, 0);
            assert_ne!(pid, sc::SPAWN_OP_ERR, "pid 119 collides with ERR");
            assert_ne!(pid, sc::SPAWN_OP_DONE, "pid 120 collides with DONE");
            assert!(pid > seen, "pids stay monotone");
            seen = pid;
            let last = t.len() - 1;
            t.rows[last].state = 2;
        }
        assert_eq!(seen, 400 + 2);
    }
}
