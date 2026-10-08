//! Lane `rev/pm-failure-domain-r1-1` (r_rev_pm_failure_domain_r1):
//! the independent HOSTILE re-review of the merged corrective
//! `corr/pm-failure-domain-r1` (commit `2dddf514`, merge `daf6a2cf`
//! at `hoplite/parion-f1e092d0` tip — it answered
//! `docs/audits/REV-PM-FAILURE-DOMAIN.md`, verdict REVISE
//! 0c/0M/2m/4n).
//! Report `docs/audits/REV-PM-FAILURE-DOMAIN-R1.md`; verdict REVISE —
//! `0c/0M/1m/2n`; commit style `pm-failure-domain-r1-rev-1: ×N`;
//! sidecar `kernel/logs/solo-integration/rev-pm-failure-domain-r1-1.
//! cmd.txt`.
//!
//! Verified at mechanism level (pins bind the SOUND shapes so a
//! regression flips them):
//!   * Every `SYS_TCB_DELETE` refusal gate is transient FOR A FAULTED
//!     PARK: `switch_out_pending` is set in `do_switch_inner` and
//!     cleared by `clear_last_switched_out` on the owning cpu's next
//!     entry (the window `park_faulted`'s record-before-`block_current`
//!     opens — one switch, bounded); `q.current` is reassigned inside
//!     the same switch; `is_migrating` completes or rolls back (and a
//!     Running→Faulted thread is never a migration source); pm holds
//!     no vCPU latch; `pending_exit_committed` is consumed by the
//!     reaper; notification binding and rendezvous membership are NOT
//!     refusal gates — the erase purges queues and clears the fields
//!     unconditionally.
//!   * Ordering is exact: success leg is delete-ok → `PM_DELETED` →
//!     `notify_pm_exit` → `pm failure handled`; the refuse leg is the
//!     same `if`'s `else`; single-threaded synchronous — no stale
//!     refusal can race the latch.
//!   * Bounded: one door call + one print per yield; the watch IS
//!     init's terminal loop; RR at priority 128 cannot starve it.
//!   * R-PFD-2 and the four nits verify against code (per-leg r15
//!     re-arm, lookup per-hit consult tombstone, FAULT_REPLY revival
//!     boundary, best-effort last-binder reclaim).
//!   * Both defect-pin re-derivations flip correctly on the pre-fix
//!     tree (the inverted `!contains` assertions fail there).
//!
//! Filed (defect pins assert CURRENT truth so a corrective flips
//! them):
//! R-PFD-R1-1 (m): the re-poll has no permanent-refusal class — a
//!      `u64::MAX` from the bound probe ("not bound", "no longer
//!      exists", "invalid TCB object") or the door's "thread not
//!      found"/"incarnation changed" legs means pm's thread was
//!      already erased by a non-door eraser (the erase sweeps init's
//!      slot-1060 binding), and such refusals NEVER resolve. The
//!      doc's census table claims KILLED and EXITED rows get the
//!      "same" delete-lands handling; on KILLED the erase has BY
//!      DEFINITION already run (the stamp is in-erase), and on
//!      EXITED the reaper owns the erase — so the watch would print
//!      `pm delete refused — retrying next yield` once per yield
//!      forever, with `PM_DELETED`, the handled verdict, and
//!      `OP_NOTIFY_EXIT` never firing. Latent today: pm's only
//!      reachable record class is FAULTED (no pm-side `process_exit`
//!      call site; single-threaded sole occupant of its roots; init
//!      holds pm's only TCB cap).
//! Nits: the refusal print is class-blind (a transient window refusal
//!      and a permanent post-erase refusal emit the identical line;
//!      the reason survives only on the kernel-side SYSCALL log); the
//!      corrective's transience pin binds gate-name presence, not
//!      convergence — nothing pins that pm's reachable record class
//!      is FAULTED-only nor that `switch_out_pending` has a release
//!      edge.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ISR: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const CAPSPACE: &str = "kernel/src/cap/space.rs";
    const REG: &str = "registry/src/main.rs";
    const PM_MAIN: &str = "pm/src/main.rs";
    const PM_RT: &str = "pm/src/runtime.rs";
    const PM_DOOR: &str = "pm/src/spawn_door.rs";
    const PM_PROC: &str = "pm/src/proc_table.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-pm-failure-domain-r1-1.cmd.txt";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("missing marker {start}"));
        let e = src[s + start.len()..]
            .find(end)
            .map(|i| s + start.len() + i)
            .unwrap_or(src.len());
        &src[s..e]
    }

    /// SOUND: for a FAULTED park every refusal gate clears — the
    /// record-before-block window's release edge exists
    /// (`clear_last_switched_out` clears only its own cpu's flag), the
    /// switch-slot gate clears in `do_switch_inner`, migration only
    /// gates non-running Ready threads, and notification/rendezvous
    /// state is purge-in-erase, not a gate.
    #[test]
    fn refusal_gates_transient_for_faulted_park() {
        let isr = read_anchor(ISR);
        let park = section(&isr, "fn park_faulted", "fn ");
        let stamp = park.find("record_exit_status").unwrap();
        let block = park.find("block_current").unwrap();
        assert!(
            stamp < block,
            "the record must publish before the park's switch"
        );
        let s = read_anchor(SCHED);
        // The deferred-save flag's release edge: cpu-keyed clear on
        // the owning core's next entry path.
        let clear = section(&s, "fn clear_last_switched_out", "\n}\n");
        assert!(
            flat(&clear).contains(&flat("switch_out_pending == Some(cpu as u8)")),
            "switch_out_pending must clear on the owning cpu's next entry"
        );
        assert!(
            clear.contains("switch_out_pending = None"),
            "the release edge must clear the flag"
        );
        // The switch-slot gate's release: do_switch_inner reassigns
        // q.current before the PendingSwitch is produced.
        let sw = section(&s, "fn do_switch_inner", "return Some(PendingSwitch");
        assert!(
            sw.contains("q.current = Some(new_idx)"),
            "the switch slot must reassign before the switch executes"
        );
        // Migration cannot name a Running→Faulted thread.
        assert!(
            s.contains("only a non-running Ready thread may migrate"),
            "the migration source gate must exclude a faulting thread"
        );
        // Rendezvous/notification are purge-in-erase, never refusals.
        for k in [
            "remove_thread_from_ipc_queues",
            "notification_bits = 0",
            "reply_thread = None",
            "pending_ipc = None",
        ] {
            assert!(
                flat(&s).contains(&flat(k)),
                "in-erase purge field {k} missing"
            );
        }
    }

    /// SOUND: the re-poll's ordering is exact — the success leg runs
    /// delete-ok → PM_DELETED → notify → handled marker, and the
    /// refusal print is the same `if`'s else; nothing on the refuse
    /// path can publish success.
    #[test]
    fn repoll_ordering_success_gated() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        let del = watch
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .unwrap();
        let mark = watch.find("PM_DELETED) = true").unwrap();
        let notif = watch.find("notify_pm_exit(tid)").unwrap();
        let handled = watch.find("pm failure handled").unwrap();
        let refuse = watch.find("pm delete refused").unwrap();
        assert!(
            del < mark && mark < notif && notif < handled,
            "order must be delete-success → PM_DELETED → notify → handled"
        );
        assert!(
            handled < refuse,
            "the refusal print must be the else leg past the handled marker"
        );
        // The retry rides the loop: poll < delete < yield.
        let poll = watch.find("tcb_exit_status(PM_TCB_SLOT)").unwrap();
        let y = watch.rfind("yield_now();").unwrap();
        assert!(
            poll < del && del < y,
            "delete must sit between poll and yield"
        );
        // Both latches exist and the death latch no longer gates success.
        for k in [
            "PM_LOST:bool=false",
            "PM_DELETED:bool=false",
            "PM_LOST)=true",
        ] {
            assert!(flat(&src).contains(&flat(k)), "watch latch {k} missing");
        }
    }

    /// DEFECT R-PFD-R1-1 (m) — FIXED (Re-aim (pm-failure-domain-r2)):
    /// the pin now asserts the post-fix truth. The re-poll gained a
    /// permanent-refusal class: a refused delete is classified by a
    /// spawn-armed scratch-TCB tid probe (`PM_PROBE_TCB_SLOT`), a
    /// confirmed gone-or-committed pm takes the already-deleted path
    /// (PM_DELETED + notify + handled), and every refusal print is
    /// class-carrying and budget-bounded. The undifferentiated
    /// single-print shape this pin bound is gone.
    #[test]
    fn repoll_never_terminates_on_post_erase_refusals() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        // Re-aim (pm-failure-domain-r2): the single class-blind
        // refusal sink is replaced by the classified legs — the old
        // shape asserts buggy truth and must never return.
        assert!(
            !watch.contains("pm delete refused — retrying next yield\\n"),
            "the undifferentiated refusal sink returned — R-PFD-R1-1 regressed"
        );
        assert!(
            watch.contains("permanently") && watch.contains("already erased"),
            "the terminal-refusal classification is missing"
        );
        // Permanence evidence: any erase sweeps EVERY TCB object bound
        // to (idx, gen) — init's slot-1060 cap included — so a
        // post-foreign-erase poll dies at the bound probe.
        let cap = read_anchor(CAPSPACE);
        assert!(
            cap.contains("unbind_all_tcb_objects_bound_to"),
            "the erase-time binding sweep is the permanence mechanism"
        );
        let h = read_anchor(HELPERS);
        for k in [
            "TCB object is not bound to any thread",
            "bound thread no longer exists",
            "invalid TCB object",
        ] {
            assert!(h.contains(k), "terminal probe refusal {k} missing");
        }
        let s = read_anchor(SCHED);
        for k in ["thread not found", "incarnation changed"] {
            assert!(s.contains(k), "terminal door refusal {k} missing");
        }
        // The EXITED-class mechanism: the door refuses a committed
        // pending exit and the reaper's own erase is the sole exempt
        // path — the retry can only ever converge to the probe
        // refusals above, never to success.
        assert!(
            s.contains("committed pending exit") && s.contains("delete_thread_reaping"),
            "the reaper-owned erase path is the EXITED-class mechanism"
        );
        // Re-aim (pm-failure-domain-r2): the doc's census no longer
        // claims KILLED/EXITED get the same delete-lands handling —
        // the corrected rows name the real per-class path.
        let doc = read_anchor(DOC);
        assert!(
            doc.contains("kernel teardown / kill") && doc.contains("clean exit"),
            "census rows missing"
        );
        assert!(
            !doc.contains("| same |") && !doc.contains("| same (unreachable today) |"),
            "the 'same handling' census rows this finding refuted are back"
        );
    }

    /// R-PFD-R1-1 reach bound (the latent-today half): pm's only
    /// reachable record class is FAULTED — no pm-side `process_exit`
    /// call site exists, pm is single-threaded, and init holds pm's
    /// only TCB cap (PM_TID is set only on successful spawn).
    /// R-PFD-R1-3 (n): these are the convergence premises the
    /// corrective's pins never bound.
    #[test]
    fn faulted_is_pms_only_reachable_terminal_class() {
        for f in [PM_MAIN, PM_RT, PM_DOOR, PM_PROC] {
            let p = read_anchor(f);
            assert!(
                !flat(&p).contains(&flat("process_exit(")),
                "pm gained a self-exit call site in {f} — the EXITED class is reachable"
            );
        }
        let pm = read_anchor(PM_MAIN);
        assert!(
            pm.contains("exactly one thread"),
            "pm single-thread claim missing — sibling-gate reach changes"
        );
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("PM_TCB_SLOT: u64 = 1060"),
            "init's sole pm TCB cap moved"
        );
        // init never fault-replies pm's parked thread (the documented
        // FAULT_REPLY revival boundary stays unreachable).
        assert!(
            !src.contains("FAULT_REPLY") && !src.contains("fault_reply"),
            "init must never revive pm's faulted thread"
        );
    }

    /// SOUND nit dispositions verified against code: the notify is
    /// belt-and-suspenders (lookup's consult tombstones in place), the
    /// deadline re-arms per blocking leg, and FAULT_REPLY can take a
    /// Faulted thread back to Ready — the doc boundary is accurate.
    #[test]
    fn nit_dispositions_match_code() {
        let reg = read_anchor(REG);
        let lookup = section(&reg, "fn lookup", "\n}\n");
        assert!(
            lookup.contains("tcb_bind_thread"),
            "lookup must probe the owner"
        );
        assert!(
            lookup.contains("tombstone"),
            "lookup must tombstone dead owners"
        );
        let s = read_anchor(SCHED);
        let fr = section(&s, "fn fault_reply_thread", "\n}\n");
        assert!(
            fr.contains("ThreadState::Ready") && fr.contains("ThreadState::Faulted"),
            "FAULT_REPLY revival path missing — the doc boundary is stale"
        );
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("WATCH_NOTIFY_DEADLINE_US"),
            "notify deadline missing"
        );
        let doc = read_anchor(DOC);
        for k in [
            "per blocking leg",
            "belt-and-suspenders",
            "SYS_TCB_FAULT_REPLY",
            "best-effort",
            "silent and unrecoverable",
        ] {
            assert!(doc.contains(k), "doc missing nit {k}");
        }
        assert!(!doc.contains("machine-fatal"), "R-PFD-2 regressed");
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits, the report's finding IDs.
    #[test]
    fn deliverables_present() {
        let report = read_anchor(REPORT);
        for k in ["R-PFD-R1-1", "R-PFD-R1-2", "R-PFD-R1-3", "REVISE"] {
            assert!(report.contains(k), "audit report missing {k}");
        }
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r1-rev-1 |") || successor_admits(last),
            "pm-failure-domain-r1-rev-1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(REPORT).exists(), "audit report missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_rev_pm_failure_domain_r1;").count(),
            1,
            "r_rev_pm_failure_domain_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_pm_failure_domain_r1;"
                || successor_admits(last_mod.trim()),
            "r_rev_pm_failure_domain_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_rev_pm_failure_domain_r1"),
            "MODS missing r_rev_pm_failure_domain_r1"
        );
        assert!(
            successor_admits("| pm-failure-domain-r1-rev-1 |"),
            "ROWS missing | pm-failure-domain-r1-rev-1 |"
        );
    }
}
