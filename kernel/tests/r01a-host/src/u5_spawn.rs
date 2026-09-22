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
//!     door objects at 1059..1065, two 32-slot program bands inside
//!     `[1065, 1129)`, a 29-slot stage span per program (`elf + 4
//!     stack + 1 DDENV`), every band disjoint, and the whole region
//!     clear of the surveyed neighbours — the agent-mem untypeds at
//!     `1040..=1058`, the agent frame bands on the `500+idx*1000`
//!     stride, the shell band at 2000, the virtio window at 2820;
//!     (the count was thought CDT-arena-bound — the earlier draft
//!     died inside `SYS_RETYPE`'s root-node allocation — but G10's
//!     u5-g10-measure leg showed the draft-era pressure was the
//!     4 KiB-granularity assistant grant (~1,281 nodes for the 5 MiB
//!     declared grant — 49 under the hugepage ruling), not spawn:
//!     the full fabric sustains ~484/2048 nodes, ~10-13 per program;
//!     the real bound is the band territory — two contiguous 32-slot
//!     bands at 1065..1129 fenced by the tmpfs domain at 1130);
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
    use crate::spawn_pool::{
        program_band, PoolRefusal, SpawnPool, MAX_SPAWNED_PROGRAMS,
        PROGRAM_BAND_STRIDE, SPAWNED_STAGE_SLOTS, SPAWN_DOOR_EP_SLOT,
        SPAWN_DOOR_STACK_BASE, SPAWN_DOOR_STACK_PAGES, SPAWN_DOOR_TCB_SLOT,
        SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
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
        // U8: the contract serves v2 (KILL/BUDGET amendment); the
        // negotiation window is [1,2].
        assert_eq!(sc::SPAWN_VERSION, 2);
        assert_eq!(sc::SPAWN_VERSION_MIN, 1);
        assert_eq!(sc::SPAWN_VERSION_MAX, 2);
    }

    // ── pool geometry ────────────────────────────────────────────

    #[test]
    fn u5_pool_door_and_band_layout() {
        // Door objects precede the pool: EP, TCB, staged stack.
        assert_eq!(SPAWN_DOOR_EP_SLOT, 1059);
        assert_eq!(SPAWN_DOOR_TCB_SLOT, 1060);
        assert_eq!(SPAWN_DOOR_STACK_BASE, 1061);
        assert_eq!(SPAWN_DOOR_STACK_BASE + SPAWN_DOOR_STACK_PAGES, SPAWN_POOL_BASE);

        // The honest bounds: 2 programs (band-territory-bound —
        // G10 measured the CDT arena at ~24-27% used under the full
        // fabric; the tmpfs band at 1130 fences the contiguous pool),
        // 32-slot bands, 29-slot stage.
        assert_eq!(MAX_SPAWNED_PROGRAMS, 2);
        assert_eq!(PROGRAM_BAND_STRIDE, 32);
        assert_eq!(SPAWNED_STAGE_SLOTS, 29);
        assert_eq!(SPAWN_POOL_LIMIT, SPAWN_POOL_BASE + 2 * PROGRAM_BAND_STRIDE);
        // The region clears the surveyed neighbours.
        assert!(SPAWN_POOL_BASE > *AGENT_MEM_UNTYPED_SLOTS.iter().max().unwrap());
        assert!(SPAWN_POOL_LIMIT <= 1200);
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
        let p1 = t.record("registry", 500);
        let p2 = t.record("hello.elf", 1065);
        let p3 = t.record("vfs_server.elf", 240);
        assert_eq!((p1, p2, p3), (1, 2, 3));
        assert_eq!(t.len(), 3);
        assert_eq!(t.row(0).name_str(), "registry");
        assert_eq!(t.row(1).name_str(), "hello");
        assert_eq!(t.row(2).name_str(), "vfs_server");
        assert_eq!(t.row(1).band_base, 1065);
        assert_eq!(t.row(1).state, 1); // SPAWN_STATE_LIVE
        assert_eq!(t.find(2).map(|r| r.name_str()), Some("hello"));
        assert!(t.find(9).is_none());
    }

    #[test]
    fn u5_proc_name_bound_and_full_table() {
        let mut t = ProcTable::new();
        // A name past the bound truncates at 32 bytes.
        let long = "abcdefghijklmnopqrstuvwxyz0123456789.elf";
        let p = t.record(long, 0);
        assert_eq!(p, 1);
        let row = t.row(0);
        assert_eq!(row.name_str().len(), PROC_NAME_BYTES);
        // A full table records pid 0 — recording is evidence, never a
        // spawn refusal.
        let mut full = ProcTable::new();
        for i in 0..PROC_TABLE_MAX {
            assert_ne!(full.record("p", i as u64), 0);
        }
        assert_eq!(full.len(), PROC_TABLE_MAX);
        assert_eq!(full.record("overflow", 0), 0);
        assert_eq!(full.len(), PROC_TABLE_MAX);
    }

    #[test]
    fn u5_proc_row_wire_words() {
        let mut t = ProcTable::new();
        t.record("hello.elf", 1065);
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
