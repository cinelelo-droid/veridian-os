//! Lane `pm-failure-domain-r1` (r_pm_failure_domain_r1): the
//! corrective for `rev/pm-failure-domain-1`'s REVISE verdict
//! (`docs/audits/REV-PM-FAILURE-DOMAIN.md`, merged at
//! `hoplite/parion-f1e092d0` tip `ffd964bd` — the review itself
//! landed `pm-failure-domain-rev-1: ×1` + merge `37c22fef`).
//! Branch `corr/pm-failure-domain-r1`; commit style
//! `pm-failure-domain-r1: ×N`; sidecar
//! `kernel/logs/solo-integration/pm-failure-domain-r1.cmd.txt`.
//!
//! What the pins prove without booting (the FIXED shapes — a
//! regression back to the swallowed one-shot flips them):
//!
//!   * R-PFD-1: the delete is retried, not swallowed — no
//!     `let _ = tcb_delete(PM_TCB_SLOT)` remains; the result is
//!     tested (`!= u64::MAX`), the failure is re-polled once per
//!     yield inside the same idle loop (the refusal gates are
//!     transient for a Faulted park — `park_faulted` publishes the
//!     record before the park's own switch completes), and only a
//!     confirmed delete sets `PM_DELETED`, fires `notify_pm_exit`,
//!     and prints the `pm failure handled` marker — in that order.
//!     A refusal prints distinctly (`pm delete refused`), never as
//!     handled.
//!   * R-PFD-2: PM-FAILURE-DOMAIN.md no longer claims init's death
//!     is "machine-fatal" — it is documented as silent and
//!     unrecoverable (a faulted init thread parks `Faulted` like any
//!     domain thread; the machine runs on, unreported).
//!   * Nits carried into the doc: the notify deadline is per-leg
//!     (r15 re-arms at each blocking point inside SYS_CALL — ~800 ms
//!     worst per fire, not one 400 ms); the notify is documented
//!     belt-and-suspenders (lookup's per-hit consult already
//!     tombstones a dead owner — the notify's value is prompt
//!     teardown, not the NOT_FOUND guarantee); the FAULT_REPLY
//!     revival boundary is stated (a terminal record is not
//!     irrevocable — unreachable today, init holds pm's only TCB
//!     cap); the vspace reclaim is marked best-effort conditioned
//!     on pm's verified single-threaded last-binder status.
//!   * Deliverables: the `| pm-failure-domain-r1 |` ledger row is
//!     the last `| `-row (or an admitted successor), the sidecar
//!     carries the convention fields, and the lib.rs END decl +
//!     MODS/ROWS admits landed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_PM: &str = "init/src/pm_delegation.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const ISR: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SYS: &str = "kernel/src/syscall/mod.rs";
    const DOC: &str = "docs/tracku/PM-FAILURE-DOMAIN.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/pm-failure-domain-r1.cmd.txt";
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

    /// R-PFD-1 core: the delete result is tested and retried per
    /// yield — the swallow is gone, the retry sits inside the same
    /// `loop { … yield_now(); }` idle loop, and a refusal prints a
    /// distinct line instead of the handled marker.
    #[test]
    fn delete_retried_per_yield_never_swallowed() {
        let src = read_anchor(INIT_PM);
        assert!(
            !src.contains("let _ = tcb_delete(PM_TCB_SLOT)"),
            "R-PFD-1 regressed: the delete's result is swallowed again"
        );
        let watch = section(&src, "fn watch_pm", "\n}\n");
        assert!(
            watch.contains("if tcb_delete(PM_TCB_SLOT) != u64::MAX"),
            "the delete's result is no longer checked"
        );
        // The retry rides the loop: the delete gate sits after the
        // record poll and before the loop's `yield_now()`.
        let poll = watch.find("tcb_exit_status(PM_TCB_SLOT)").unwrap();
        let del = watch
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .unwrap();
        let yield_now = watch.rfind("yield_now();").unwrap();
        assert!(
            poll < del && del < yield_now,
            "the delete retry must sit inside the yield loop after the poll"
        );
        assert!(
            watch.contains("pm delete refused"),
            "a refused delete must print distinctly — never as handled"
        );
    }

    /// R-PFD-1 ordering: only a confirmed delete publishes success —
    /// `PM_DELETED` latches first, then `notify_pm_exit`, then the
    /// `pm failure handled` marker. `PM_LOST` stays the death latch
    /// (it reports the record once) but no longer gates success.
    #[test]
    fn handled_marker_and_notify_gate_on_confirmed_delete() {
        let src = read_anchor(INIT_PM);
        let watch = section(&src, "fn watch_pm", "\n}\n");
        let del = watch
            .find("if tcb_delete(PM_TCB_SLOT) != u64::MAX")
            .unwrap();
        let mark = watch
            .find("PM_DELETED) = true")
            .expect("no post-delete handled latch");
        let notif = watch.find("notify_pm_exit(tid)").unwrap();
        let handled = watch.find("pm failure handled").unwrap();
        assert!(
            del < mark && mark < notif && notif < handled,
            "order must be delete-success → PM_DELETED → notify → handled marker"
        );
        // The refuse leg is the else of the same if — and it is the
        // only path that can follow a refused delete.
        let refuse = watch.find("pm delete refused").unwrap();
        assert!(
            del < refuse && refuse > handled,
            "the refusal print must be the else leg after the handled marker"
        );
        // The death latch still fires exactly once on the record.
        for k in [
            "PM_LOST:bool=false",
            "PM_LOST)=true",
            "PM_DELETED:bool=false",
        ] {
            assert!(
                flat(&src).contains(&flat(k)),
                "watch latch decl {k} missing"
            );
        }
    }

    /// R-PFD-1 reach: the refusal gates the retry exists for are all
    /// transient for a Faulted-parked pm — the record publishes
    /// before the park's switch completes (the SMP window the
    /// finding names).
    #[test]
    fn delete_refusal_window_is_real_and_transient() {
        let isr = read_anchor(ISR);
        let park = section(&isr, "fn park_faulted", "fn ");
        let stamp = park
            .find("record_exit_status")
            .expect("park_faulted does not stamp the record");
        let block = park
            .find("block_current")
            .expect("park_faulted does not park");
        assert!(
            stamp < block,
            "the record must publish before the park's switch — the SMP window"
        );
        let s = read_anchor(SCHED);
        for k in [
            "switch_out_pending",
            "is_migrating",
            "active_vcpu",
            "pending_exit_committed",
        ] {
            assert!(s.contains(k), "transient delete refusal gate {k} missing");
        }
        let sys = read_anchor(SYS);
        assert!(
            sys.contains("SYS_TCB_DELETE =>"),
            "the SYS_TCB_DELETE arm moved — re-check the refusal set"
        );
    }

    /// R-PFD-2: the doc no longer overclaims — "machine-fatal" is
    /// gone and init's death is bounded honestly as silent and
    /// unrecoverable.
    #[test]
    fn doc_binds_init_death_honestly() {
        let doc = read_anchor(DOC);
        assert!(
            !doc.contains("machine-fatal"),
            "R-PFD-2 regressed: machine-fatal overclaim returned"
        );
        assert!(
            doc.contains("silent and unrecoverable"),
            "the honest init-death bound is missing"
        );
        assert!(
            doc.contains("no init-reaper"),
            "the no-reaper half of the bound is missing"
        );
    }

    /// Nits: the doc now carries the per-leg deadline semantics, the
    /// notify's belt-and-suspenders standing vs lookup's per-hit
    /// consult, the FAULT_REPLY revival boundary, and the
    /// best-effort single-binder vspace reclaim.
    #[test]
    fn doc_carries_the_nits() {
        let doc = read_anchor(DOC);
        for k in [
            "per blocking leg",    // R-PFD-3: r15 re-arms per leg
            "belt-and-suspenders", // R-PFD-4: notify not load-bearing
            "SYS_TCB_FAULT_REPLY", // R-PFD-5: revival boundary stated
            "best-effort",         // R-PFD-6: reclaim can retain
        ] {
            assert!(doc.contains(k), "PM-FAILURE-DOMAIN.md missing nit {k}");
        }
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl, the MODS/ROWS admits.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| pm-failure-domain-r1 |") || successor_admits(last),
            "pm-failure-domain-r1 is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        assert!(repo_root().join(DOC).exists(), "design doc missing");
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_pm_failure_domain_r1;").count(),
            1,
            "r_pm_failure_domain_r1 declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_pm_failure_domain_r1;"
                || successor_admits(last_mod.trim()),
            "r_pm_failure_domain_r1 is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_pm_failure_domain_r1"),
            "MODS missing r_pm_failure_domain_r1"
        );
        assert!(
            successor_admits("| pm-failure-domain-r1 |"),
            "ROWS missing | pm-failure-domain-r1 |"
        );
    }
}
