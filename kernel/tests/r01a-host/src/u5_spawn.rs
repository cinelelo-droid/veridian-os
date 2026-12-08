//! Track U.5 (track-u/5-spawn): the `pm` spawn door — contract,
//! allocator, process table.
//!
//! What the pins prove without booting:
//!
//!   * the wire contract is closed and packed the way the other
//!     session doors are: six request ops contiguous from `0x70`,
//!     three reply classes, the ten-code ERR alphabet, `class |
//!     payload<<32` packing, the 6-word `[pid, state, name]` row
//!     shape, and `pm` as the registry name;
//!   * the programmatic slot pool's geometry is declared and honest:
//!     door objects at 1059..1065 (the door keeps its own minted
//!     territory — it does not move with the pool), four 32-slot
//!     program bands inside `[3760, 3888)` (the U11 bounded raise —
//!     the pool territory relocated from the U5-vintage 1065..1129 to
//!     the surveyed free span at the radix top, abutting the shell's
//!     U8-vintage staging window; the fence is `INIT_ROOT_SLOTS`
//!     itself), a 29-slot stage span per program (`elf + 4 stack + 1
//!     DDENV`), every band disjoint, and the whole region clear of
//!     the surveyed neighbours — the agent frame bands' contiguous
//!     claim bound at the vmm 3888 stage base (the shell window sits
//!     at 1340..1434 since the U.20 relocation (grown +10 at U.30's
//!     demand 70 — Re-aim (u29) — +3 more at U.33's
//!     demand 78 — Re-aim (u33) — +1 at the merged U.32
//!     demand 82 — Re-aim (u32) — +1 at U.35's demand 83
//!     — Re-aim (u35) — +1 at the corr merged 84
//!     — +1 at U.36's demand 87 — Re-aim (u36)
//!     — +4 at U.39's merged demand 91 — Re-aim (u39)
//!     — +3 at U.40's merged demand 94 — Re-aim (u40)) — below every agent
//!     floor, so the 3700-vintage fence is
//!     gone), the LLM worker floors
//!     capped at 3696, the agent-mem untypeds at `1040..=1058`, the
//!     shell band at 2000, the virtio window at 2820; (the count was
//!     thought CDT-arena-bound — the earlier draft died inside
//!     `SYS_RETYPE`'s root-node allocation — but G10's u5-g10-measure
//!     leg showed the draft-era pressure was the 4 KiB-granularity
//!     assistant grant (~1,281 nodes for the 5 MiB declared grant —
//!     49 under the hugepage ruling), not spawn: the full fabric
//!     sustains ~484/2048 nodes, ~10-13 per program; the real bound
//!     was the band territory — two contiguous 32-slot bands at
//!     1065..1129 fenced by the tmpfs domain at 1130 — and U11
//!     discharged it by relocating the territory, not a domain);
//!   * the allocator refuses TYPED on exhaustion (the e1000-stub
//!     rule — never a silent failure), and `release` only ever serves
//!     the failed-spawn rollback;
//!   * the process table records monotonic pids, strips `.elf`,
//!     truncates at the 32-byte name bound, refuses `pid 0` when full
//!     (evidence never a spawn refusal), and flattens rows onto the
//!     wire exactly the way the door's LIST pull serves them.

#[cfg(test)]
mod tests {
    use crate::proc_table::{ProcTable, PROC_NAME_BYTES, PROC_TABLE_MAX};
    use crate::slot_layout::SlotSpan;
    use crate::spawn_contract as sc;
    // Re-aim (pm-internals-r1-corr): the init-era door-thread
    // constants (TCB_SLOT/STACK_BASE/STACK_PAGES) are deleted under
    // F-PMINT-9 — the probe TCB slot is the surviving door-side
    // geometry cell.
    use crate::spawn_pool::{
        program_band, PoolRefusal, SpawnPool, MAX_SPAWNED_PROGRAMS,
        PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS, SPAWN_DOOR_EP_SLOT,
        SPAWN_DOOR_PROBE_TCB_SLOT, SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
    };
    use crate::syscall_abi::AGENT_MEM_UNTYPED_SLOTS;

    // ── contract band ────────────────────────────────────────────

