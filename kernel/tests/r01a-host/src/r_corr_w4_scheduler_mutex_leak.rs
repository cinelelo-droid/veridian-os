//! Corrective pins closing `rev/w4-scheduler-mutex-leak`'s REVISE
//! findings (0c/0M/0m/2n,
//! docs/reviews/REVIEW_W4_SCHEDULER_MUTEX_LEAK.md) on
//! `corr/w4-scheduler-mutex-leak` — evidence-class wording only; zero
//! production bytes.
//!
//! F-W4SML-REV-1 (n) — the lane doc's "reachable at IF=1 (a syscall
//! context)" motivation for the `arm_ipc_timeout` wrap is reworded to
//! the honest reason in every file that carried it
//! (`docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md` §3, the impl pin's
//! header + `arm_ipc_timeout_hold_is_irq_atomic` doc comment, the
//! impl sidecar's KV-U-1(c) line): the site is the last arm-under-`q`
//! outside an IRQ-atomic window, hardened unconditionally because the
//! class demands it — F-22-12 (syscall.rs 143-151: IA32_FMASK masks
//! IF; every kernel `sti` is `was_enabled`-guarded) keeps every
//! `syscall/mod.rs` dispatch caller at IF=0, so the wrap is
//! inert-today hardening, nested-safe for any future IF=1 caller.
//! F-W4SML-REV-2 (n) — the impl pin's census comment is scoped to its
//! actual count ("Every lock-held arm site in scheduler.rs") and
//! names the kernel-wide residual: `sched/mod.rs`'s three
//! `test_ipc_timeout_stale_event` `push_timer_event`-under-lock sites
//! (213/249/285 — benign: pre-`start()`, `SCHEDULER_ACTIVE`-gated,
//! same-hold drains).

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LANE_DOC: &str = "docs/tracku/W4_SCHEDULER_MUTEX_LEAK.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W4_SCHEDULER_MUTEX_LEAK.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W4_SCHEDULER_MUTEX_LEAK.md";
    const LANE_PIN: &str = "kernel/tests/r01a-host/src/r_w4_scheduler_mutex_leak.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w4_scheduler_mutex_leak.rs";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w4-scheduler-mutex-leak.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w4-scheduler-mutex-leak.cmd.txt";
    const SCHED_MOD: &str = "kernel/src/sched/mod.rs";
    const SYSCALL_ARCH: &str = "kernel/src/arch/x86_64/syscall.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// F-W4SML-REV-1 closed: the overclaimed reachability wording is
    /// gone and the honest reason — last arm-under-`q` site outside an
    /// IRQ-atomic window, hardened unconditionally (F-22-12: syscall
    /// dispatch runs at IF=0, so the wrap is inert-today hardening) —
    /// is what the lane doc, impl pin, and impl sidecar now say.
    /// Re-derives `defect_n_w4sml_rev1_if1_reachability_overclaimed`'s
    /// fixed shape on this head.
    #[test]
    fn f1_if1_reachability_reworded() {
        let doc = read_anchor(LANE_DOC);
        // The defect pin's own condition, re-derived.
        assert!(
            !doc.contains("reachable at IF=1"),
            "lane doc still claims arm_ipc_timeout is reachable at IF=1"
        );
        // The honest motivation is present: last arm-under-`q` site
        // outside an IRQ-atomic window + inert-today hardening +
        // the F-22-12 IF=0 caller census.
        for needle in [
            "arm-under-`q` site outside an IRQ-atomic window",
            "inert-today hardening",
            "F-22-12",
            "IF=0",
            "syscall",
            "nested-safe",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        // The impl pin's doc comments carried the same claim — both
        // now carry the scoped wording.
        let pin = read_anchor(LANE_PIN);
        assert!(
            !pin.contains("the other IF=1 arm-under-"),
            "impl pin still calls arm_ipc_timeout an IF=1 site"
        );
        assert!(
            pin.contains("inert-today hardening"),
            "impl pin lost the inert-today hardening note"
        );
        // The impl sidecar's KV-U-1(c) line is corrected too.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("the other IF=1 arm-under-"),
            "impl sidecar still calls arm_ipc_timeout an IF=1 site"
        );
        assert!(
            sidecar.contains("corr-w4-scheduler-mutex-leak"),
            "impl sidecar lost the correction note"
        );
        // The F-22-12 invariant itself is still in place (the honest
        // reason's anchor).
        let sc = read_anchor(SYSCALL_ARCH);
        assert!(
            sc.contains("F-22-12") && sc.contains("IA32_FMASK") && sc.contains("was_enabled"),
            "the F-22-12 IF=0 syscall invariant was removed"
        );
    }

    /// F-W4SML-REV-2 closed: the impl pin's census comment names its
    /// file scope (scheduler.rs) and records the sched/mod.rs
    /// self-test residual the kernel-wide census counts. Re-derives
    /// `defect_n_w4sml_rev2_census_comment_scope`'s fixed shape.
    #[test]
    fn f2_census_comment_scoped() {
        let pin = read_anchor(LANE_PIN);
        // The defect pin's own condition, re-derived.
        assert!(
            !pin.contains("Every lock-held arm site in the scheduler"),
            "impl pin comment still overclaims the census scope"
        );
        // The scoped wording + the named residual surface.
        for needle in [
            "Every lock-held arm site in scheduler.rs",
            "sched/mod.rs",
            "test_ipc_timeout_stale_event",
            "SCHEDULER_ACTIVE",
        ] {
            assert!(pin.contains(needle), "impl pin lost {needle}");
        }
        // The residual surface still exists as counted: the three
        // self-test push_timer_event sites in sched/mod.rs.
        let mm = read_anchor(SCHED_MOD);
        assert_eq!(
            mm.matches("scheduler::push_timer_event(").count(),
            3,
            "sched/mod.rs self-test push census drifted"
        );
    }

    /// The review doc carries the corrective addendum naming this
    /// lane and closing each finding; the corr doc exists with the
    /// finding closure records; the lane doc carries the corrective
    /// status note.
    #[test]
    fn review_addendum_and_corr_doc() {
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w4-scheduler-mutex-leak",
            "F-W4SML-REV-1",
            "F-W4SML-REV-2",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let doc = read_anchor(CORR_DOC);
        for needle in [
            "F-W4SML-REV-1",
            "F-W4SML-REV-2",
            "inert-today hardening",
            "scheduler.rs",
        ] {
            assert!(doc.contains(needle), "corr doc lost {needle}");
        }
        let lane = read_anchor(LANE_DOC);
        for needle in [
            "Corrective status",
            "corr/w4-scheduler-mutex-leak",
            "CORR_W4_SCHEDULER_MUTEX_LEAK.md",
        ] {
            assert!(lane.contains(needle), "lane doc lost {needle}");
        }
    }

    /// Lane bookkeeping: both expected-red defect pins' fixed shapes
    /// hold on this head (re-derived above); own lib.rs END decl +
    /// sorted MODS/ROWS admissions; TRACK-U corr END row appends
    /// (census 476→477) and the impl/rev Evidence cells carry the
    /// correction marker; own sidecar fields.
    #[test]
    fn evidence_and_bookkeeping() {
        // The rev pin's defect names re-derived on this head.
        let rev_pin = read_anchor(REV_PIN);
        for needle in [
            "defect_n_w4sml_rev1_if1_reachability_overclaimed",
            "defect_n_w4sml_rev2_census_comment_scope",
        ] {
            assert!(rev_pin.contains(needle), "rev pin lost {needle}");
        }

        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w4_scheduler_mutex_leak;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(lib.contains("\"r_corr_w4_scheduler_mutex_leak\","));
        assert!(lib.contains("\"| corr-w4-scheduler-mutex-leak |\","));
        assert!(successor_admits("pub mod r_corr_w4_scheduler_mutex_leak;"));
        assert!(successor_admits("| corr-w4-scheduler-mutex-leak |"));

        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-w4-scheduler-mutex-leak |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w4-scheduler-mutex-leak |"))
            .expect("corr row");
        for needle in [
            "corr/w4-scheduler-mutex-leak",
            "F-W4SML-REV-1",
            "F-W4SML-REV-2",
            "r_corr_w4_scheduler_mutex_leak.rs",
            "corr-w4-scheduler-mutex-leak.cmd.txt",
        ] {
            assert!(own_row.contains(needle), "corr row lost {needle}");
        }
        // impl/rev Evidence cells carry the correction marker.
        for label in [
            "| w4-scheduler-mutex-leak |",
            "| rev-w4-scheduler-mutex-leak |",
        ] {
            let row = ledger
                .lines()
                .find(|l| l.starts_with(label))
                .unwrap_or_else(|| panic!("{label} row missing"));
            assert!(
                row.contains("correction landed via corr-w4-scheduler-mutex-leak"),
                "{label} Evidence cell lost the correction marker"
            );
        }
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (corr-w4-scheduler-mutex-leak): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w4_scheduler_mutex_leak::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);

        let side = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "BRANCH: corr/w4-scheduler-mutex-leak",
            "VERDICT:",
            "GATES:",
        ] {
            assert!(side.contains(needle), "missing sidecar field {needle}");
        }
    }
}
