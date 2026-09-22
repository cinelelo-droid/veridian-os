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
//! The state word IS the exit status — `SYS_PROCESS_EXIT` carries
//! no status word (the kernel's arm ignores message registers), so
//! no exit code exists and none is fabricated (the limit is named
//! verbatim in the v2 contract amendment).
//!
//! The table is `static mut` with single-writer serialization: the
//! boot path records every row before the door thread starts, and the
//! door thread is the only post-boot accessor — the same ordering the
//! init slot map already relies on. Pure geometry — no syscalls, no
//! allocation; the host harness mounts this file by `#[path]` and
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
    /// `SPAWN_STATE_KILLED` (3) once KILL tears it down. The state
    /// word is the whole exit-status record — no exit code exists.
    pub state: u64,
    /// Program name bytes (NUL-padded, `.elf` stripped at record).
    pub name: [u8; PROC_NAME_BYTES],
    /// The band/slot anchor the spawn consumed — the agent's frame
    /// base, the spec's stage-span base, or the pool band base.
    pub band_base: u64,
}

impl ProcRow {
    pub const EMPTY: Self = Self {
        pid: 0,
        state: 0,
        name: [0; PROC_NAME_BYTES],
        band_base: 0,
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
    /// name bound, assigns the next pid. Returns the pid, or `0` on a
    /// full table (recording is evidence — never a spawn refusal).
    pub fn record(&mut self, name: &str, band_base: u64) -> u64 {
        if self.len >= PROC_TABLE_MAX {
            return 0;
        }
        let stripped = name.strip_suffix(".elf").unwrap_or(name);
        let mut field = [0u8; PROC_NAME_BYTES];
        let n = stripped.len().min(PROC_NAME_BYTES);
        field[..n].copy_from_slice(&stripped.as_bytes()[..n]);
        let pid = self.next_pid;
        self.next_pid += 1;
        self.rows[self.len] = ProcRow {
            pid,
            state: 1,
            name: field,
            band_base,
        };
        self.len += 1;
        pid
    }

    /// One row's wire word `w` (`w < 6`): `[pid, state, name_w0..w3]`
    /// — the `ServiceName` little-endian-in-word layout the contract's
    /// `SPAWN_ROW_WORDS` shape publishes.
    pub fn row_word(&self, index: usize, w: usize) -> u64 {
        let row = &self.rows[index];
        match w {
            0 => row.pid,
            1 => row.state,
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

/// The init-owned table — `static mut` behind `addr_of!`/`addr_of_mut!`
/// accessors (edition-2024 `static_mut_refs`): the single-writer
/// serialization documented in the module header is what makes the
/// raw-pointer derefs sound — every boot-path record happens-before
/// the door thread's `tcb_start`, and the door thread is the only
/// post-boot accessor.
static mut PROC_TABLE: ProcTable = ProcTable::new();

/// Record a spawn — boot path and the door's RUN handler.
pub(crate) fn record(name: &str, band_base: u64) -> u64 {
    unsafe { (*core::ptr::addr_of_mut!(PROC_TABLE)).record(name, band_base) }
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

/// Mark the row anchored on `band_base` as `SPAWN_STATE_EXITED` —
/// the pool sweep's only proc-side touch (a spawned program's row is
/// recorded with `band_base = band.cnode_slot`). Rows stay append-only,
/// so a re-used band carries one `exited` history row per prior life;
/// the sweep targets the band's still-live row — at most one exists
/// (reap marks before release; a failed spawn records no row).
pub(crate) fn mark_exited(band_base: u64) {
    let table = unsafe { &mut *core::ptr::addr_of_mut!(PROC_TABLE) };
    if let Some(row) = table.rows[..table.len].iter_mut().find(|r| {
        r.band_base == band_base
            && r.state == veridian_shared::spawn_contract::SPAWN_STATE_LIVE
    }) {
        row.state = veridian_shared::spawn_contract::SPAWN_STATE_EXITED;
    }
}

/// Mark the band's still-live row `SPAWN_STATE_KILLED` — the KILL
/// op's record: the death was door-initiated, not sweep-observed
/// (`exited` stays the sweep's mark). Same at-most-one-live-row-per-
/// band invariant as `mark_exited`.
pub(crate) fn mark_killed(band_base: u64) {
    let table = unsafe { &mut *core::ptr::addr_of_mut!(PROC_TABLE) };
    if let Some(row) = table.rows[..table.len].iter_mut().find(|r| {
        r.band_base == band_base
            && r.state == veridian_shared::spawn_contract::SPAWN_STATE_LIVE
    }) {
        row.state = veridian_shared::spawn_contract::SPAWN_STATE_KILLED;
    }
}