    #[test]
    fn u5_contract_ops_band_closed() {
        // Six request ops, contiguous, all below the reply alphabet.
        assert_eq!(
            sc::SPAWN_REQUEST_OPS_V1,
            [
                sc::SPAWN_OP_HELLO,
                sc::SPAWN_OP_RUN,
                sc::SPAWN_OP_LIST,
                sc::SPAWN_OP_STATUS,
                sc::SPAWN_OP_NEXT,
                sc::SPAWN_OP_CLOSE,
            ]
        );
        for (i, op) in sc::SPAWN_REQUEST_OPS_V1.iter().enumerate() {
            assert_eq!(*op, 0x70 + i as u64);
        }
        assert_eq!(sc::SPAWN_REPLY_OPS_V1, [0x76, 0x77, 0x78]);
        for op in sc::SPAWN_REQUEST_OPS_V1 {
            assert!(op < sc::SPAWN_OP_ACK);
        }
    }

    #[test]
    fn u5_contract_err_alphabet_closed() {
        assert_eq!(sc::SPAWN_ERR_CODES_V1.len(), 10);
        for (i, code) in sc::SPAWN_ERR_CODES_V1.iter().enumerate() {
            assert_eq!(*code, i as u64 + 1);
        }
        // The refusal surface the door can raise — every code named.
        assert_eq!(sc::SPAWN_ERR_POOL_EXHAUSTED, 7);
        assert_eq!(sc::SPAWN_ERR_NO_SUCH_PROGRAM, 6);
        assert_eq!(sc::SPAWN_ERR_PROGRAM_TOO_LARGE, 10);
        assert_eq!(sc::SPAWN_ERR_SPAWN_FAILED, 8);
        assert_eq!(sc::SPAWN_ERR_NO_SUCH_PID, 9);
    }

    #[test]
    fn u5_contract_reply_codec() {
        for class in sc::SPAWN_REPLY_OPS_V1 {
            for payload in [0u64, 1, 7, u32::MAX as u64] {
                let word = sc::spawn_reply(class, payload);
                assert_eq!(sc::spawn_reply_split(word), (class, payload));
            }
        }
        // DONE/ERR next-pull sentinels pack the same way.
        assert_eq!(sc::spawn_reply_split(sc::spawn_reply(sc::SPAWN_OP_DONE, 0)).0, 0x78);
    }

    #[test]
    fn u5_contract_row_and_name_geometry() {
        // `[pid, state, n0..n3]` — the ServiceName layout the door and
        // the shell both serialize against.
        assert_eq!(sc::SPAWN_ROW_WORDS, 6);
        assert_eq!(sc::SPAWN_NAME_WORDS, 4);
        // name + ".elf" stays inside the 32-byte ServiceName field.
        assert!(sc::SPAWN_MAX_NAME_BYTES + 4 <= sc::SPAWN_NAME_WORDS * 8);
        assert_eq!(sc::SPAWN_SERVICE_NAME, "pm");
        assert_eq!(sc::SPAWN_STATE_LIVE, 1);
        // U8: the contract serves v2 (KILL/BUDGET amendment);
        // Track-U B1 (SPAWN-RUNV) moves it to v3 — the negotiation
        // window is [1,3].
        assert_eq!(sc::SPAWN_VERSION, 3); // Re-aim (spawn-runv)
        assert_eq!(sc::SPAWN_VERSION_MIN, 1);
        assert_eq!(sc::SPAWN_VERSION_MAX, 3); // Re-aim (spawn-runv)
    }

    // ── pool geometry ────────────────────────────────────────────

