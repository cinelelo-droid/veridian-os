//! The pm proc table's executable lifecycle — spawn -> exit -> reap,
//! kill -> reap, band reuse, the fault class, and the seed-row
//! provenance gate. Everything below drives the production
//! `pm/src/proc_table.rs` mounted by `#[path]`: `record`, `mark_exited`,
//! `mark_killed`, `row`, `row_word` on the real `static mut` table.
//!
//! The r01a-host suite could only read this file as text (`track_u8`'s
//! `u8_*` pins) and cannot run on a Windows/MSVC host; this battery is
//! the behavioural half.

#[cfg(test)]
mod tests {
    use crate::proc_table::{
        ProcRow, find_pid, len, mark_exited, mark_killed, record, row, row_word,
    };
    use crate::spawn_contract as sc;
    use crate::syscall_abi::{
        EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED, EXIT_REASON_TCB_DELETE,
    };

    /// The mounted table is a `static mut`: these tests serialize on
    /// one mutex so the harness thread count cannot interleave writes
    /// (the door's own single-writer discipline, harness-side).
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The row carrying `pid`, freshly read from the production table.
    fn row_of(pid: u64) -> ProcRow {
        let i = find_pid(pid).unwrap_or_else(|| panic!("proc row {pid} vanished"));
        row(i)
    }

    /// One test function on purpose: the table is a `static mut` whose
    /// single-writer discipline is "the door thread", so splitting these
    /// legs across test functions (cargo's default parallel harness)
    /// would race its own writes. Sequencing them in one body is the
    /// harness-side equivalent of the door's single thread.
    #[test]
    fn l3_spawn_exit_reap_and_kill_reap() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        // Distinct band anchors from the pool geometry (3760 + i*32) so
        // no leg can alias another's row.
        const BAND_EXIT: u64 = 3760 + 3 * 32; // 3856, band 3
        const BAND_REUSE: u64 = 3760; // band 0
        const BAND_SEED: u64 = 3760 + 2 * 32; // 3824, band 2

        // ── leg 1: spawn -> exit -> reap (the `run bye 7` shape) ────
        //
        // `spawn_named` records the row LIVE on `band.cnode_slot`
        // (spawned = true) after `tcb_start`; the sweep's
        // `band_dead_status` later consumes the kernel's
        // `EXIT_CLASS_EXITED | code` record and hands it to
        // `mark_exited`.
        let before = len();
        let pid = record("bye", BAND_EXIT, true);
        assert_ne!(pid, 0, "record refused a legal row");
        assert_eq!(len(), before + 1, "record must append exactly one row");

        let spawned = row_of(pid);
        assert_eq!(spawned.state, sc::SPAWN_STATE_LIVE);
        assert_eq!(spawned.exit_status, 0);
        assert_eq!(spawned.name_str(), "bye");
        assert!(spawned.spawned, "door-recorded rows carry provenance");
        assert_eq!(spawned.band_base, BAND_EXIT);
        assert_eq!(spawned.pid, pid);
        // The wire word a `ps`/`status` pull serves: bare state.
        assert_eq!(row_word(find_pid(pid).unwrap(), 1), sc::SPAWN_STATE_LIVE);

        // `bye 7` exits: kernel record = class EXITED, low-32 code 7.
        mark_exited(BAND_EXIT, Some((EXIT_CLASS_EXITED << 32) | 7));
        let exited = row_of(pid);
        assert_eq!(exited.state, sc::SPAWN_STATE_EXITED);
        assert_eq!(exited.exit_status, 7, "the child's own exit code");
        // `state | code<<32` — the Wave-B3 wait readback's exact field.
        assert_eq!(
            row_word(find_pid(pid).unwrap(), 1),
            sc::SPAWN_STATE_EXITED | (7 << 32)
        );

        // reap-once: the kernel record is pop-on-READ, so a later sweep
        // finds no live row and must not rewrite the history.
        mark_exited(BAND_EXIT, Some((EXIT_CLASS_EXITED << 32) | 9));
        assert_eq!(row_of(pid).state, sc::SPAWN_STATE_EXITED);
        assert_eq!(row_of(pid).exit_status, 7);

