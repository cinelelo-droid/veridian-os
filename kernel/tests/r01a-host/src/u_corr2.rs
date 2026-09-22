//! Track U-corr2 (track-u/corr2): the death-blind-doors corrective —
//! pins for the U-rev-2 majors (M-U2-1/2/3) and the fix-in-lane
//! minors (m-U2-3, m-U2-4, m-U2-6).
//!
//! What the pins prove without booting:
//!
//!   * the liveness probe is the same mechanism on every surface it
//!     guards — a scratch retyped TCB per door (`SYS_TCB_BIND_THREAD`
//!     fails iff the tid→thread table has no entry): the pm door's
//!     `SPAWN_DOOR_PROBE_TCB_SLOT` and both providers'
//!     `DOMAIN_SERVICE_PROBE_TCB_SLOT`, each a surveyed-free slot;
//!   * M-U2-1: the HELLO-vs-bound_tid collision probes before it
//!     refuses — proven-dead frees the epoch, journals
//!     `pm epoch reclaimed dead-tid`, admits the caller;
//!   * M-U2-2: sessions-full admission sweeps before it refuses —
//!     `bound_tid` per slot, proven-dead released exactly as its own
//!     CLOSE would, journaled `d3 session reaped` on BOTH providers;
//!   * M-U2-3: the caller-class gate is a badge, never a name — the
//!     registry mints a WRITE-only copy carrying the caller's own
//!     class badge (mint needs GRANT: the badge cannot be reminted
//!     away), and the pm door types RUN/KILL/BUDGET from a badged
//!     caller `forbidden`;
//!   * m-U2-6: `record`-returns-0 rolls the spawn back and types
//!     `proc-table-full` — never a pid-less unkillable domain;
//!   * m-U2-3/m-U2-4: tmpfs CLOSE replies `D3_OP_ACK` (the vfs m-U-7
//!     parity fix), and its deposit revoke is loop-top, not HELLO-arm;
//!   * the contract text itself carries the rulings — the reclaim
//!     journal verbatim, the dead-vs-parked distinction verbatim.

#[cfg(test)]
mod tests {
    use crate::d3_contract as dc;
    use crate::slot_layout as sl;
    use crate::spawn_contract as sc;
    use crate::spawn_pool as pg;

    // ── probe slots: declared, distinct, surveyed ───────────────────

    #[test]
    fn ucorr2_probe_slots_declared_and_distinct() {
        assert_eq!(pg::SPAWN_DOOR_PROBE_TCB_SLOT, 944);
        assert_eq!(sl::DOMAIN_SERVICE_PROBE_TCB_SLOT, 103);
        // The door's probe sits inside the shell's U8-freed staging
        // window and never inside the spawned-program pool bands.
        assert!(pg::SPAWN_DOOR_PROBE_TCB_SLOT < pg::SPAWN_POOL_BASE);
        // The provider probe clears the minted service band
        // (96..=102) and never collides with it.
        assert!(sl::DOMAIN_SERVICE_PROBE_TCB_SLOT > sl::DOMAIN_SERVICE_IRQ_NOTIF_SLOT);
        assert!(sl::DOMAIN_SERVICE_PROBE_TCB_SLOT < 4096);
    }

    // ── M-U2-1: pm dead-epoch reclaim ───────────────────────────────

    #[test]
    fn ucorr2_pm_epoch_dead_tid_reclaim() {
        let door = include_str!("../../../../init/src/spawn_door.rs");
        // The probe is armed once (scratch retype), the HELLO
        // collision probes `bound_tid` before reporting busy, a
        // proven-dead holder frees the epoch and is journaled with
        // the contract's own verbatim marker.
        assert!(door.contains("SPAWN_DOOR_PROBE_TCB_SLOT"));
        assert!(door.contains("retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)"));
        assert!(door.contains("tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT, bound_tid)"));
        assert!(door.contains("pm epoch reclaimed dead-tid"));
        assert!(door.contains("bound_tid = 0;"));
        // The probe is never a SYS_DEBUG_* door (R-U-6 stands).
        assert!(!door.contains("SYS_DEBUG"));
    }

    // ── M-U2-3: caller-class gate + registry badge propagation ��─────