    #[test]
    fn u5_pool_door_and_band_layout() {
        // Door objects hold their own territory: EP, TCB, staged
        // stack — the pool no longer sits beside them (U11 moved it
        // to the radix top).
        assert_eq!(SPAWN_DOOR_EP_SLOT, 1059);
        // Re-aim (pm-internals-r1-corr): F-PMINT-9 deleted the
        // init-era door-thread TCB/stack constants (1060/1061+4) —
        // the door thread is pm's own now; the liveness probe at 944
        // is the surviving door-side slot.
        assert_eq!(SPAWN_DOOR_PROBE_TCB_SLOT, 944);
        // The door's territory ends where the U5-vintage pool began;
        // the U11 relocation freed 1065..1129 (surveyed vacant since —
        // the shell's U.20 window took the 1340..1405 band instead,
        // grown to 1340..1434 at U.30's demand 75 — Re-aim (u30)
        // — to 1340..1434 at U.33's demand 78 — Re-aim (u33)
        // — to 1340..1434 at the merged U.32 demand 82 — Re-aim (u32)
        // — to 1340..1434 at U.35's demand 83 — Re-aim (u35)
        // — to 1340..1434 at U.36's demand 87 — Re-aim (u36)
        // — to 1340..1434 at U.39's merged demand 91 — Re-aim (u39)
        // — to 1340..1434 at U.40's merged demand 94 — Re-aim (u40))
        // and moved the pool to the radix top — the door itself stays
        // put (it is a live thread's minted objects, not a layout
        // contract).
        // Re-aim (pm-internals-r1-corr): the `STACK_BASE +
        // STACK_PAGES == 1065` boundary cell rode the constants
        // F-PMINT-9 deleted; the surveyed boundary itself is what the
        // pool's neighbours still observe.

        // The honest bounds: 4 programs (the U11 bounded raise —
        // band-territory-bound still, but the territory moved: the
        // surveyed free span 3760..4095 at the radix top admits the
        // 4×32 footprint; `pool_limit ≤ next_fence` preserved against
        // `INIT_ROOT_SLOTS` = 4096 with 208 slots of headroom),
        // 32-slot bands, 29-slot stage.
        assert_eq!(MAX_SPAWNED_PROGRAMS, 4);
        assert_eq!(PROGRAM_BAND_STRIDE, 32);
        assert_eq!(SPAWNED_STAGE_SLOTS, 29);
        assert_eq!(SPAWN_POOL_BASE, 3760);
        assert_eq!(SPAWN_POOL_LIMIT, SPAWN_POOL_BASE + 4 * PROGRAM_BAND_STRIDE);
        assert_eq!(SPAWN_POOL_LIMIT, 3888);
        // The region clears the surveyed neighbours: it sits above
        // the shell's U.20-relocated staging window (1340..1434 —
        // grown +10 at U.30's demand 75, +3 at U.33's 78, +1 at the
        // merged U.32 82 — Re-aim (u32), +1 at U.35's 83 — Re-aim (u35),
        // +1 at the corr merged 84, +1 at U.36's 85 — Re-aim (u36),
        // +4 at U.39's merged 91 — Re-aim (u39), +3 at U.40's merged
        // 94 — Re-aim (u40))
        // the band above the transient rodata windows; the
        // contiguous claim's fence above
        // the agent bands is the vmm stage base at 3888 now, per
        // `agent_frame_budget`) and ends inside
        // the radix bound it is fenced by.
        const SHELL_STAGE_LIMIT: u64 = 1434; // Re-aim (u40): loader.rs shell.elf stage_span.limit at merged demand 94 — Re-aim (u39): loader.rs shell.elf stage_span.limit at merged demand 91
        const INIT_ROOT_SLOTS_BOUND: u64 = 4096; // loader.rs INIT_ROOT_SLOTS
        assert!(SPAWN_POOL_BASE > *AGENT_MEM_UNTYPED_SLOTS.iter().max().unwrap());
        assert!(SPAWN_POOL_BASE >= SHELL_STAGE_LIMIT);
        assert!(SPAWN_POOL_LIMIT <= INIT_ROOT_SLOTS_BOUND);
    }

    #[test]
    fn u5_pool_bands_disjoint_and_in_region() {
        for i in 0..MAX_SPAWNED_PROGRAMS as u64 {
            let band = program_band(i);
            assert_eq!(band.cnode_slot, SPAWN_POOL_BASE + i * PROGRAM_BAND_STRIDE);
            assert_eq!(band.tcb_slot, band.cnode_slot + 1);
            assert_eq!(band.anchor_base, band.cnode_slot + 2);
            assert_eq!(band.stage_span.base, band.cnode_slot + 3);
            assert_eq!(band.stage_span.limit, band.stage_span.base + SPAWNED_STAGE_SLOTS);
            // The whole band lives inside the declared pool region.
            assert!(band.stage_span.limit <= band.cnode_slot + PROGRAM_BAND_STRIDE);
            assert!(band.stage_span.limit <= SPAWN_POOL_LIMIT);
            // Bands never overlap each other.
            if i + 1 < MAX_SPAWNED_PROGRAMS as u64 {
                let next = program_band(i + 1);
                assert!(band.stage_span.limit <= next.cnode_slot);
            }
        }
    }

