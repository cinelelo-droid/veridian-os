//! Lane `pm-failure-domain` — closes the residual PM-DOMAIN.md names:
//! pm's entry thread IS the spawn door, so a panic in pm wedged the
//! entire spawn surface with no reaper. The fix is Option A bounded
//! (docs/tracku/PM-FAILURE-DOMAIN.md): init's idle thread becomes the
//! pm watch — `tcb_exit_status` on the spawn-time pm TCB cap
//! (ADR-0013's pop-on-read record, init's to consume) once per yield;
//! on a terminal word the watch reports loudly, `tcb_delete`s the
//! parked thread (a Faulted park stays bound — the delete is what
//! makes pm's tid provably dead to the registry's janitor probe), and
//! fires a deadline-armed `OP_NOTIFY_EXIT` so the `pm` lease
//! tombstones: subsequent LOOKUPs fail clean instead of minting caps
//! onto a dead endpoint. There is deliberately NO respawn — the
//! door's live census died with pm's address space, and revoking pm's
//! root to rebuild it would cascade-kill every door-spawned program.
//!
//! What the pins prove without booting:
//!
//!   * the watch exists and is init's terminal loop — `watch_pm()`
//!     replaces `_start`'s bare idle spin, strictly post-READY;
//!   * detection is the kernel-stamped record, not a guess: the poll
//!     names `PM_TCB_SLOT` (1060) through a real syscall wrapper, and
//!     the panic→`hlt`→#GP→`park_faulted`→`FAULTED` chain is intact
//!     end-to-end (pm's handler, userland_rt's halt, the kernel's
//!     fault arm);
//!   * the death is *proven* before it is *reported*: `tcb_delete`
//!     precedes `notify_pm_exit`, and the registry's own re-prove +
//!     `LEASE_OWNER_LIVE` refusal gate is still the tombstone's guard;
//!   * the watch is honest about its bounds: fire-once latch, inert
//!     when pm never spawned (`PM_TID == 0`), no respawn leg, no
//!     revoke of pm's root (the fleet survives pm);
//!   * the `| pm-failure-domain |` ledger row is the last `| `-row
//!     and the sidecar carries the convention fields.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_MAIN: &str = "init/src/main.rs";
    const INIT_DELEG: &str = "init/src/pm_delegation.rs";
    const INIT_RUNTIME: &str = "init/src/runtime.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const REGISTRY: &str = "registry/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-failure-domain.cmd.txt";
    const DESIGN_DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// init's `_start` tail: the bare yield spin is gone — the watch
    /// is the terminal loop, entered strictly after the bootcheck
    /// ready sentinel so the boot ordering (spawn → provision →
    /// sentinel → gauntlet) is unchanged.
    #[test]
    fn watch_is_inits_terminal_loop() {
        let main = read_anchor(INIT_MAIN);
        let ready = main
            .find("signal_bootcheck_ready();")
            .expect("ready sentinel call gone");
        let watch = main
            .find("pm_delegation::watch_pm();")
            .expect("watch_pm call missing from init's tail");
        assert!(
            ready < watch,
            "the watch must be entered after signal_bootcheck_ready"
        );
        // The watch call closes `_start`'s provision arm — the only
        // surviving `loop { yield_now(); }` is the unreachable
        // `unknown role` else arm below it.
        let flat_main = flat(&main);
        assert!(
            flat_main.contains("pm_delegation::watch_pm();}else{"),
            "watch_pm is not _start's terminal statement"
        );
        let deleg = read_anchor(INIT_DELEG);
        assert!(
            deleg.contains("pub(crate) fn watch_pm() -> !"),
            "watch_pm must be init's never-returning terminal loop"
        );
    }

    /// Detection is the ADR-0013 kernel record on the pm TCB cap —
    /// the spawn-time resident at init-root slot 1060 — polled once
    /// per yield through a real syscall wrapper. Not a flag pm sets
    /// (pm cannot report its own death) and not a door probe (a
    /// wedged door cannot answer).
    #[test]
    fn watch_detects_via_kernel_exit_status() {
        let rt = flat(&read_anchor(INIT_RUNTIME));
        for needle in [
            "fntcb_exit_status(tcb_cptr:u64)->u64",
            "SYS_TCB_EXIT_STATUS",
        ] {
            assert!(rt.contains(needle), "init runtime lost `{needle}`");
        }
        let deleg = flat(&read_anchor(INIT_DELEG));
        for needle in [
            "PM_TCB_SLOT:u64=1060",
            "tcb_exit_status(PM_TCB_SLOT)",
            "word!=u64::MAX",
            "PM_TID", // the spawn-recorded entry tid
        ] {
            assert!(deleg.contains(needle), "pm_delegation lost `{needle}`");
        }
        // The tid is recorded at spawn — before the pack build, so a
        // pm that dies mid-provision still reports.
        let deleg_raw = read_anchor(INIT_DELEG);
        let spawn_ok = deleg_raw
            .find("if !spawn_driver_domain(pm_data, &PM_DOMAIN_SPEC, &mut pm_tid, None, None)")
            .expect("pm spawn leg gone");
        let tid_rec = deleg_raw[spawn_ok..]
            .find("PM_TID) = pm_tid")
            .expect("pm_tid is never recorded");
        let pack = deleg_raw[spawn_ok..]
            .find("build_delegation_pack(archive)")
            .expect("pack build gone");
        assert!(
            tid_rec < pack,
            "PM_TID must be recorded before the pack build runs"
        );
    }

    /// The panic→fault→record chain is intact end-to-end: pm's panic
    /// handler halts, `halt()` is the ring-3 `hlt` loop (IOPL=0 →
    /// #GP), and the kernel's user-fault arm parks on Faulted with a
    /// stamped `EXIT_CLASS_FAULTED` record the watch reads.
    #[test]
    fn panic_to_faulted_chain_intact() {
        let pm = flat(&read_anchor(PM_MAIN));
        for needle in ["\"[PM]PANIC\\n\"", "halt()"] {
            assert!(pm.contains(needle), "pm panic path lost `{needle}`");
        }
        let urt = read_anchor(URT);
        let halt = urt
            .find("pub fn halt() -> !")
            .expect("userland_rt::halt gone");
        assert!(
            urt[halt..halt + 400].contains("hlt"),
            "halt() no longer raises the ring-3 #GP the watch relies on"
        );
        let ints = flat(&read_anchor(INTERRUPTS));
        for needle in [
            "fnpark_faulted(",
            "EXIT_CLASS_FAULTED<<32",
            "record_exit_status(",
        ] {
            assert!(ints.contains(needle), "kernel fault arm lost `{needle}`");
        }
    }

    /// Prove before report: the watch deletes pm's parked thread
    /// BEFORE notifying — a Faulted park stays bound and probes LIVE
    /// to the registry's janitor arm, so without the delete the lease
    /// would stand (`LEASE_OWNER_LIVE`) and `pm` would keep minting
    /// wedging caps. The registry's re-prove gate is pinned too.
    #[test]
    fn delete_before_notify_and_registry_reproves() {
        let deleg = read_anchor(INIT_DELEG);
        let delete = deleg
            .find("tcb_delete(PM_TCB_SLOT)")
            .expect("watch never deletes pm's thread");
        let notify = deleg
            .rfind("notify_pm_exit(tid)")
            .expect("watch never reports pm's death");
        assert!(
            delete < notify,
            "tcb_delete must precede OP_NOTIFY_EXIT — the janitor probe reads a parked thread as live"
        );
        let flat_deleg = flat(&deleg);
        for needle in [
            "OP_NOTIFY_EXIT",
            "CPTR_REGISTRY_ENDPOINT",
            "WATCH_NOTIFY_DEADLINE_US:u64=400_000",
            "\"[init]PMLOSTclass=\"",
        ] {
            assert!(flat_deleg.contains(needle), "watch notify lost `{needle}`");
        }
        let reg = flat(&read_anchor(REGISTRY));
        for needle in [
            "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT",
            "status=7", // LEASE_OWNER_LIVE
            "registry.tombstone(i)",
        ] {
            assert!(
                reg.contains(needle),
                "registry janitor re-prove lost `{needle}`"
            );
        }
    }

    /// The watch's honest bounds: fire-once (`PM_LOST` latch), inert
    /// while pm is unspawned (`PM_TID == 0` gate), and NO respawn —
    /// `spawn_pm` has exactly one call site, the watch never re-types
    /// or re-spawns, and pm's root CNode is never revoked (a root
    /// revoke would cascade-kill every door-spawned band — the fleet
    /// survives pm by design).
    #[test]
    fn watch_never_respawns_and_never_kills_the_fleet() {
        let deleg = read_anchor(INIT_DELEG);
        let flat_deleg = flat(&deleg);
        for needle in ["PM_LOST:bool=false", "PM_LOST)=true"] {
            assert!(
                flat_deleg.contains(needle),
                "fire-once latch lost `{needle}`"
            );
        }
        assert!(
            flat_deleg.contains("tid!=0&&!lost"),
            "the watch must idle while pm is unspawned or already handled"
        );
        let watch_body = &deleg[deleg.find("fn watch_pm(").expect("watch_pm gone")..];
        assert!(
            !watch_body.contains("spawn_pm"),
            "the watch must not respawn pm — its live census died with it"
        );
        for banned in ["cnode_revoke(PM_CNODE_SLOT)", "cnode_delete(PM_CNODE_SLOT)"] {
            assert!(
                !deleg.contains(banned),
                "`{banned}` would cascade-kill every door-spawned program"
            );
        }
        let main = read_anchor(INIT_MAIN);
        assert_eq!(
            main.matches("spawn_pm(&archive)").count(),
            1,
            "pm spawn gained a second call site"
        );
    }

    /// A parked-but-live pm (the entry-arm `park()`s) records nothing
    /// and needs nothing — it never minted the door, so `pm` never
    /// registered and lookups already refuse clean. The watch only
    /// fires on a kernel-stamped terminal record.
    #[test]
    fn parked_pm_is_not_a_death() {
        let pm = read_anchor(PM_MAIN);
        assert!(
            pm.contains("park();") && pm.contains("pack::mount();"),
            "pm's park arms changed — re-check the parked-live bound"
        );
        let deleg = read_anchor(INIT_DELEG);
        let poll = deleg
            .find("tcb_exit_status(PM_TCB_SLOT)")
            .expect("status poll gone");
        let fire = deleg
            .find("if word != u64::MAX")
            .expect("the terminal-record gate is gone");
        assert!(
            poll < fire,
            "the watch must act only on Some(record), never on live threads"
        );
    }

    /// The `| pm-failure-domain |` row is the LAST `| `-row of the
    /// U-ledger (or an admitted successor sits below it), the sidecar
    /// carries the convention fields, and the design doc landed.
    #[test]
    fn ledger_row_at_end_sidecar_and_doc() {
        let track = read_anchor(TRACK_U);
        let rows: Vec<&str> = track.lines().filter(|l| l.starts_with("| ")).collect();
        let last = rows.last().expect("TRACK-U has no `| ` rows");
        assert!(
            last.starts_with("| pm-failure-domain |") || successor_admits(last),
            "the last TRACK-U `| `row is not `| pm-failure-domain |` (or an admitted successor): {last}"
        );
        let sidecar = read_anchor(SIDECAR);
        for field in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(
                sidecar.contains(field),
                "pm-failure-domain.cmd.txt missing `{field}`"
            );
        }
        assert!(
            repo_root().join(DESIGN_DOC).exists(),
            "PM-FAILURE-DOMAIN.md missing"
        );
    }
}