    #[test]
    fn ucorr2_pm_caller_class_gate() {
        let door = include_str!("../../../../init/src/spawn_door.rs");
        // RUN/KILL/BUDGET from a badged (spawned-program-class)
        // caller take the typed `forbidden` — the guarded arm sits
        // ahead of the unguarded dispatch.
        assert!(door.contains("sc::SPAWN_OP_RUN | sc::SPAWN_OP_KILL | sc::SPAWN_OP_BUDGET"));
        assert!(door.contains("out.badge != 0"));
        assert!(door.contains("sc::SPAWN_ERR_FORBIDDEN"));
        assert_eq!(sc::SPAWN_ERR_FORBIDDEN, 14);
        // The alphabet stayed closed: v2's appended band is
        // contiguous 11..=15 — FORBIDDEN/PROC_TABLE_FULL adjoin.
        assert_eq!(sc::SPAWN_ERR_CODES_V2.len(), 5);
        for (i, code) in sc::SPAWN_ERR_CODES_V2.iter().enumerate() {
            assert_eq!(*code, i as u64 + 11, "v2 err code {i} not contiguous");
        }
        // Epoch-lifecycle + read/pull ops are NOT in the gate arm —
        // the lease stays open to the badged class.
        assert!(!door.contains("SPAWN_OP_HELLO if out.badge"));
        assert!(!door.contains("SPAWN_OP_CLOSE if out.badge"));
        assert!(!door.contains("SPAWN_OP_LIST if out.badge"));
        assert!(!door.contains("SPAWN_OP_STATUS if out.badge"));
        assert!(!door.contains("SPAWN_OP_NEXT if out.badge"));
    }

    #[test]
    fn ucorr2_registry_badge_propagation() {
        let reg = include_str!("../../../../registry/src/main.rs");
        // The lookup deposits a class-badged WRITE-only mint for a
        // badged caller — the stored cap unchanged for badge-0.
        assert!(reg.contains("lookup_cptr"));
        assert!(reg.contains("caller_badge"));
        assert!(reg.contains("cnode_mint"));
        assert!(reg.contains("CapRights::WRITE"));
        assert!(reg.contains("BADGED_MINT_BASE"));
        // Never a name check — the mechanism is the badge.
        assert!(!reg.contains("pmprobe"));
        // REGISTER still refuses badged callers (M-U-2a stands).
        assert!(reg.contains("out.badge != 0"));
    }

    // ── M-U2-2: both providers sweep sessions-full ──────────────────

    #[test]
    fn ucorr2_d3_providers_dead_session_sweep() {
        let vfs = include_str!("../../../../vfs_server/src/main.rs");
        let tmpfs = include_str!("../../../../tmpfs/src/main.rs");
        for (name, src) in [("vfs", vfs), ("tmpfs", tmpfs)] {
            // Probe armed once off the bootstrap Untyped; admission
            // sweeps `bound_tid`s through SYS_TCB_BIND_THREAD; a
            // proven-dead session releases like its own CLOSE
            // (slot + owned fds + stage) and journals the contract's
            // verbatim marker.
            assert!(src.contains("DOMAIN_SERVICE_PROBE_TCB_SLOT"), "{name}");
            assert!(src.contains("CSPACE_BOOTSTRAP_UNTYPED_SLOT"), "{name}");
            assert!(src.contains("CAP_TYPE_TCB"), "{name}");
            assert!(src.contains("sess.bound_tid(idx)"), "{name}");
            assert!(src.contains("tcb_bind_thread"), "{name}");
            assert!(src.contains("sess.release(idx)"), "{name}");
            assert!(src.contains("d3 session reaped"), "{name}");
            assert!(!src.contains("SYS_DEBUG"), "{name}");
            // Still-full still refuses — the sweep only frees
            // PROVEN-dead slots; a live-full table is the honest
            // sessions-full marker.
            assert!(src.contains("sessions-full"), "{name}");
        }
        // The sweep's read surface is shared contract code.
        let sess = include_str!("../../../../shared/src/d3_session.rs");
        assert!(sess.contains("pub fn bound_tid"));
        assert_eq!(dc::D3_VFS_MAX_SESSIONS, 4);
    }

    // ── m-U2-3/m-U2-4/m-U2-6: fix-in-lane minors ────────────────────