    #[test]
    fn u5_pool_refusal_lattice() {
        let mut pool = SpawnPool::new();
        assert_eq!(pool.live(), 0);
        // The pool's acquires land the bands in order.
        for i in 0..MAX_SPAWNED_PROGRAMS {
            assert_eq!(pool.acquire(), Ok(i));
            assert!(pool.is_used(i));
            assert_eq!(pool.live(), i + 1);
        }
        // The (max+1)th is the typed refusal — never a silent death.
        assert_eq!(pool.acquire(), Err(PoolRefusal::Exhausted));
        assert_eq!(pool.live(), MAX_SPAWNED_PROGRAMS);
        // release is the failed-spawn rollback path only — a freed
        // band rejoins and re-issues in order.
        pool.release(1);
        assert_eq!(pool.live(), MAX_SPAWNED_PROGRAMS - 1);
        assert!(!pool.is_used(1));
        assert_eq!(pool.acquire(), Ok(1));
        // Releasing a free or out-of-range band is a no-op.
        pool.release(1);
        pool.release(1); // already free — idempotent
        pool.release(MAX_SPAWNED_PROGRAMS); // out of range
        assert_eq!(pool.live(), MAX_SPAWNED_PROGRAMS - 1);
    }

    #[test]
    fn u5_pool_stage_demand_fit() {
        // `elf_pages + 5 <= 29` is the same arithmetic the door
        // preflights: a ≤24-PT_LOAD program fits, 25+ is the typed
        // program-too-large refusal.
        assert!(24 + 5 <= SPAWNED_STAGE_SLOTS);
        assert!(25 + 5 > SPAWNED_STAGE_SLOTS);
    }

    // ── process table ────────────────────────────────────────────

    #[test]
    fn u5_proc_record_pids_and_names() {
        let mut t = ProcTable::new();
        assert_eq!(t.len(), 0);
        // Monotonic pids from 1, `.elf` stripped at record.
        // Re-aim (pm-internals-r1-corr): record takes the F-PMINT-2
        // provenance flag — service/boot rows record spawned=false,
        // pool-band spawns record spawned=true.
        let p1 = t.record("registry", 500, false);
        let p2 = t.record("hello.elf", SPAWN_POOL_BASE, true);
        let p3 = t.record("vfs_server.elf", 240, false);
        assert_eq!((p1, p2, p3), (1, 2, 3));
        assert_eq!(t.len(), 3);
        assert_eq!(t.row(0).name_str(), "registry");
        assert_eq!(t.row(1).name_str(), "hello");
        assert_eq!(t.row(2).name_str(), "vfs_server");
        assert_eq!(t.row(1).band_base, SPAWN_POOL_BASE);
        assert_eq!(t.row(1).state, 1); // SPAWN_STATE_LIVE
        assert!(t.row(1).spawned && !t.row(0).spawned); // F-PMINT-2
        assert_eq!(t.find(2).map(|r| r.name_str()), Some("hello"));
        assert!(t.find(9).is_none());
    }

    #[test]
    fn u5_proc_name_bound_and_full_table() {
        let mut t = ProcTable::new();
        // A name past the bound truncates at 32 bytes.
        let long = "abcdefghijklmnopqrstuvwxyz0123456789.elf";
        let p = t.record(long, 0, true);
        assert_eq!(p, 1);
        let row = t.row(0);
        assert_eq!(row.name_str().len(), PROC_NAME_BYTES);
        // A full table records pid 0 — recording is evidence, never a
        // spawn refusal.
        let mut full = ProcTable::new();
        for i in 0..PROC_TABLE_MAX {
            assert_ne!(full.record("p", i as u64, true), 0);
        }
        assert_eq!(full.len(), PROC_TABLE_MAX);
        assert_eq!(full.record("overflow", 0, true), 0);
        assert_eq!(full.len(), PROC_TABLE_MAX);
    }

