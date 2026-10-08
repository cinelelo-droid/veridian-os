//! Corrective pins closing `rev/w3-linux-guest-r2`'s REVISE findings
//! (0c/0M/2m/3n, docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md) on
//! `corr/w3-linux-guest-r2` — evidence-class wording only; zero
//! production bytes.
//!
//! F-W3-LINUX-GUEST-R2-1 (m) — the KV-U-1 gdb attach trail is committed
//! verbatim at `kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt`: a fresh
//! reproduction on this lane's kernel image carrying the residency
//! samples (11 attaches — every one inside the timer IRQ, split between
//! the failed-`try_lock` re-arm path and the unconditional 256-slot
//! `rollback_expired_migrations` scan), the CORE_QUEUES[0] state dump
//! (lock byte 0x01, `ready_count=3`, `current=Some(0)`,
//! `local_ticks=0`, `last_programmed_delay=1`), the in-flight IRQ frame
//! decode (vector 0x20, preempted RIP inside `lapic_write` — nested
//! ticks under IF=1), the base-context stack chain, and the hlt-loop
//! breakpoint negative.
//! F-W3-LINUX-GUEST-R2-2 (m) — the discriminator landed, so the
//! mechanism is named, not just bounded: the queue holder is
//! `kernel_main`'s own `sched::scheduler::start` frame — a LIVE,
//! preempted context frozen mid-hold inside the first
//! `schedule_next_timer` (`MutexGuard<CoreQueue>` live on the base
//! stack), never rescheduled because the IRQ-side rescue path
//! (`timer_tick_inner` -> `execute_switch`) is gated by the same
//! `try_lock`. "Leaked guard on a dead context" is retracted.
//! F-W3-LINUX-GUEST-R2-3 (n) — the doc now bounds the claim to the
//! carrier leg's wiring: no bzImage consumer is wired on this leg —
//! `vmm_smoke::boot` exists compiled-in via `mod boot;` and exercised
//! by the r30_3 host pin, with zero `boot::` call sites on the leg's
//! runtime path.
//! F-W3-LINUX-GUEST-R2-4 (n) — the sideband claim is bounded to file
//! content: exact composition (50,010 lines = 50,004 `Invalid read` +
//! 2 `Invalid write` at 0xFED40000 + 4 reads at +0x14/+0x30),
//! early-boot burst-class, no timestamps / zero `int` records / no
//! phase markers — the stall window is not locatable in-file.
//! F-W3-LINUX-GUEST-R2-5 (n) — the sidecar gate-1 tail now cites the
//! identical-tip reproduction (6999 passed; 38 failed) and annotates
//! the earlier 6998/39 record as stale mid-development drift.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::path::PathBuf;

    const LANE_DOC: &str = "docs/tracku/W3_LINUX_GUEST_R2.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W3_LINUX_GUEST_R2.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_W3_LINUX_GUEST_R2.md";
    const LOGDIR: &str = "kernel/logs/w3-linux-guest-r2";
    const TRAIL: &str = "kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w3-linux-guest-r2.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w3-linux-guest-r2.cmd.txt";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w3_linux_guest_r2.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn walk(dir: PathBuf, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(&dir).expect("lane logs dir") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(path, out);
            } else {
                out.push(path);
            }
        }
    }

    /// F-1 closed: a committed transcript file under the lane's
    /// evidence dir carries the queue-state dump — the exact shape the
    /// defect pin's fixed-form asked for. The committed file carries
    /// the queue dump, the residency samples, the IRQ-frame decode,
    /// and the hlt-loop negative, and the lane doc names it.
    #[test]
    fn f1_gdb_trail_committed() {
        let trail = read_anchor(TRAIL);
        for needle in [
            "ready_count",
            "last_programmed_delay",
            "local_ticks",
            "timer_tick",
            "rollback_expired_migrations",
            "lapic_write",
            "InterruptFrame",
        ] {
            assert!(trail.contains(needle), "kv-u1-gdb.txt lost {needle}");
        }
        // Re-derive the defect pin's own condition on the directory:
        // a non-sidecar file under LOGDIR carrying the queue fields.
        let mut dir = Vec::new();
        walk(repo_root().join(LOGDIR), &mut dir);
        let mut transcript_committed = false;
        for path in &dir {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if name.ends_with(".cmd.txt") {
                continue;
            }
            if let Ok(body) = std::fs::read_to_string(path) {
                if body.contains("ready_count") || body.contains("last_programmed_delay") {
                    transcript_committed = true;
                }
            }
        }
        assert!(
            transcript_committed,
            "defect_m_w3lgr2_1 shape not met on this head"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("kernel/logs/w3-linux-guest-r2/kv-u1-gdb.txt"),
            "lane doc does not name the committed trail"
        );
    }

    /// F-2 closed: the discriminator is committed — the holder is a
    /// live, preempted `kernel_main`/`start()` frame, not a leaked
    /// guard on a dead context. Doc and transcript name the leg; the
    /// wedge-sustain path (rescue gated by the same try_lock) is
    /// recorded.
    #[test]
    fn f2_holder_named_live_preempted() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "live, preempted context",
            "not a leaked guard",
            "MutexGuard<CoreQueue>",
            "preempted mid-hold",
            "THREADS[",
            "wedge",
            "schedule_next_timer",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        let trail = read_anchor(TRAIL);
        for needle in [
            "MutexGuard<veridian_kernel::sched::scheduler::CoreQueue>",
            "scheduler::start + 595",
            "_start + 17075",
            "not a leaked guard on a dead context",
            "local_ticks = 0",
            "lock byte = 0x01",
        ] {
            assert!(trail.contains(needle), "kv-u1-gdb.txt lost {needle}");
        }
    }

    /// F-3 closed: the bzImage-consumer claim is bounded to this
    /// carrier leg's wiring — the compiled-in `vmm_smoke::boot` parser
    /// is named, its `mod boot;` declaration cited, and the zero
    /// call-site status recorded.
    #[test]
    fn f3_bzimage_consumer_bounded() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "No bzImage consumer is wired on this carrier leg",
            "vmm_smoke::boot",
            "mod boot;",
            "host pin",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
        assert!(
            !doc.contains("no domain-side bzImage consumer exists"),
            "over-absolute wording still present"
        );
    }

    /// F-4 closed: the sideband claim is bounded to the committed
    /// content — exact op composition, burst-class, no timestamps /
    /// phase markers, stall window not locatable in-file.
    #[test]
    fn f4_sideband_bounded_to_content() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "50,004 `Invalid read`",
            "2 `Invalid write`",
            "burst-class",
            "no timestamps",
            "not",
            "locatable in-file",
        ] {
            assert!(doc.contains(needle), "lane doc lost {needle}");
        }
    }

    /// F-5 closed: the sidecar gate-1 tail records the reproduced
    /// 6999/38 tail and annotates the earlier 6998/39 as stale
    /// mid-development drift — the defect pin's fixed shape.
    #[test]
    fn f5_suite_tail_renoted() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("6999 passed"), "sidecar lost 6999");
        assert!(sidecar.contains("38 failed"), "sidecar lost 38 failed");
        assert!(
            sidecar.contains("6998 passed; 39 failed"),
            "stale record annotation lost"
        );
        assert!(sidecar.contains("stale"), "stale-drift annotation missing");
    }

    /// The review doc carries the corrective addendum naming this lane
    /// and closing each finding; the corr doc exists with the finding
    /// closure records.
    #[test]
    fn review_addendum_and_corr_doc() {
        let review = read_anchor(REVIEW_DOC);
        for needle in [
            "Corrective addendum",
            "corr-w3-linux-guest-r2",
            "F-W3-LINUX-GUEST-R2-1",
            "F-W3-LINUX-GUEST-R2-5",
        ] {
            assert!(review.contains(needle), "review doc lost {needle}");
        }
        let doc = read_anchor(CORR_DOC);
        for needle in [
            "F-W3-LINUX-GUEST-R2-1",
            "kv-u1-gdb.txt",
            "preempted",
            "wedge",
        ] {
            assert!(doc.contains(needle), "corr doc lost {needle}");
        }
    }

    /// Lane bookkeeping: all five expected-red defect pins' fixed
    /// shapes hold on this head (re-derived here); own lib.rs END decl
    /// + sorted MODS/ROWS admissions; TRACK-U corr END row appends
    /// (census 464→474 /* Re-aim (merge-w3-linux-guest-r2) */) and the impl/rev Evidence cells carry the
    /// correction marker; own sidecar fields.
    #[test]
    fn evidence_and_bookkeeping() {
        // The rev pin's asserted shapes re-derived on this head.
        let rev_pin = read_anchor(REV_PIN);
        for needle in [
            "defect_m_w3lgr2_1_uncommitted_gdb_trail",
            "defect_m_w3lgr2_2_kvu1_mechanism_overnamed",
            "defect_n_w3lgr2_3_bzimage_consumer_overclaim",
            "defect_n_w3lgr2_4_sideband_temporal_bound",
            "defect_n_w3lgr2_5_suite_verbatim_stale",
        ] {
            assert!(rev_pin.contains(needle), "rev pin lost {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        let sidecar = read_anchor(LANE_SIDECAR);
        let ledger = read_anchor(TRACKER);
        let lgr_row = ledger
            .lines()
            .find(|l| l.starts_with("| w3-linux-guest-r2 |"))
            .expect("subject row");
        // defect_m_w3lgr2_2 shape: bounded term present.
        let bounded = [
            "unestablished",
            "wedged",
            "nested-lock",
            "nested lock",
            "THREADS[",
            "wedge",
            "starved",
        ]
        .iter()
        .any(|q| doc.contains(q) || sidecar.contains(q) || lgr_row.contains(q));
        assert!(bounded, "defect_m_w3lgr2_2 shape not met");
        // defect_n_w3lgr2_3 shape.
        let qualified = [
            "no consumer wired",
            "unwired",
            "not invoked",
            "vmm_smoke::boot",
            "mod boot;",
            "host pin",
        ]
        .iter()
        .any(|q| doc.contains(q));
        assert!(qualified, "defect_n_w3lgr2_3 shape not met");
        // defect_n_w3lgr2_4 shape.
        let bounded4 = [
            "no timestamps",
            "no timestamp",
            "no phase marker",
            "unbounded",
            "not locatable",
            "burst-class",
            "burst class",
        ]
        .iter()
        .any(|q| doc.contains(q));
        assert!(bounded4, "defect_n_w3lgr2_4 shape not met");
        // defect_n_w3lgr2_5 shape.
        let renoted = sidecar.contains("6999 passed") || sidecar.contains("38 failed");
        assert!(renoted, "defect_n_w3lgr2_5 shape not met");

        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_mod == "pub mod r_corr_w3_linux_guest_r2;" || successor_admits(last_mod),
            "own mod not at lib.rs END: {last_mod}"
        );
        assert!(lib.contains("\"r_corr_w3_linux_guest_r2\","));
        assert!(lib.contains("\"| corr-w3-linux-guest-r2 |\","));

        let last_row = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .unwrap();
        assert!(
            last_row.starts_with("| corr-w3-linux-guest-r2 |") || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let own_row = ledger
            .lines()
            .find(|l| l.starts_with("| corr-w3-linux-guest-r2 |"))
            .expect("corr row");
        assert!(
            own_row.contains("kv-u1-gdb.txt") || own_row.contains("KV-U-1"),
            "corr row lost the closure names"
        );
        let rows = ledger.lines().filter(|l| l.starts_with("| ")).count();
        assert!(
            rows >= 
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 576 -> 625 (+1 sweep END row) */
            /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */ /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (merge-corr-w11-hpet-ioapic): +3 hpet chain END rows */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +1 END row + rev END row fused onto integ 532 */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): unioned END rows + corr — live recount */ /* Re-aim (merge-exp-revoke): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +1 — this lane's END row */ /* Re-aim (merge-corr-w7-iommu-multi-device): +1 corr-imd END row */ /* Re-aim (w7-linux-guest-init): +1 lane END row */ /* Re-aim (merge-ipc-fase0): +3 ipc-fase0 END rows */ /* Re-aim (merge-w7-sf-dma-unbind): TRACK-U rows at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): +3 dma-program END rows */ /* Re-aim (merge-w4-bzimage-consumer): +3 bzimage END rows */ /* Re-aim (merge-w5-rights-narrowing): +3 rights-narrowing END rows */ /* Re-aim (merge-w5-sharedframe-protect-leaf): +3 protect-leaf END rows */ /* Re-aim (merge-w5-sharedframe-uc-iomem): +3 uc-iomem END rows */ /* Re-aim (merge-w4-sharedframe-1gib): +3 1gib END rows */ /* Re-aim (merge-w4-scheduler-mutex-leak): +3 ledger rows */ /* Re-aim (merge-w3-linux-guest-r2): merged-tip census */ /* Re-aim (corr-w3-linux-guest-r2): +1 END row */
            /* Re-aim (merge-corr-w8-dma-bind-widen): +6 linux+widen END rows */ /* Re-aim (merge-corr-ipc-fase1): live recount at merged tip — fused lane END rows incl. corr-ipc-fase1 */ /* Re-aim (ipc-fase1): +1 ipc-fase1 END row */ /* Re-aim (w9-native-halt-console): +1 — this lane's END row */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "TRACK-U row census drifted"
         /* heal (w25-heal-derived, r_corr_w3_linux_guest_r2::evidence_and_bookkeeping): == 625 -> >= 625 -- rows-through-lane; later END rows appended  */);

        let side = read_anchor(SIDECAR);
        for needle in ["BASE:", "BRANCH: corr/w3-linux-guest-r2", "GATES:"] {
            assert!(side.contains(needle), "missing sidecar field {needle}");
        }
    }
}