    #[test]
    fn ucorr2_tmpfs_close_ack_and_deposit_hygiene() {
        let tmpfs = include_str!("../../../../tmpfs/src/main.rs");
        // m-U2-3: fd-CLOSE replies a proper ACK-class word like vfs —
        // the literal `0` tail is gone.
        let close_arm = tmpfs
            .split("D3_VFS_CLOSE =>")
            .nth(1)
            .expect("tmpfs D3_VFS_CLOSE arm");
        let tail = close_arm.split("sess.drop_fd(idx, fdv + 1);").nth(1).expect("drop_fd tail");
        assert!(tail.contains("D3_OP_ACK"), "tmpfs CLOSE must reply D3_OP_ACK");
        // m-U2-4: the deposit revoke is loop-top ahead of dispatch —
        // it appears before the `match w0`, not inside an arm.
        let loop_top = tmpfs.split("let tid = out[0];").next().expect("loop top");
        assert!(loop_top.contains("cnode_revoke(out[13])"), "revoke must be loop-top");
        // The old HELLO-arm-local revoke comment is gone.
        assert!(!tmpfs.contains("A HELLO is a message, not a cap deposit"));
    }

    #[test]
    fn ucorr2_proc_table_full_refusal() {
        let door = include_str!("../../../../init/src/spawn_door.rs");
        // m-U2-6: record()==0 tears the band down and types the
        // refusal — no pid-less unkillable domain is left running.
        assert!(door.contains("proc_table::record"));
        assert!(door.contains("pid == 0"));
        assert!(door.contains("sc::SPAWN_ERR_PROC_TABLE_FULL"));
        assert!(door.contains("run rolled back: proc-table full"));
        assert_eq!(sc::SPAWN_ERR_PROC_TABLE_FULL, 15);
    }

    // ── contract text: the rulings on the wire document ─────────────

    #[test]
    fn ucorr2_contract_amendments_carry_rulings() {
        let spawn = include_str!("../../../../shared/src/spawn_contract.rs");
        let d3 = include_str!("../../../../shared/src/d3_contract.rs");
        // M-U2-1 reclaim + journal verbatim.
        assert!(spawn.contains("pm epoch reclaimed dead-tid"));
        // M-U2-3: badge mechanism named, never a name check.
        assert!(spawn.contains("caller-class gate"));
        assert!(spawn.contains("forbidden"));
        // m-U2-6 rollback named.
        assert!(spawn.contains("proc-table"));
        // M-U2-2 sweep + journal + the dead-vs-parked ruling verbatim.
        assert!(d3.contains("session-liveness sweep"));
        assert!(d3.contains("d3 session reaped"));
        assert!(d3.contains("a session slot is"));
        assert!(d3.contains("reclaimed only when its owning tid"));
        assert!(d3.contains("proven dead by the liveness"));
        assert!(d3.contains("parked-but-alive"));
        assert!(d3.contains("legitimate lease"));
        assert!(d3.contains("parking"));
        assert!(d3.contains("is not death"));
    }

    // ── evidence programs exist on the spawned-program stack ────────

    #[test]
    fn ucorr2_evidence_programs_workspace_members() {
        let ws = include_str!("../../../../Cargo.toml").replace([' ', '\t', '\n'], "");
        for dir in ["user/fsbind", "user/fsprobe", "user/pmprobe"] {
            assert!(
                ws.contains(&format!("\"{dir}\"")),
                "workspace member {dir} missing"
            );
        }
        // fsbind exits unclosed (the dead-lease shape); fsprobe is the
        // post-sweep readout; pmprobe is the badged gate caller.
        let fsbind = include_str!("../../../../user/fsbind/src/main.rs");
        assert!(fsbind.contains("process_exit"));
        assert!(fsbind.contains("D3_VFS_HELLO"));
        assert!(!fsbind.contains("[D3_OP_CLOSE"), "fsbind must NOT close");
        let pmprobe = include_str!("../../../../user/pmprobe/src/main.rs");
        assert!(pmprobe.contains("SPAWN_OP_RUN"));
        assert!(pmprobe.contains("SPAWN_OP_KILL"));
        assert!(pmprobe.contains("SPAWN_OP_BUDGET"));
        assert!(pmprobe.contains("process_exit"));
        assert!(!pmprobe.contains("[sc::SPAWN_OP_CLOSE"), "pmprobe must NOT close");
    }
}