    #[test]
    fn u5_proc_row_wire_words() {
        let mut t = ProcTable::new();
        t.record("hello.elf", SPAWN_POOL_BASE, true);
        // `[pid, state, n0..n3]` — 'hello' little-endian in word 2.
        assert_eq!(t.row_word(0, 0), 1); // pid
        assert_eq!(t.row_word(0, 1), 1); // live
        let w2 = t.row_word(0, 2).to_le_bytes();
        assert_eq!(&w2[..5], b"hello");
        assert_eq!(t.row_word(0, 3), 0);
        assert_eq!(t.row_word(0, 4), 0);
        assert_eq!(t.row_word(0, 5), 0);
        // Out-of-shape word index is inert.
        assert_eq!(t.row_word(0, 6), 0);
        // The name wire is what a ServiceName client would decode.
        let mut name = [0u8; 32];
        for i in 0..4 {
            name[i * 8..i * 8 + 8]
                .copy_from_slice(&t.row_word(0, 2 + i).to_le_bytes());
        }
        assert_eq!(&name[..5], b"hello");
    }

    // ── Lane 3 (process lifecycle): executable spawn/exit/kill coverage ──
    // The mark_exited/mark_killed legs previously carried only
    // source-text pins; these drive the real mounted static table
    // through spawn -> exit/kill -> band-reuse. Unique band anchors
    // per test keep the shared static order-independent.
    // The mounted table is a shared `static mut` with no internal
    // synchronization: parallel test threads recording at once can
    // overwrite each other's rows, so the static-driving tests
    // serialize on this lock (finisher fix — the seed test's row
    // was lost to exactly that race in its first run).
    static LANE3_STATIC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn lane3_record_truncation_keeps_valid_utf8_prefix() {
        let mut t = ProcTable::new();
        // 31 ASCII bytes + 'é' (2 bytes, straddles the 32-byte bound)
        // + tail: byte-truncation at 32 would publish a lone lead
        // byte and `name_str` would read "" for a valid input name.
        let mut name = "a".repeat(31);
        name.push('\u{00e9}');
        name.push_str("tail");
        let pid = t.record(&name, 0, true);
        assert_ne!(pid, 0);
        let row = t.row(0);
        assert_eq!(row.name_str(), "a".repeat(31).as_str());
        let used = row
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(PROC_NAME_BYTES);
        assert!(core::str::from_utf8(&row.name[..used]).is_ok());
    }

