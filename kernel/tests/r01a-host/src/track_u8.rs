//! Track U.8 (track-u/8-proc): the `pm` lifecycle + observability
//! surface — the exit-status record, the additive v2 contract
//! amendment (KILL/BUDGET), the band-occupancy accounting.
//!
//! What the pins prove without booting:
//!
//!   * the amendment is additive under the contract's own D3-v1.1
//!     convention: every v1 op keeps its number and wire shape, the
//!     new ops continue the sequence past the reply alphabet
//!     (`0x79`/`0x7A`), and version negotiation is VB1
//!     max-of-intersection — a v1 epoch's KILL/BUDGET takes the
//!     typed `unsupported-version`, never a silent failure;
//!   * the ERR alphabet stays contiguous: the v2 codes
//!     (`not-spawned`, `already-exited`, `kill-failed`) extend the
//!     closed space to 1..=13;
//!   * exit status is the honest record and nothing more:
//!     `SYS_PROCESS_EXIT` carries no status word (the kernel's arm
//!     ignores message registers), so the proc row's `state` field —
//!     `exited` (sweep-observed, 28.7) or `killed` (door-initiated) —
//!     IS the record, and no exit code exists to fabricate (the
//!     limit is named verbatim in the contract's amendment);
//!   * KILL's refusal lattice is complete in the door source —
//!     `no-such-pid` / `already-exited` / `not-spawned` /
//!     `kill-failed` are all reachable, the TCB_DELETE is checked
//!     never tolerated, and `pool.release` serves exactly the three
//!     proven paths;
//!   * `band_index_of` maps only a band's `cnode_slot` — service,
//!     agent, and boot rows can never name a pool band (R-U-3: KILL
//!     kills spawned programs only);
//!   * the accounting is band occupancy ONLY — the contract names
//!     the missing untyped-watermark surface verbatim and no
//!     `SYS_DEBUG_*` exists anywhere (R-U-6).

#[cfg(test)]
mod tests {
    use crate::spawn_contract as sc;
    use crate::spawn_pool::{
        band_index_of, program_band, MAX_SPAWNED_PROGRAMS, PROGRAM_BAND_STRIDE,
        SPAWN_POOL_BASE, SPAWN_POOL_LIMIT,
    };

    // ── the v2 amendment is additive ───────────────────────────────

    #[test]
    fn u8_v2_ops_continue_the_sequence() {
        // v1 ops keep their numbers — contiguous from 0x70, all below
        // the reply alphabet, wire shapes unchanged.
        for (i, op) in sc::SPAWN_REQUEST_OPS_V1.iter().enumerate() {
            assert_eq!(*op, 0x70 + i as u64);
            assert!(*op < sc::SPAWN_OP_ACK);
        }
        assert_eq!(sc::SPAWN_REPLY_OPS_V1, [0x76, 0x77, 0x78]);
        // The amendment appends past DONE — the D3_OP_CLOSE
        // precedent, never a reshuffle.
        assert_eq!(sc::SPAWN_OP_KILL, 0x79);
        assert_eq!(sc::SPAWN_OP_BUDGET, 0x7A);
        assert_eq!(sc::SPAWN_REQUEST_OPS_V2, [0x79, 0x7A]);
        for op in sc::SPAWN_REQUEST_OPS_V2 {
            assert!(op > *sc::SPAWN_REPLY_OPS_V1.iter().max().unwrap());
            assert!(!sc::SPAWN_REQUEST_OPS_V1.contains(&op));
        }
    }

    #[test]
    fn u8_version_vb1_max_of_intersection() {
        // Track-U B1 (spawn-runv) raised the window to [1,3] —
        // negotiation is the assist/console rule — never a silent
        // fallback. Re-aimed at merged truth.
        assert_eq!(sc::SPAWN_VERSION, 3); // Re-aim (spawn-runv)
        assert_eq!(sc::SPAWN_VERSION_MIN, 1);
        assert_eq!(sc::SPAWN_VERSION_MAX, 3); // Re-aim (spawn-runv)
        assert_eq!(sc::spawn_negotiate_version(1, 1), Some(1));
        assert_eq!(sc::spawn_negotiate_version(2, 2), Some(2));
        assert_eq!(sc::spawn_negotiate_version(1, 2), Some(2));
        assert_eq!(sc::spawn_negotiate_version(0, 9), Some(3)); // Re-aim (spawn-runv)
        assert_eq!(sc::spawn_negotiate_version(4, 9), None); // Re-aim (spawn-runv)
    }

