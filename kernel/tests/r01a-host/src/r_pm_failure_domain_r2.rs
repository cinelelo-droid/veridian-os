//! Lane `pm-failure-domain-r2` (r_pm_failure_domain_r2): the
//! corrective for `rev/pm-failure-domain-r1-1`'s REVISE finding
//! R-PFD-R1-1 (`docs/audits/REV-PM-FAILURE-DOMAIN-R1.md`, merged at
//! `hoplite/parion-f1e092d0`). Branch `corr/pm-failure-domain-r2`;
//! commit style `corr/pm-failure-domain-r2: ×N`; sidecar
//! `kernel/logs/solo-integration/pm-failure-domain-r2.cmd.txt`.
//!
//! The defect: `watch_pm` re-polled `tcb_delete(PM_TCB_SLOT)` once per
//! yield with no permanent-refusal class — every `u64::MAX` retried
//! identically. `unbind_all_tcb_objects_bound_to` sweeps init's
//! slot-1060 cap binding on ANY erase of pm's (idx, gen), so after a
//! foreign erase (KILLED) or the reaper's exempt erase (EXITED) the
//! bound probe refuses forever: a per-yield `pm delete refused` flood
//! and `PM_DELETED`/`notify_pm_exit` never firing. Latent today —
//! FAULTED is pm's only reachable record class and init holds pm's
//! only TCB cap — but mechanically real for the other classes.
//!
//! The fix (no wire/ABI change — `SYS_TCB_DELETE`'s 0/MAX contract is
//! §13-adjacent and the reason class never reaches userland):
//!
//!   * `spawn_pm` mints a scratch TCB probe at init-root slot 1063
//!     (`PM_PROBE_TCB_SLOT`, the first free slot of the vacated door
//!     band past `PM_PACK_SCRATCH_SLOT`) and arms it by binding to the
//!     live `pm_tid` — the arming bind itself verifies the door
//!     end-to-end, so a watch-time probe refusal can only mean pm's
//!     thread changed. `PM_PROBE_ARMED` latches the arm.
//!   * On each refused delete the watch calls
//!     `tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)`. Live pm binds →
//!     TRANSIENT class (a mid-flight door gate — switch-out window,
//!     switch slot, migration, vCPU latch) → bounded re-poll. Refused
//!     probe → pm's tid is erased, dying-marked, or reaper-committed
//!     — split on presence by `SYS_TCB_FAULT_GET_SNAPSHOT` on the
//!     slot-1060 cap (Re-aim (pm-failure-domain-r3): the two-pass/
//!     one-yield confirm was a heuristic — a mark window has no
//!     yield bound; presence-proven is the convergent mechanism).
//!     Resolving pm's (idx, gen) → TRANSIENT-MARK → bounded re-poll;
//!     failing to resolve → the erase committed or pm is
//!     reaper-owned → PERMANENT. The presence-proven leg takes the
//!     already-deleted path — PM_DELETED + notify_pm_exit + the
//!     handled marker — because the foreign teardown already did the
//!     death-proof the delete exists for.
//!   * Every refusal print carries its class and a monotonic count
//!     and is bounded by `PM_REFUSAL_PRINT_BUDGET` + one suppression
//!     marker (R-PFD-R1-2, the class-blind-print nit); a never-armed
//!     probe keeps the bounded blind-retry posture.
//!   * The cleaner mechanism — a refusal reason on the wire, or
//!     `SYS_TCB_DELETE` treating an already-erased bound thread as
//!     idempotent success — is a §13-adjacent door-semantics
//!     amendment, documented in PM-FAILURE-DOMAIN.md and deliberately
//!     not taken without orchestrator sign-off.
//!   * The doc's KILLED/EXITED "same handling" census rows are
//!     corrected to the real per-class path.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const HELPERS: &str = "kernel/src/syscall/helpers.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const REPORT: &str = "docs/audits/REV-PM-FAILURE-DOMAIN-R1.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-failure-domain-r2.cmd.txt";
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

    /// R-PFD-R1-1 mechanism: the probe slot is declared at 1063, minted
    /// and armed at spawn against the live pm (the arm is the bind's
    /// own success — a failed arm leaves PM_PROBE_ARMED false), and
    /// the watch re-binds it on every refused delete. The probe
    /// re-asks the door's bound-probe question BY TID, which survives
    /// the binding sweep that dead-binds slot 1060.
    #[test]
    fn refusal_probe_declared_armed_and_called() {
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("const PM_PROBE_TCB_SLOT: u64 = 1063;"),
            "the probe slot decl is missing"
        );
        assert_eq!(
            src.matches("PM_PROBE_TCB_SLOT").count(),
            6,
            "probe slot refs drifted — decl + arm (retype, bind) + classify + latch doc"
        );
        assert!(
            flat(&src).contains(&flat("static mut PM_PROBE_ARMED: bool = false;")),
            "the probe-arm latch is missing"
        );
        // The arm runs inside spawn_pm after pm_tid is recorded: the
        // mint then the verify bind, and only a successful pair sets
        // the latch.
        let spawn = section(&src, "pub(crate) fn spawn_pm", "\n}\n");
        let mint = spawn
            .find("retype_tcb(PM_PROBE_TCB_SLOT) == u64::MAX")
            .expect("probe mint gone");
        let arm = spawn
            .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, pm_tid) == u64::MAX")
            .expect("probe arm bind gone");
        let latch = spawn
            .find("PM_PROBE_ARMED) = true")
            .expect("arm latch never set");
        assert!(
            mint < arm && arm < latch,
            "arm order must be mint → verify-bind → latch"
        );
        // The watch classifies with the same probe.
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert!(
            watch.contains("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid) != u64::MAX"),
            "the watch never probes the refused delete's class"
        );
        // The probe cap is the scratch-TCB liveness-bind idiom — the
        // kernel refuses a bind on a gone or dying tid.
        let sys = read_anchor(SYS);
        for k in ["target tid not found", "dying or gone"] {
            assert!(
                sys.contains(k),
                "SYS_TCB_BIND_THREAD refusal class {k} missing — re-check the probe"
            );
        }
    }

    /// R-PFD-R1-1 terminal path: a probe refusal takes the
    /// already-deleted handling — PM_DELETED, the notify, the handled
    /// marker — only when it is presence-proven permanent.
    /// Re-aim (pm-failure-domain-r3): the two-pass/one-yield confirm
    /// latch is gone — a foreign deleter's mark window has no yield
    /// bound, so permanence is proven by the bound cap's recorded
    /// (idx, gen) no longer resolving (erase committed or pm
    /// reaper-owned), which a live marked pm can never produce.
    #[test]
    fn permanent_refusal_takes_already_deleted_path() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        // Presence oracle: a refused probe re-reads pm's bound cap
        // via SYS_TCB_FAULT_GET_SNAPSHOT — a resolve means the mark
        // window is still open (transient-mark re-poll); a refuse
        // means the erase committed or pm is the committed exit.
        let snap = watch
            .find("tcb_fault_get_snapshot(PM_TCB_SLOT, &mut snap) != u64::MAX")
            .expect("no presence oracle on the probe-refused leg");
        assert!(
            snap > watch
                .find("tcb_bind_thread(PM_PROBE_TCB_SLOT, tid)")
                .unwrap(),
            "the presence read must follow the refused probe"
        );
        assert!(
            !watch.contains("probe_refused"),
            "the two-pass confirm latch survived — permanence must be presence-proven"
        );
        // The permanent leg (the snapshot-refuse else): latch →
        // distinct print → notify → handled — PM_DELETED without a
        // delete success.
        let leg = &watch[snap..];
        let mark = leg.find("PM_DELETED) = true").expect("no terminal latch");
        let print = leg
            .find("pm delete refused permanently")
            .expect("no terminal-class print");
        let notif = leg.find("notify_pm_exit(tid)").expect("no terminal notify");
        let handled = leg
            .find("pm failure handled")
            .expect("no terminal handled marker");
        assert!(
            mark < print && print < notif && notif < handled,
            "permanent leg order must be latch → print → notify → handled"
        );
        // The success leg is unchanged and still first.
        assert!(
            watch
                .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
                .unwrap()
                < watch.find("PM_DELETED) = true").unwrap(),
            "the confirmed-delete success leg must stay first"
        );
    }

    /// R-PFD-R1-1 + R-PFD-R1-2 bound: transient and unclassified
    /// refusals print under `PM_REFUSAL_PRINT_BUDGET` with a class +
    /// a monotonic count, plus exactly one suppression marker per
    /// class — a stuck gate stalls the delete, never the UART. The
    /// class-blind line `pm delete refused — retrying next yield`
    /// (every refusal, no reason, no bound) is gone.
    #[test]
    fn refusal_prints_bounded_and_class_carrying() {
        let src = read_anchor(INIT_PM);
        assert!(
            src.contains("const PM_REFUSAL_PRINT_BUDGET: u64 = 8;"),
            "the print budget decl is missing"
        );
        let watch = section(&src, "fn watch_pm", "\n}\n");
        // Every per-refusal print sits inside a budget gate.
        // Re-aim (pm-failure-domain-r3): three counted classes now —
        // unarmed, transient-gate, transient-mark (R-PFD-R2-2: the
        // unbudgeted first-refusal confirm print is gone).
        assert_eq!(
            watch
                .matches("delete_refusals <= PM_REFUSAL_PRINT_BUDGET")
                .count(),
            3,
            "each printing retry class must be budget-gated"
        );
        assert_eq!(
            watch
                .matches("delete_refusals == PM_REFUSAL_PRINT_BUDGET + 1")
                .count(),
            3,
            "each class needs its one-shot suppression marker"
        );
        // The class-carrying prints exist and carry the count.
        for k in [
            "pm delete refused — transient gate (probe: pm thread live); retrying next yield, refusals=0x",
            "pm delete refused — unclassified (probe unarmed); retrying next yield, refusals=0x",
            "pm delete refused — transient mark (probe: pm thread present, dying-marked); retrying next yield, refusals=0x",
            "pm delete still refused",
            "pm delete refused permanently — pm already erased or reaper-committed; foreign teardown owns the proof",
        ] {
            assert!(watch.contains(k), "class-carrying print missing: {k}");
        }
        assert_eq!(
            watch.matches("print_hex32(delete_refusals)").count(),
            3,
            "the refusal count must be printed per class"
        );
        // The unbudgeted confirm print and the pre-fix class-blind
        // unbounded line are both gone.
        assert!(
            !watch.contains("confirming next yield"),
            "the unbudgeted confirm print returned — R-PFD-R2-2 regressed"
        );
        assert!(
            !watch.contains("pm delete refused — retrying next yield\\n"),
            "the class-blind unbounded refusal print returned"
        );
    }

    /// Defect re-verification, negative space: the permanence
    /// mechanism the finding mapped is still the truth the
    /// classification rests on — the binding sweep, the terminal
    /// bound-probe refusals, and the reaper-exempt erase.
    #[test]
    fn permanence_evidence_unchanged() {
        let cap = read_anchor("kernel/src/cap/space.rs");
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
            assert!(h.contains(k), "terminal bound-probe refusal {k} missing");
        }
        let s = read_anchor(SCHED);
        assert!(
            s.contains("committed pending exit") && s.contains("delete_thread_reaping"),
            "the reaper-owned exempt erase path moved"
        );
        // No ABI change was taken: the delete's wire contract stays
        // 0/MAX — the classification is init-side.
        let sys = read_anchor(SYS);
        assert!(
            sys.contains("SYS_TCB_DELETE =>"),
            "the SYS_TCB_DELETE arm moved — re-audit the wire contract"
        );
    }

    /// The doc carries the corrected per-class census rows (the
    /// finding's "same handling" rows were mechanically false) and
    /// documents the deferred §13-class clean path.
    #[test]
    fn doc_census_corrected_and_cleaner_path_documented() {
        let doc = read_anchor(DOC);
        for k in [
            // Re-aim (pm-failure-domain-r3): permanence is presence-
            // proven, not probe-confirm-counted.
            "presence-proven already-deleted path",
            "the erase already ran in-stamp",
            "the foreign eraser owns the death-proof",
            "the committed exit is the reaper's own lifecycle",
            "unreachable today — no pm-side `process_exit` call site",
            "PM_PROBE_TCB_SLOT",
            "PM_REFUSAL_PRINT_BUDGET",
            "§13-adjacent",
        ] {
            assert!(doc.contains(k), "PM-FAILURE-DOMAIN.md missing {k}");
        }
        assert!(
            !doc.contains("| same |") && !doc.contains("| same (unreachable today) |"),
            "the mechanically-false 'same handling' census rows returned"
        );
        // The finding the lane answers is the one the census now
        // reflects.
        let report = read_anchor(REPORT);
        assert!(report.contains("R-PFD-R1-1"), "the review report moved");
    }

    /// The probe slot is collision-free: 1063 sits past
    /// PM_PACK_SCRATCH_SLOT in the vacated door band, pm_delegation.rs
    /// never names the banned literal, and no second init-root
    /// consumer appeared.
    #[test]
    fn probe_slot_collision_free() {
        let src = read_anchor(INIT_PM);
        assert!(
            !src.contains("1062"),
            "pm_delegation.rs names 1062 — PM_PACK_SCRATCH_SLOT collides"
        );
        // The neighbors of the claimed slot stand verbatim.
        for k in [
            "const PM_CNODE_SLOT: u64 = 1059;",
            "const PM_TCB_SLOT: u64 = 1060;",
            "const PM_ANCHOR_BASE: u64 = 1061;",
            "const PM_PROBE_TCB_SLOT: u64 = 1063;",
        ] {
            assert!(src.contains(k), "init-root pm slot decl missing: {k}");
        }
        // The probe cap is used only by the arm and the classify —
        // never minted into pm (the pack's slot list is unchanged).
        let spawn = section(&src, "fn build_delegation_pack", "\n}\n");
        assert!(
            !spawn.contains("PM_PROBE_TCB_SLOT"),
            "the probe cap must never be delegated into pm's root"
        );
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r2 |") || successor_admits(last),
            "pm-failure-domain-r2 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(DOC).exists(), "design doc missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_pm_failure_domain_r2;").count(),
            1,
            "r_pm_failure_domain_r2 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_pm_failure_domain_r2;"
                || successor_admits(last_mod.trim()),
            "r_pm_failure_domain_r2 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_pm_failure_domain_r2"),
            "MODS missing r_pm_failure_domain_r2"
        );
        assert!(
            successor_admits("| pm-failure-domain-r2 |"),
            "ROWS missing | pm-failure-domain-r2 |"
        );
    }
}