    #[test]
    fn lane3_spawn_exit_reuse_kill_lifecycle() {
        let _lane3_guard = LANE3_STATIC_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use crate::syscall_abi::{
            EXIT_CLASS_EXITED, EXIT_CLASS_FAULTED, EXIT_CLASS_KILLED,
            EXIT_REASON_TCB_DELETE,
        };
        let band = 0x4C33_1000u64;
        let pid1 = crate::proc_table::record("lane3exit", band, true);
        assert_ne!(pid1, 0);
        crate::proc_table::mark_exited(
            band,
            Some((EXIT_CLASS_EXITED << 32) | 7),
        );
        let idx1 = crate::proc_table::find_pid(pid1).unwrap();
        let r1 = crate::proc_table::row(idx1);
        assert_eq!(r1.state, sc::SPAWN_STATE_EXITED);
        assert_eq!(r1.exit_status, 7);
        assert_eq!(
            crate::proc_table::row_word(idx1, 1),
            (7u64 << 32) | sc::SPAWN_STATE_EXITED
        );
        // First-terminal-wins at the proc row: a second mark (even a
        // FAULTED one) never overwrites the standing record.
        crate::proc_table::mark_exited(
            band,
            Some((EXIT_CLASS_FAULTED << 32) | 9),
        );
        let r1 = crate::proc_table::row(idx1);
        assert_eq!((r1.state, r1.exit_status), (sc::SPAWN_STATE_EXITED, 7));

        // Band reuse: the next spawn on the same band takes a fresh
        // pid; the kill mark lands on the new row only.
        let pid2 = crate::proc_table::record("lane3reuse", band, true);
        assert_ne!(pid2, 0);
        assert_ne!(pid2, pid1);
        crate::proc_table::mark_killed(
            band,
            Some((EXIT_CLASS_KILLED << 32) | 55),
        );
        let idx2 = crate::proc_table::find_pid(pid2).unwrap();
        let r2 = crate::proc_table::row(idx2);
        assert_eq!((r2.state, r2.exit_status), (sc::SPAWN_STATE_KILLED, 55));
        let r1 = crate::proc_table::row(idx1);
        assert_eq!((r1.state, r1.exit_status), (sc::SPAWN_STATE_EXITED, 7));

        // FAULTED class publishes through mark_exited; a dropped
        // kernel record falls back to EXIT_REASON_TCB_DELETE on kill.
        let band_f = 0x4C33_3000u64;
        let pid_f = crate::proc_table::record("lane3fault", band_f, true);
        crate::proc_table::mark_exited(
            band_f,
            Some((EXIT_CLASS_FAULTED << 32) | 14),
        );
        let rf = crate::proc_table::row(crate::proc_table::find_pid(pid_f).unwrap());
        assert_eq!((rf.state, rf.exit_status), (sc::SPAWN_STATE_FAULTED, 14));

        let band_k = 0x4C33_4000u64;
        let pid_k = crate::proc_table::record("lane3killfb", band_k, true);
        crate::proc_table::mark_killed(band_k, None);
        let rk = crate::proc_table::row(crate::proc_table::find_pid(pid_k).unwrap());
        assert_eq!(
            (rk.state, rk.exit_status),
            (sc::SPAWN_STATE_KILLED, EXIT_REASON_TCB_DELETE)
        );
    }

    #[test]
    fn lane3_seed_row_never_takes_spawned_mark() {
        let _lane3_guard = LANE3_STATIC_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // F-PMINT-2 provenance: a seed (spawned=false) row anchored
        // numerically on the same band must stay LIVE when the
        // spawned row on that band is marked exited.
        let band = 0x4C33_2000u64;
        let seed = crate::proc_table::record("lane3seed", band, false);
        let spawned = crate::proc_table::record("lane3spawn", band, true);
        assert_ne!(seed, 0);
        assert_ne!(spawned, 0);
        crate::proc_table::mark_exited(band, None);
        let rs = crate::proc_table::row(crate::proc_table::find_pid(seed).unwrap());
        assert_eq!((rs.state, rs.exit_status), (sc::SPAWN_STATE_LIVE, 0));
        let rp = crate::proc_table::row(crate::proc_table::find_pid(spawned).unwrap());
        assert_eq!((rp.state, rp.exit_status), (sc::SPAWN_STATE_EXITED, 0));
    }

    #[test]
    fn lane3_pool_tid_lifecycle() {
        let mut pool = SpawnPool::new();
        let i = pool.acquire().unwrap();
        pool.record_tid(i, 4242);
        assert!(pool.tid_is_spawned(4242));
        assert_eq!(pool.band_tid(i), 4242);
        pool.release(i);
        assert!(!pool.tid_is_spawned(4242));
        assert_eq!(pool.band_tid(i), 0);
        // F-PMINT-6: a tid can never bind onto a free band.
        pool.record_tid(i, 777);
        assert_eq!(pool.band_tid(i), 0);
        assert!(!pool.tid_is_spawned(777));
        // Double release is inert — the live count never underflows.
        pool.release(i);
        assert_eq!(pool.live(), 0);
    }

    #[test]
    fn u5_slotspan_shape() {
        // The band's stage span is a real SlotSpan the loader's
        // preflight can consume directly.
        let band = program_band(2);
        let span: SlotSpan = band.stage_span;
        assert!(span.base >= SPAWN_POOL_BASE);
        assert_eq!(span.limit - span.base, SPAWNED_STAGE_SLOTS);
    }
}
// Re-aim (u38): the sed lane's wave re-aimed this pin (stage-span/consume/ledger cells re-derived to merged truth).