    #[test]
    fn u8_err_alphabet_stays_contiguous() {
        // v1's closed 1..=10 space is unchanged; the v2 codes extend
        // it 1..=16 in order (11..=13 at U8; FORBIDDEN/PROC_TABLE_FULL
        // adjoined under the U-corr2 amendment; STALE_BINDING adjoins
        // under a-i1-corr — the alphabet is still closed and
        // contiguous, never renumbered).
        assert_eq!(sc::SPAWN_ERR_CODES_V1.len(), 10);
        for (i, code) in sc::SPAWN_ERR_CODES_V1.iter().enumerate() {
            assert_eq!(*code, i as u64 + 1);
        }
        assert_eq!(
            sc::SPAWN_ERR_CODES_V2,
            [
                sc::SPAWN_ERR_NOT_SPAWNED,
                sc::SPAWN_ERR_ALREADY_EXITED,
                sc::SPAWN_ERR_KILL_FAILED,
                sc::SPAWN_ERR_FORBIDDEN,
                sc::SPAWN_ERR_PROC_TABLE_FULL,
                sc::SPAWN_ERR_STALE_BINDING,
            ]
        );
        for (i, code) in sc::SPAWN_ERR_CODES_V2.iter().enumerate() {
            assert_eq!(*code, 11 + i as u64);
        }
    }

    #[test]
    fn u8_states_and_budget_row_shape() {
        // `killed` joins `live`/`exited`; the state word is the whole
        // exit-status record.
        assert_eq!(sc::SPAWN_STATE_LIVE, 1);
        assert_eq!(sc::SPAWN_STATE_EXITED, 2);
        assert_eq!(sc::SPAWN_STATE_KILLED, 3);
        // The BUDGET pull reuses the 6-word row discipline.
        assert_eq!(sc::SPAWN_BUDGET_ROW_WORDS, 6);
    }

    // ── exit status is the honest record ───────────────────────────

    /// Re-aim (exit-status-1): ADR-0013 amended `SYS_PROCESS_EXIT` —
    /// RDI now carries the caller's low-32 exit code and the kernel
    /// stamps the class (`EXIT_CLASS_* << 32`). The pin's old claim
    /// ("no status word on the wire") was TRUE pre-amendment and is
    /// now the amendment's whole point; the check is re-aimed to the
    /// new wire truth, equal-or-stronger: the call site masks the
    /// code to 32 bits and the kernel-only classes stay unforgeable.
    #[test]
    fn u8_no_fabricated_exit_code() {
        let lib = include_str!("../../../../libveridian/src/syscalls.rs");
        // `exit(code)` narrows the arg to the low 32 bits before the
        // door — the class bits cannot ride in from userland.
        assert!(lib.contains("SYS_PROCESS_EXIT, code as u32 as u64"));
        assert!(lib.contains("pub fn exit(code: i32) -> !"));
        // `process_exit()` stays the zero-code caller it always was.
        assert!(lib.contains("exit(0)"));
        // The proc surface publishes `state | code<<32`, never a
        // userland-writable class field.
        let contract = include_str!("../../../../shared/src/spawn_contract.rs");
        assert!(contract.contains("SPAWN_STATE_FAULTED"));
        assert!(contract.contains("exit_code<<32"));
        let proc_table = include_str!("../../../../pm/src/proc_table.rs"); // Re-aim (pm-domain): init->pm move
        assert!(proc_table.contains("row.exit_status << 32"));
    }

    // ── KILL's refusal lattice ─────────────────────────────────────