        // ── leg 2: band reuse, then kill -> reap ────────────────────
        //
        // The reap released the band; the next RUN re-acquires it and
        // records a new live row. The dead row stays as history (rows
        // are append-only) — and the mark must hit only the live one.
        let first = record("hello", BAND_REUSE, true);
        mark_exited(BAND_REUSE, None); // no record -> plain exited/0
        assert_eq!(row_of(first).state, sc::SPAWN_STATE_EXITED);
        assert_eq!(row_of(first).exit_status, 0);

        let second = record("bye", BAND_REUSE, true);
        assert!(second > first, "pids are monotonic across band reuse");
        assert_eq!(
            row_of(first).state,
            sc::SPAWN_STATE_EXITED,
            "reuse must not revive or rewrite the history row"
        );
        assert_eq!(row_of(second).state, sc::SPAWN_STATE_LIVE);

        // KILL: TCB_DELETE's kernel record is class KILLED with the
        // delete reason; the door's `mark_killed` publishes that class.
        mark_killed(BAND_REUSE, Some((EXIT_CLASS_KILLED << 32) | EXIT_REASON_TCB_DELETE));
        let killed = row_of(second);
        assert_eq!(killed.state, sc::SPAWN_STATE_KILLED);
        assert_eq!(killed.exit_status, EXIT_REASON_TCB_DELETE);
        assert_eq!(
            row_word(find_pid(second).unwrap(), 1),
            sc::SPAWN_STATE_KILLED | (EXIT_REASON_TCB_DELETE << 32)
        );
        // A mark on the already-reaped band is inert: the history row
        // keeps the first-terminal class.
        assert_eq!(row_of(first).state, sc::SPAWN_STATE_EXITED);

        // ── leg 3: the fault class and the seed-row gate ────────────
        //
        // A parked-FAULTED band the priority probe reads as live is
        // reaped through the same mark; the class is published as
        // `faulted`, never as a clean exit.
        let faulted = record("fetch", BAND_SEED, true);
        mark_exited(BAND_SEED, Some((EXIT_CLASS_FAULTED << 32) | 2));
        assert_eq!(row_of(faulted).state, sc::SPAWN_STATE_FAULTED);
        assert_eq!(row_of(faulted).exit_status, 2);

        // F-PMINT-2: a pack-seed row (spawned = false) whose anchor
        // numerically coincides with a pool band must NEVER take that
        // band's mark — KILL/reap resolve pool bands only.
        let seed = record("registry", BAND_SEED, false);
        assert!(!row_of(seed).spawned);
        mark_exited(BAND_SEED, Some((EXIT_CLASS_EXITED << 32) | 1));
        mark_killed(BAND_SEED, Some((EXIT_CLASS_KILLED << 32) | EXIT_REASON_TCB_DELETE));
        assert_eq!(
            row_of(seed).state,
            sc::SPAWN_STATE_LIVE,
            "a seed row's init-root anchor must not resolve through band_index_of"
        );
        assert_eq!(row_of(seed).exit_status, 0);

        // The seed row is the last row recorded; the table stayed
        // append-only throughout (6 rows: bye, hello, bye, fetch, seed
        // — 5 records on top of whatever the harness started with).
        assert_eq!(len(), before + 5);
    }

    /// `record` refuses an empty name (F-PMINT-7) and never mints a row,
    /// so a nameless spawn cannot hide in the pull stream.
    #[test]
    fn l3_record_refuses_an_empty_name() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let before = len();
        assert_eq!(record("", 3760 + 32, true), 0);
        assert_eq!(record(".elf", 3760 + 32, true), 0);
        assert_eq!(len(), before, "a refused record appends nothing");
    }

    /// The name field strips `.elf` and is bounded at 32 bytes — the
    /// `ps` row's `name_w0..w3` packing depends on it.
    #[test]
    fn l3_record_strips_and_packs_the_name_field() {
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let pid = record("filereader.elf", 3760 + 32, true);
        assert_ne!(pid, 0);
        assert_eq!(row_of(pid).name_str(), "filereader");
        let mut bytes = [0u8; 32];
        for w in 0..4 {
            bytes[w * 8..w * 8 + 8]
                .copy_from_slice(&row_word(find_pid(pid).unwrap(), 2 + w).to_le_bytes());
        }
        assert_eq!(&bytes[..10], b"filereader");
        assert!(bytes[10..].iter().all(|&b| b == 0), "NUL-padded tail");
    }
}
