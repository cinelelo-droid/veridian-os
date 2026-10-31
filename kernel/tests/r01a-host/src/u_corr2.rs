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
//!   * M-U2-3: the caller-class gate is structural, never a name —
//!     RUN records the spawned thread's tid on its pool band and the
//!     door types RUN/KILL/BUDGET from a live band's tid `forbidden`
//!     (a cap-carried badge was dropped: transfer needs GRANT and
//!     GRANT is re-mintable — a cap badge is always forgeable);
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
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        // Re-aim (corr-probe-death-siblings): the probe is retired —
        // a self-retyped R|W|G scratch TCB can never carry REVOKE, so
        // the kernel's cross-root gate made every foreign tid read
        // dead on AUTHORITY and the reclaim reaped live epochs. The
        // HELLO collision is now a plain bound/busy gate; a dead
        // holder's parked epoch leaks (tids never reuse → the stale
        // map entry is inert).
        assert!(!door.contains("retype_tcb(SPAWN_DOOR_PROBE_TCB_SLOT)"));
        assert!(!door.contains("tcb_bind_thread(SPAWN_DOOR_PROBE_TCB_SLOT, bound_tid)"));
        assert!(!door.contains("pm epoch reclaimed dead-tid"));
        assert!(door.contains("corr/probe-death-siblings"));
        assert!(door.contains("bound_tid != 0 && bound_tid != sender"));
        // The probe is never a SYS_DEBUG_* door (R-U-6 stands).
        assert!(!door.contains("SYS_DEBUG"));
    }

    // ── M-U2-3: caller-class gate — tid class, never a name ────────

    #[test]
    fn ucorr2_pm_caller_class_gate() {
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
        let pool = include_str!("../../../../pm/src/spawn_pool.rs"); // Re-aim (pm-domain): init->pm move
        // RUN records the spawned tid on the band (SYS_TCB_CREATE's
        // return reaches the door through the out-param), every
        // release clears it, and RUN/KILL/BUDGET from a live band's
        // tid take the typed `forbidden` — the guarded arm sits
        // ahead of the unguarded dispatch.
        // Re-aim (spawn-runv): RUNV's `args` rides the 4th param;
        // the call now sits inside `spawn_named`.
        assert!(door.contains("spawn_driver_domain(program, &spec, &mut spawn_tid, args)"));
        assert!(door.contains("pool.record_tid(index, spawn_tid)"));
        assert!(door.contains("sc::SPAWN_OP_RUN | sc::SPAWN_OP_KILL | sc::SPAWN_OP_BUDGET"));
        assert!(door.contains("pool.tid_is_spawned(sender)"));
        assert!(door.contains("sc::SPAWN_ERR_FORBIDDEN"));
        assert_eq!(sc::SPAWN_ERR_FORBIDDEN, 14);
        // The pool's class map: tid recorded, cleared on release,
        // zero-tid never collides.
        assert!(pool.contains("tids: [u64; MAX_SPAWNED_PROGRAMS]"));
        assert!(pool.contains("record_tid"));
        assert!(pool.contains("tid_is_spawned"));
        // The alphabet stayed closed: v2's appended band is
        // contiguous 11..=16 — FORBIDDEN/PROC_TABLE_FULL adjoined at
        // U-corr2; STALE_BINDING adjoins under a-i1-corr.
        assert_eq!(sc::SPAWN_ERR_CODES_V2.len(), 6);
        for (i, code) in sc::SPAWN_ERR_CODES_V2.iter().enumerate() {
            assert_eq!(*code, i as u64 + 11, "v2 err code {i} not contiguous");
        }
        // Epoch-lifecycle + read/pull ops are NOT in the gate arm —
        // the lease stays open to the spawned-program class.
        assert!(!door.contains("SPAWN_OP_HELLO if pool.tid_is_spawned"));
        assert!(!door.contains("SPAWN_OP_CLOSE if pool.tid_is_spawned"));
        assert!(!door.contains("SPAWN_OP_LIST if pool.tid_is_spawned"));
        assert!(!door.contains("SPAWN_OP_STATUS if pool.tid_is_spawned"));
        assert!(!door.contains("SPAWN_OP_NEXT if pool.tid_is_spawned"));
        // The gate is the tid class — the door never reads a badge
        // or a name to reach it.
        assert!(!door.contains("out.badge != 0"));
        assert!(!door.contains("pmprobe"));
    }

    #[test]
    fn ucorr2_spawn_tid_recorded_from_create() {
        let loader = include_str!("../../../../init/src/loader.rs");
        // SYS_TCB_CREATE's return (the thread's kernel tid) is the
        // class mark's only source — captured at create, carried
        // out through `spawn_tid`.
        assert!(loader.contains("spawn_tid: &mut u64"));
        assert!(loader.contains("let domain_tid = tcb_create(spec.tcb_slot, DDENV_MAP_VADDR)"));
        assert!(loader.contains("*spawn_tid = domain_tid;"));
    }


    // ── M-U2-2: both providers sweep sessions-full ──────────────────

    #[test]
    fn ucorr2_d3_providers_dead_session_sweep() {
        let vfs = include_str!("../../../../vfs_server/src/main.rs");
        let tmpfs = include_str!("../../../../tmpfs/src/main.rs");
        // Re-aim (corr-vfs-reap): F-AVS-1 retired vfs's sweep — the
        // R|W|G scratch's bind fails every foreign tid on AUTHORITY,
        // never on death, and no confirmed-dead oracle exists on the
        // wire, so the pin asserts the repaired shape: no bind
        // oracle, CLOSE the only release path, sessions-full honest.
        for needle in [
            "sess.release(idx)",
            "sessions-full",
            "err_marker(w0, \"sessions-full\")",
        ] {
            assert!(vfs.contains(needle), "vfs lost `{needle}`");
        }
        for banned in ["tcb_bind_thread", "DOMAIN_SERVICE_PROBE_TCB_SLOT"] {
            assert!(!vfs.contains(banned), "vfs's probe-is-death oracle returned: {banned}");
        }
        assert!(!vfs.contains("SYS_DEBUG"), "vfs");
        let src = tmpfs;
        {
            let name = "tmpfs";
            // Re-aim (corr-probe-death-siblings): the probe arming
            // and the admission sweep are retired — the R|W|G scratch
            // probe read AUTHORITY, not death, so the sweep reaped
            // live sessions. CLOSE remains the only release; a full
            // table of live-or-parked sessions refuses with the
            // sessions-full marker (the leak is safer than reaping
            // the living).
            for banned in [
                "DOMAIN_SERVICE_PROBE_TCB_SLOT",
                "CSPACE_BOOTSTRAP_UNTYPED_SLOT",
                "CAP_TYPE_TCB",
                "tcb_bind_thread",
                "d3 session reaped",
            ] {
                assert!(!src.contains(banned), "{name}'s retired probe sweep returned: {banned}");
            }
            assert!(src.contains("sess.release(idx)"), "{name}");
            assert!(src.contains("corr/probe-death-siblings"), "{name}");
            assert!(!src.contains("SYS_DEBUG"), "{name}");
            // Still-full still refuses — with no confirmed-dead
            // oracle on the wire, a live-full table is the honest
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
        let door = include_str!("../../../../pm/src/spawn_door.rs"); // Re-aim (pm-domain): init->pm move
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
        // Re-aim (corr-probe-death-siblings): the M-U2-1 reclaim and
        // the M-U2-2 sweep are RETIRED on both contracts — the
        // journal marker is gone and the retired sections carry the
        // refuse-to-reap ruling.
        assert!(!spawn.contains("pm epoch reclaimed dead-tid"));
        assert!(spawn.contains("M-U2-1"));
        // M-U2-3: badge mechanism named, never a name check.
        assert!(spawn.contains("caller-class gate"));
        assert!(spawn.contains("forbidden"));
        // m-U2-6 rollback named.
        assert!(spawn.contains("proc-table"));
        // M-U2-2 — retired: the parked-vs-dead ruling stands, and
        // with no confirmed-dead oracle on the wire the provider
        // refuses to reap rather than reap the living.
        assert!(d3.contains("M-U2-2"));
        assert!(!d3.contains("d3 session reaped"));
        assert!(d3.contains("parked-but-alive"));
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