    #[test]
    fn u8_kill_refusal_lattice_is_wired() {
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        // Every typed refusal is reachable from op_kill.
        assert!(door.contains("SPAWN_ERR_NOT_SPAWNED"));
        assert!(door.contains("SPAWN_ERR_ALREADY_EXITED"));
        assert!(door.contains("SPAWN_ERR_KILL_FAILED"));
        assert!(door.contains("SPAWN_ERR_NO_SUCH_PID"));
        // The kill path's TCB_DELETE is checked (a refusal means the
        // domain still runs), and the row flips `killed`, not
        // `exited`.
        assert!(door.contains("if tcb_delete(band.tcb_slot) == u64::MAX"));
        assert!(door.contains("mark_killed"));
        // `release` still serves exactly the proven paths — rollback,
        // dead-band reap, KILL's live teardown, and m-U2-6's
        // proc-table-full rollback (record==0 tears the band down).
        assert_eq!(door.matches("pool.release(").count(), 4);
        // The v2 ops are epoch-gated: `unsupported-version` on a v1
        // HELLO — typed, never silent.
        assert!(door.contains("epoch_ver < 2"));
    }

    #[test]
    fn u8_band_index_of_maps_cnode_slots_only() {
        for i in 0..MAX_SPAWNED_PROGRAMS as u64 {
            let band = program_band(i);
            assert_eq!(band_index_of(band.cnode_slot), Some(i as usize));
            // Only the cnode slot maps — tcb/anchor/stage slots don't.
            assert_eq!(band_index_of(band.tcb_slot), None);
            assert_eq!(band_index_of(band.anchor_base), None);
            assert_eq!(band_index_of(band.stage_span.base), None);
        }
        // Foreign anchors — a service row's boot span, an agent band,
        // the registry's recorded anchor — never name a pool band.
        assert_eq!(band_index_of(0), None);
        assert_eq!(band_index_of(240), None);
        assert_eq!(band_index_of(500), None);
        assert_eq!(band_index_of(SPAWN_POOL_BASE - 1), None);
        assert_eq!(band_index_of(SPAWN_POOL_LIMIT), None);
        // In-region but off-stride is not a band.
        assert_eq!(band_index_of(SPAWN_POOL_BASE + PROGRAM_BAND_STRIDE - 1), None);
    }

    // ── the accounting is band occupancy only ──────────────────────

    #[test]
    fn u8_watermark_limit_is_documented_not_figured() {
        // Honest-absence pin: the kernel's untyped watermark exists
        // (a monotone retype counter) but no init-readable surface
        // publishes it — the contract names that limit verbatim
        // rather than surfacing a figure.
        let contract = include_str!("../../../../shared/src/spawn_contract.rs");
        assert!(contract.contains("init-readable surface"));
        assert!(contract.contains("watermark"));
        let untyped = include_str!("../../../src/cap/untyped.rs");
        assert!(untyped.contains("watermark"));
        // And R-U-6 stands: no SYS_DEBUG_* door anywhere on the
        // landed surface.
        for src in [
            include_str!("../../../../pm/src/spawn_door.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../pm/src/proc_table.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../pm/src/spawn_pool.rs"), /* Re-aim (pm-domain): init->pm move */
            include_str!("../../../../shell/src/main.rs"),
            include_str!("../../../../shared/src/spawn_contract.rs"),
            include_str!("../../../../shared/src/syscall_abi.rs"),
        ] {
            assert!(!src.contains("SYS_DEBUG"));
        }
    }

    // ── sweep entry points ─────────────────────────────────────────

    #[test]
    fn u8_status_sweeps_like_run() {
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        // The sweep rides RUN, STATUS, and KILL — a served `live` is
        // fresh, never the optimistic window. LIST stays read-only.
        assert!(door.matches("reap_dead_bands(pool)").count()
            + door.matches("reap_dead_bands(&mut pool)").count()
            >= 3);
        // The shared reap body exists once — sweep and KILL's
        // dead-band path share the teardown.
        assert!(door.contains("fn reap_dead_band"));
        assert!(door.contains("fn revoke_band"));
    }

    #[test]
    fn u8_shell_surface_is_minimal() {
        // The shell exposes `kill`/`status` and the budget footer —
        // the pm client surface, nothing more (U6 owns the rest of
        // this file's surface).
        let shell = include_str!("../../../../shell/src/main.rs");
        assert!(shell.contains("\"kill\" => cmd_kill(con, arg)"));
        assert!(shell.contains("\"status\" => cmd_status(con, arg)"));
        assert!(shell.contains("SPAWN_OP_BUDGET"));
        assert!(shell.contains("killed pid="));
        // `pid=N` and `killed pid=N` ride ONE con_write each — the
        // scripted session's grep survives the SCHED interleave.
        assert!(shell.contains("build_dec_tail"));
    }
}
