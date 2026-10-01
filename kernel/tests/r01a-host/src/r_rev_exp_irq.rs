//! Review lane `rev-exp-irq` — hostile independent review pins for
//! lane `exp-irq-notification` @`710c12fa1` (PR #114, amendment
//! A-EXP-IRQ-1: `SYS_IRQ_CONTROL` claimed row 87 — mint+bind an IOAPIC
//! line to a Notification+WRITE with the badge stamped at bind;
//! IrqHandler reuses `CapType::Interrupt`; `SYS_ERR_IRQ_*` band
//! `MAX-20..23`; IDT widened 33..=151 with the reap-before-hold arm;
//! review doc `docs/reviews/REVIEW_EXP_IRQ.md`). Read-only on
//! production files and on the lane's own files: every committed claim
//! was re-derived first-hand at the merged tip (`origin/wave1/integration`
//! + `exp/irq-notification`, union-resolved — the merged tree also
//! carries `exp/cdt-revoke-cascade`).
//!
//! Verdict REVISE — 0c/1M/3m/1n. Defect pins (`defect_*`) assert the
//! FIXED shape and are expected-red on this head:
//!
//! - F-EXPIRQ-REV-1 (M): row-87 + error-band collision with the queued
//!   `corr/ipc-fase1` lane — it already claims
//!   `SYS_TCB_SET_IPC_BUFFER = 87` and `SYS_ERR_IPC_NO_RECV_SLOTS =
//!   u64::MAX - 20` (and re-points `LAPSE_BAND_FLOOR` there); this lane
//!   claims `SYS_IRQ_CONTROL = 87` and `SYS_ERR_IRQ_VECTOR =
//!   u64::MAX - 20`. Verified on `origin/corr/ipc-fase1`. If both land,
//!   row 87 carries two doors (second arm dead on the wire), `MAX-20`
//!   names two refusals, and the lapse floor is contested. Flagged per
//!   the orchestrator brief — the corrective leg owns the renumber.
//! - F-EXPIRQ-REV-2 (m): minted-handler death leaves an armed zombie
//!   binding — `BoundInterrupt` records `{irq, notification, badge,
//!   claim, msi}` but no handler edge, so `reap_dead_bound_interrupts`
//!   (consults `bound.notification` only) and
//!   `unbind_irq_lines_for_claim` (claim sweep) never reap on
//!   IrqHandler death (out_slot delete, or control-edge revoke
//!   cascading to the CDT child). The line stays bound and masks on
//!   the next arrival with possibly zero live `irq_ack_allowed`
//!   authority; rebind refuses `Bound`. Recovery exists (fresh
//!   singleton mint / claim member / notification death / claim
//!   sweep) but is undocumented.
//! - F-EXPIRQ-REV-3 (m): IRQ dispatch takes `CAP_SPACE` + `THREADS` in
//!   hardirq context — `trigger_hardware_interrupt` →
//!   `with_notification_mut` (`CAP_SPACE.lock()`) → `pop_wait`
//!   (`THREADS[i].lock()`) → `with_tcb_mut`/`unblock_thread`. Lock
//!   graph is consistent, but an IF=1 kernel context holding
//!   CAP_SPACE/THREADS (reclaim thread runs `sti` at space.rs:1679)
//!   preempted by a bound IRQ on the same CPU deadlocks. Pre-existing
//!   for lines 0..15; widened here by 104 vectors into the PCI INTx
//!   range.
//! - F-EXPIRQ-REV-4 (m): the lane sidecar mislabels `SYS_IRQ_ACK`
//!   "row 38" twice (exp-irq.cmd.txt:11,71); the frozen row is 36 and
//!   the lane's own ADR/amendment/TRACK-U all say 36.
//! - F-EXPIRQ-REV-5 (n): `unwind_irq_control_binding` evicts the
//!   registry entry without reverting the `cfg(target_os="none")` RTE
//!   program leg (line left programmed-masked — inert but stale), and
//!   a post-derive `insert_cap_slot` failure would orphan the derived
//!   CDT node — unreachable today, every insert failure mode is
//!   pre-gated under the same hold.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LANE_SIDECAR: &str =
        "kernel/logs/solo-integration/exp-irq.cmd.txt";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW_EXP_IRQ.md";
    const SIDECAR: &str =
        "kernel/logs/solo-integration/rev-exp-irq.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect::<String>()
    }

    /// Source slice from `start` to the first `end` marker after it.
    fn section<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let at = src.find(start).unwrap_or_else(|| panic!("{start} absent"));
        let rest = &src[at..];
        let off = rest
            .find(end)
            .unwrap_or_else(|| panic!("{end} absent after {start}"));
        &rest[..off + end.len()]
    }

    // ── F-EXPIRQ-REV-1 (M): row-87 + error-band collision ────────────
    // corr/ipc-fase1 claims `SYS_TCB_SET_IPC_BUFFER = 87` and
    // `SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20`; this lane claims the
    // same row + code for SYS_IRQ_CONTROL / SYS_ERR_IRQ_VECTOR. The
    // corrective leg renumbers this lane off both.
    #[test]
    fn defect_M_expirq_rev1_row_87_collision() {
        let abi = flat(&read_anchor(SHARED_ABI_RS));
        // Fixed shape: SYS_IRQ_CONTROL is NOT bound to row 87 (that row
        // stays with corr-ipc-fase1's SYS_TCB_SET_IPC_BUFFER).
        assert!(
            !abi.contains("SYS_IRQ_CONTROL:u64=87"),
            "F-EXPIRQ-REV-1: SYS_IRQ_CONTROL still claims row 87 — \
             collides with corr-ipc-fase1's SYS_TCB_SET_IPC_BUFFER"
        );
    }

    #[test]
    fn defect_M_expirq_rev1_error_band_collision() {
        let abi = flat(&read_anchor(SHARED_ABI_RS));
        // Fixed shape: SYS_ERR_IRQ_VECTOR is NOT bound to u64::MAX-20
        // (that code stays with corr-ipc-fase1's
        // SYS_ERR_IPC_NO_RECV_SLOTS) and the lapse floor is not
        // re-pointed into the colliding band.
        assert!(
            !abi.contains("SYS_ERR_IRQ_VECTOR:u64=u64::MAX-20"),
            "F-EXPIRQ-REV-1: SYS_ERR_IRQ_VECTOR still claims \
             u64::MAX-20 — collides with corr-ipc-fase1's \
             SYS_ERR_IPC_NO_RECV_SLOTS"
        );
        assert!(
            !abi.contains("LAPSE_BAND_FLOOR:u64=SYS_ERR_IRQ_BADGE"),
            "F-EXPIRQ-REV-1: LAPSE_BAND_FLOOR still re-pointed into \
             the contested band"
        );
    }

    // ── F-EXPIRQ-REV-2 (m): handler-edge death leaves zombie binding ─
    // Fixed shape: BoundInterrupt records the minted handler edge and
    // the reap path consults it (or an unbind door exists). Today the
    // struct carries only {irq, notification, badge, claim, msi} and
    // reap consults `bound.notification` alone.
    #[test]
    fn defect_m_expirq_rev2_handler_edge_reaped() {
        let abi = read_anchor(ABI_RS);
        let bound = flat(section(
            &abi,
            "pub struct BoundInterrupt",
            "\n}",
        ));
        assert!(
            bound.contains("handler"),
            "F-EXPIRQ-REV-2: BoundInterrupt records no handler edge — \
             reap can never see the minted IrqHandler die"
        );
        let reap = flat(section(
            &abi,
            "pub fn reap_dead_bound_interrupts",
            "\n}",
        ));
        assert!(
            reap.contains("handler"),
            "F-EXPIRQ-REV-2: reap_dead_bound_interrupts does not \
             consult the handler edge"
        );
    }

    // ── F-EXPIRQ-REV-3 (m): ISR takes CAP_SPACE + THREADS ────────────
    // Fixed shape: the hardirq dispatch path no longer takes
    // CAP_SPACE/THREADS inline — delivery is deferred (bottom-half /
    // IRQ-safe mechanism). Today trigger_hardware_interrupt calls
    // with_notification_mut (CAP_SPACE.lock()) straight from the IDT arm.
    #[test]
    fn defect_m_expirq_rev3_isr_takes_cap_space() {
        let src = read_anchor(MOD_RS);
        let body = flat(section(
            &src,
            "pub fn trigger_hardware_interrupt",
            "\n}\n",
        ));
        assert!(
            !body.contains("with_notification_mut"),
            "F-EXPIRQ-REV-3: hardirq path still takes CAP_SPACE via \
             with_notification_mut — deadlocks against IF=1 kernel \
             holders (e.g. reclaim thread post-sti)"
        );
        assert!(
            !body.contains("with_tcb_mut"),
            "F-EXPIRQ-REV-3: hardirq path still takes THREADS via \
             with_tcb_mut"
        );
    }

    // ── F-EXPIRQ-REV-4 (m): sidecar mislabels SYS_IRQ_ACK row ────────
    // Fixed shape: the sidecar stops claiming "row 38" (frozen row is
    // 36 — shared/src/syscall_abi.rs:319, and the lane's own
    // ADR/amendment/TRACK-U agree).
    #[test]
    fn defect_m_expirq_rev4_sidecar_row_label() {
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("row 38"),
            "F-EXPIRQ-REV-4: lane sidecar still mislabels SYS_IRQ_ACK \
             as row 38 (frozen row is 36)"
        );
    }

    // ── F-EXPIRQ-REV-5 (n): unwind leaves the RTE programmed ─────────
    // Fixed shape: unwind_irq_control_binding reverts the RTE program
    // leg it is unwinding (or marks the dead legs unreachable). Today
    // it only evicts the registry slot.
    #[test]
    fn defect_n_expirq_rev5_unwind_leaves_rte() {
        let src = read_anchor(SPACE_RS);
        let body = flat(section(
            &src,
            "fn unwind_irq_control_binding",
            "\n    }\n",
        ));
        assert!(
            body.contains("configure_irq_shaped")
                || body.contains("unreachable!"),
            "F-EXPIRQ-REV-5: unwind evicts the binding but neither \
             reverts the RTE program leg nor marks itself unreachable"
        );
    }

    /// Bookkeeping: TRACK-U carries this review's END row (528 + 1 =
    /// 529 at merged tip), the lib.rs admits sit sorted with the END
    /// decl, and the review artifacts exist on disk.
    #[test]
    fn tracker_census_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let rows = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .count();
        assert_eq!(
            rows, 576 /* Re-aim (merge-w13-guest-oom union 2): 573 -> 576 -- +3 uart16550-rx impl/rev/corr END rows */ /* Re-aim (merge-w13-guest-oom union): 566 -> 573 */ /* Re-aim (w13-guest-oom): +1 lane END row */ /* Re-aim (sweep-w13): TRACK-U rows 559 -> 565 — w10-guest-tick + w13-pic-8259 chains +6 rows */ /* Re-aim (merge-sweep-w12): +6 w12 chain END rows (pit-rtc + virtio-net) — TRACK-U census re-derived at fused tip 559 */, /* Re-aim (merge-corr-ipc-fase3): +3 ipc-fase3 chain END rows */ /* Re-aim (merge-corr-w11-virtio-blk): +3 vblk chain END rows */ /* Re-aim (rev-exp-irq): +1 review END row at merged tip */
            "TRACK-U `| ` census drifted"
        );
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("TRACK-U row");
        assert!(
            last_row.starts_with("| rev-exp-irq |")
                || successor_admits(last_row),
            "own row not at ledger END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_rev_exp_irq\""),
            "MODS missing the review mod admit"
        );
        assert!(
            lib.contains("\"| rev-exp-irq |\""),
            "ROWS missing the review ledger admit"
        );
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap()
            .trim_start();
        assert!(
            last_mod == "pub mod r_rev_exp_irq;" || successor_admits(last_mod),
            "own decl not at lib.rs END: {last_mod}"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc absent");
        assert!(anchor_path(SIDECAR).exists(), "review sidecar absent");
    }
}
