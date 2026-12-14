//! r_audit_irq_ipi -- lane w25-audit-irq-ipi
//! (lane/w25-audit-irq-ipi): the record-only deep static audit of the
//! interrupt subsystem end to end pinned at the branch's own base
//! `0b13f4bd941ebddefc7e778336c5fee6f16d53e2` (the
//! origin/wave1/integration tip the lane rides on; the audited SHA is
//! the pinned base itself, the window above it is records-only).
//!
//!   * Scope: the interrupt subsystem end to end -- LAPIC/xAPIC IPI
//!     senders + delivery semantics, the TLB shootdown broadcast
//!     protocol (beyond the liveness audit's boundary), IOAPIC
//!     redirection, the LAPIC one-shot timer, the IRQ capability
//!     registry + syscall doors, IDT dispatch arms, the NMI/#MC/#DF
//!     exception surface, and the syscall-path disable/enable
//!     discipline -- 15 files, 24,928 lines deep-walked;
//!     acpi/madt.rs, platform/wiring.rs, cap/space.rs claim/reclaim
//!     regions, context.rs switch path, main.rs init/idle, vm.rs +
//!     svm.rs IF windows, serial.rs + framebuffer.rs print macros
//!     enumerated only.
//!   * Verdicts: 0c/3M/4m/3n -- F-IRQ-1 (M) BOUND_INTERRUPTS taken
//!     blocking in hardirq (trigger_hardware_interrupt) while the
//!     dead-notification evict sweep inside drain_pending_irq_
//!     deliveries and unbind_irq_lines_for_claim hold the same lock
//!     at IF=1 (reclaim sti thread, ap_idle_loop, BSP loop): an IRQ
//!     landing mid-hold spins on a mutex the preempted context can
//!     never release -- the exact F-SCHED-4 mechanism on the IRQ
//!     registry the ORPHANED_MSI_ROUTES fix documented but never
//!     applied here; F-IRQ-2 (M) the IPI send path not IRQ-atomic:
//!     send_ipi_to_logical clones R02BI1_FROZEN_TOPOLOGY and writes
//!     ICR_HI then ICR_LO unguarded, so an IF=1 send preempted by
//!     vec252's own send deadlocks in the ISR or tears the pair into
//!     a misdirected/lost IPI; F-IRQ-3 (M) the shootdown ack timeout
//!     one-way quarantines a transiently-slow live CPU -- it keeps
//!     running its recorded vspace with stale TLBs while every later
//!     shootdown excludes it; m-class F-IRQ-4..7 (IRQ 0 bindable
//!     -> vector-32 timer collision; vectors 168-249 + 255 P=0 gates
//!     -> #GP -> halt_loop; mask-on-arrival drops edges on edge
//!     bindings + singleton/shared-INTx starvation; locked
//!     serial_println in #GP/#PF handlers); n-class F-IRQ-8..10
//!     (non-topology TLB sender missing ICR Level-Assert; oneshot
//!     unmask-before-count early-fire overcharge; torn RTE reprogram
//!     + dead send_ipi trait stub).
//!   * Findings F-IRQ-1..10 in `docs/tracku/AUDIT_IRQ_IPI.md` +
//!     `docs/tracku/AUDIT_FINDINGS.md` `### w25-audit-irq-ipi`;
//!     `| audit-irq-ipi |` is the TRACK-U END row; the contract
//!     sidecar `kernel/logs/solo-integration/audit-irq-ipi.cmd.txt`
//!     rides the lane window.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const DOC: &str = "docs/tracku/AUDIT_IRQ_IPI.md";
    const FINDINGS: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs";
    const IDT: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTERRUPTS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const SMP: &str = "kernel/src/arch/x86_64/smp.rs";
    const IOAPIC: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const ARCHMOD: &str = "kernel/src/arch/x86_64/mod.rs";
    const TLB: &str = "kernel/src/mm/tlb.rs";
    const ABI: &str = "kernel/src/syscall/abi.rs";
    const SYSMOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const BASE: &str = "0b13f4bd941ebddefc7e778336c5fee6f16d53e2";
    /// Frozen end of the lane's authored window: the content commit.
    /// The records-pin commit that fills this constant rides above it
    /// and is not counted as the lane's authored surface (mega2
    /// convention).
    const LANE_HEAD: &str = "dd37d48c7b2fbd1a7454f607b77f64e182f2bb91";

    /// The deep-walk census set (15 files) -- the recount runs over
    /// exactly this list, so the doc's totals are re-derivable and
    /// the coverage claim is self-verifying.
    const SCOPE: &[&str] = &[
        "kernel/src/arch/x86_64/idt.rs",
        "kernel/src/arch/x86_64/interrupts.rs",
        "kernel/src/arch/x86_64/smp.rs",
        "kernel/src/arch/x86_64/ioapic.rs",
        "kernel/src/arch/x86_64/timer.rs",
        "kernel/src/arch/x86_64/syscall.rs",
        "kernel/src/arch/x86_64/mod.rs",
        "kernel/src/arch/x86_64/pic.rs",
        "kernel/src/mm/tlb.rs",
        "kernel/src/mm/tlb_protocol.rs",
        "kernel/src/mm/tlb_targets.rs",
        "kernel/src/syscall/abi.rs",
        "kernel/src/syscall/mod.rs",
        "kernel/src/sched/scheduler.rs",
        "kernel/src/platform/interrupt.rs",
    ];

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    #[test]
    fn audit_doc_exists_and_pins_sha() {
        let d = read_anchor(DOC);
        for needle in [
            "w25-audit-irq-ipi",
            "0b13f4bd9",
            "0c / 3M / 4m / 3n",
            "F-IRQ-1",
            "F-IRQ-10",
            "## Coverage / limitations",
            "## Recommended fix order",
            "Honest negatives",
            "24,928",
            "## Gates",
        ] {
            assert!(d.contains(needle), "AUDIT_IRQ_IPI.md missing {needle}");
        }
    }

    /// AUDIT_FINDINGS carries the lane section with all ten rows
    /// recorded. Re-aim (s06/mem): the fix lane `fix-w25-irq-ipi` merged
    /// (PR #778), so every row is a terminal disposition -- accept OPEN
    /// or MERGED rather than the minted OPEN tail.
    #[test]
    fn findings_rows_present() {
        let f = read_anchor(FINDINGS);
        assert!(
            f.contains("### w25-audit-irq-ipi"),
            "AUDIT_FINDINGS missing ### w25-audit-irq-ipi"
        );
        let sec = f.find("### w25-audit-irq-ipi").expect("section");
        let tail = &f[sec..];
        for n in 1..=10 {
            let row = format!("| F-IRQ-{n} |");
            let at = tail.find(&row).unwrap_or_else(|| panic!("missing {row}"));
            let line = tail[at..].lines().next().expect("row line");
            // The last cell is the disposition (`MERGED (PR #778)` carries
            // its fix lane's PR).
            let status = line.rsplit('|').nth(1).unwrap_or("").trim();
            assert!(
                status == "OPEN" || status.starts_with("MERGED"),
                "F-IRQ-{n} row not terminal: {line}"
            );
        }
    }

    /// Lexical recount over the 15-file spine matches the doc's
    /// coverage claims; drift flips this pin red.
    #[test]
    fn lexical_spine_recount() {
        let total: u64 = SCOPE.iter().map(|f| wc_loc(f)).sum();
        assert_eq!(SCOPE.len(), 15, "scope file count drifted");
        // Re-aim (s06/mem): spine grew after the audit -- 27,388 live at the
        // S06 tip (the doc's 24,928 is the audit-point snapshot).
        assert_eq!(total, 27_918 /* Re-aim (orch4-smprace): 27_617 -> 27_918 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-l14): 27_550 -> 27_617 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4): 27_545 -> 27_550 (+5 abi.rs host stub re-export) */ /* Re-aim (lane8): 27_388 -> 27_545 */, "scope line census drifted");
    }

    /// F-IRQ-1 (M): the dead-notification evict sweep inside
    /// `drain_pending_irq_deliveries` takes `BOUND_INTERRUPTS.lock()`
    /// bare while the drain runs at IF=1 (reclaim sti thread,
    /// ap_idle_loop, BSP loop), and `trigger_hardware_interrupt`
    /// takes the same lock in hardirq. Healed shape: every
    /// thread-side acquisition sits inside `without_interrupts`.
    #[test]
    fn defect_irq1_registry_lock_not_irq_atomic() {
        let s = read_anchor(ABI);
        let f = s
            .find("let mut registry = BOUND_INTERRUPTS.lock();")
            .expect("evict sweep drifted");
        let w = &s[f.saturating_sub(2_000)..f];
        assert!(
            w.contains("without_interrupts"),
            "F-IRQ-1 healed: evict sweep's BOUND_INTERRUPTS hold runs IRQ-atomic"
        );
        let u = s
            .find("fn unbind_irq_lines_for_claim")
            .expect("unbind fn drifted");
        let wu = &s[u..s.len().min(u + 600)];
        assert!(
            wu.contains("without_interrupts"),
            "F-IRQ-1 healed: unbind_irq_lines_for_claim's registry hold is IRQ-atomic"
        );
    }

    /// F-IRQ-2 (M): `send_ipi_to_logical` resolves the topology under
    /// `R02BI1_FROZEN_TOPOLOGY` and writes ICR_HI then ICR_LO with no
    /// IRQ guard -- an IF=1 send preempted by an ISR-side send
    /// (vec252 -> enqueue_remote_ready -> send_preemption_ipi)
    /// deadlocks in the ISR or tears the pair into a misdirected IPI.
    /// Healed shape: the send body is IRQ-atomic.
    #[test]
    fn defect_irq2_send_path_not_irq_atomic() {
        let s = read_anchor(SMP);
        let f = s
            .find("pub unsafe fn send_ipi_to_logical")
            .expect("send_ipi_to_logical drifted");
        let w = &s[f..s.len().min(f + 1_400)];
        assert!(
            w.contains("without_interrupts") || w.contains("disable_interrupts"),
            "F-IRQ-2 healed: send_ipi_to_logical runs IRQ-atomic"
        );
    }

    /// F-IRQ-3 (M): the shootdown ack timeout permanently quarantines
    /// a transiently-slow CPU -- `mark_tlb_cpu_offline` clears
    /// ONLINE_TLB_CPUS one-way with no re-onboard path, so a live CPU
    /// keeps running its recorded vspace with stale TLBs while future
    /// shootdowns exclude it. Healed shape: a resync path clears the
    /// QUARANTINED bit (fetch_and) or forces the evicted CPU off its
    /// stale root.
    #[test]
    fn defect_irq3_quarantine_one_way() {
        let s = read_anchor(TLB);
        assert!(
            s.contains("QUARANTINED_TLB_CPUS.fetch_and")
                || s.contains("fn unquarantine_tlb_cpu")
                || s.contains("fn mark_tlb_cpu_online")
                || s.contains("clear_quarantine"),
            "F-IRQ-3 healed: a resync/clear path exists for the quarantine set"
        );
    }

    /// F-IRQ-4 (m): the bind door validates `irq < MAX_IRQ_LINE` but
    /// never refuses `irq == 0` -- a bound line 0 programs RTE 0 to
    /// vector 32, the LAPIC-timer arm, injecting phantom ticks while
    /// the binding starves. Healed shape: the door refuses line 0.
    #[test]
    fn defect_irq4_irq_zero_bindable() {
        let s = read_anchor(SYSMOD);
        let f = s
            .find("SYS_INTERRUPT_BIND => {")
            .expect("bind door drifted");
        let w = &s[f..s.len().min(f + 6_000)];
        assert!(
            w.contains("irq == 0"),
            "F-IRQ-4 healed: the bind door refuses irq == 0"
        );
    }

    /// F-IRQ-5 (m): delivery vectors 168-249 and 255 hold not-present
    /// IDT gates while the LAPIC's own spurious vector is 255 -- a
    /// stray/spurious delivery vectors through P=0 -> #GP ->
    /// halt_loop. Healed shape: a catch-all handler exists for those
    /// vectors (255 specifically).
    #[test]
    fn defect_irq5_unstubbed_delivery_vectors() {
        let s = read_anchor(IDT);
        assert!(
            s.contains("255 =>") || s.contains("spurious_interrupt"),
            "F-IRQ-5 healed: vector 255 (and the unstubbed band) has a handler"
        );
    }

    /// F-IRQ-6 (m): the 33..=151 dispatch arm masks the RTE before
    /// queueing unconditionally -- edge-triggered RTEs do not latch
    /// assertions while masked, so edges between mask and the
    /// SYS_IRQ_ACK unmask are silently dropped; singleton-per-line
    /// dedupe leaves INTx sharers unbindable. Healed shape: the mask
    /// is conditioned on the line's trigger mode (level-only mask).
    #[test]
    fn defect_irq6_edge_mask_on_arrival() {
        let s = read_anchor(IDT);
        let f = s.find("33..=151 => {").expect("IRQ arm drifted");
        let w = &s[f..s.len().min(f + 900)];
        assert!(
            w.contains("level"),
            "F-IRQ-6 healed: the ISR mask is conditioned on trigger mode"
        );
    }

    /// F-IRQ-7 (m): `general_protection_handler`/`page_fault_handler`
    /// emit their debug prints through locked `serial_println!`
    /// (SERIAL spin::Mutex) before the recovery leg -- a synchronous
    /// fault inside a SERIAL hold deadlocks in exception context.
    /// Healed shape: the prints go through the lock-free
    /// `emergency_write` machinery.
    #[test]
    fn defect_irq7_locked_print_in_exception() {
        let s = read_anchor(INTERRUPTS);
        let f = s.find("[#GP DEBUG]").expect("#GP print drifted");
        let w = &s[f.saturating_sub(400)..f + 400];
        assert!(
            !w.contains("serial_println!"),
            "F-IRQ-7 healed: the #GP debug print uses emergency_write"
        );
    }

    /// F-IRQ-8 (n): the non-topology TLB sender writes a bare
    /// `TLB_IPI_VECTOR` to ICR_LO -- no `0x0000_4000` Level-Assert
    /// bit unlike every sibling sender. Healed shape: the write
    /// carries the assert bit.
    #[test]
    fn defect_irq8_missing_level_assert() {
        let s = read_anchor(TLB);
        let f = s
            .find("fn send_tlb_shootdown_ipi_apic")
            .expect("tlb apic sender drifted");
        // Re-aim (s06/mem): the heal's own comment block grew the distance
        // to the ICR_LO write to 1,729 chars -- the 1,200 window cut it off.
        // The write itself now carries Level-Assert (F-IRQ-8, PR #778).
        let w = &s[f..s.len().min(f + 2_000)];
        assert!(
            w.contains("0x0000_4000 | TLB_IPI_VECTOR"),
            "F-IRQ-8 healed: the ICR_LO write carries Level-Assert"
        );
    }

    /// F-IRQ-9: stop stale counts before unmask, then arm the new shot.
    #[test]
    fn defect_irq9_oneshot_reprogram_order() {
        let s = read_anchor(SMP);
        let f = s.find("pub fn lapic_set_oneshot").expect("set_oneshot");
        let w = &s[f..s.len().min(f + 2_400)];
        let mask = w.find("lapic_write(0x320, 32 | (1 << 16))").expect("mask");
        let stop = w.find("lapic_write(0x380, 0)").expect("stop old count");
        let unmask = w.find("lapic_write(0x320, 32);").expect("unmask");
        let arm = w.find("lapic_write(0x380, safe_count)").expect("new count");
        assert!(
            mask < stop && stop < unmask && unmask < arm,
            "stale counts must stop before unmask; the new shot must start unmasked"
        );
    }

    /// F-IRQ-10 (n): `configure_irq_shaped` writes the RTE hi dword
    /// then lo with no pre-mask (torn-RTE misdelivery window), and
    /// `ArchLayer::send_ipi` is a documented no-op stub. Healed
    /// shape: the reprogram masks first, and the trait method
    /// routes or refuses.
    #[test]
    fn defect_irq10_torn_rte_and_dead_stub() {
        let s = read_anchor(IOAPIC);
        let f = s
            .find("fn configure_irq_shaped")
            .expect("configure_irq_shaped drifted");
        let w = &s[f..s.len().min(f + 3_000)];
        let hi = w.find("high_reg").expect("hi write");
        assert!(
            w[..hi].contains("mask"),
            "F-IRQ-10 healed: the line is masked before the RTE rewrite"
        );
        let m = read_anchor(ARCHMOD);
        assert!(
            !m.contains("Will be implemented properly in Phase 3"),
            "F-IRQ-10 healed: ArchLayer::send_ipi is a real send"
        );
    }

    /// The defected shapes, verbatim at pin time (green).
    #[test]
    fn defective_sites_verbatim_at_pin() {
        let abi = read_anchor(ABI);
        assert!(abi.contains("let mut registry = BOUND_INTERRUPTS.lock();"));
        assert!(abi.contains("pub fn unbind_irq_lines_for_claim("));
        let smp = read_anchor(SMP);
        assert!(smp.contains("pub unsafe fn send_ipi_to_logical("));
        assert!(smp.contains("lapic_write(0x310, (apic_id as u32) << 24);"));
        assert!(smp.contains("lapic_write(0x300, 0x0000_4000 | vector as u32);"));
        assert!(smp.contains("static R02BI1_FROZEN_TOPOLOGY: spin::Mutex"));
        let tlb = read_anchor(TLB);
        // Re-aim (s06/mem): F-IRQ-8 healed -- the ICR_LO write now carries
        // the Level-Assert bit the audit's defective-shape pin recorded.
        assert!(tlb.contains("lapic.add(0x300 / 4).write_volatile(0x0000_4000 | TLB_IPI_VECTOR);"));
        assert!(tlb.contains("mark_tlb_cpu_offline(cpu);"));
        let sys = read_anchor(SYSMOD);
        assert!(sys.contains("pub fn trigger_hardware_interrupt(irq: u8)"));
        assert!(sys.contains("if irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE {"));
        let idt = read_anchor(IDT);
        assert!(idt.contains("let _ = super::ioapic::mask(u16::from(irq));"));
        let it = read_anchor(INTERRUPTS);
        assert!(it.contains("[#GP DEBUG]") && it.contains("[#PF DEBUG]"));
        let io = read_anchor(IOAPIC);
        assert!(io.contains("write_register(ioapic, high_reg, high_value);"));
        let am = read_anchor(ARCHMOD);
        // Re-aim (s06/mem): F-IRQ-10 healed -- the Phase-3 stub comment is
        // gone and ArchLayer::send_ipi has a real body.
        assert!(!am.contains("Will be implemented properly in Phase 3"));
        assert!(am.contains("fn send_ipi(target_cpu: usize, vector: u8)"));
        let sched = read_anchor(SCHED);
        assert!(sched.contains("crate::syscall::drain_pending_irq_deliveries();"));
    }

    /// Verified-clean surfaces pinned green -- if a future lane moves
    /// any of these the honest-negative list in the doc must move too.
    #[test]
    fn honest_negatives_hold() {
        let abi = read_anchor(ABI);
        assert!(abi.contains("PENDING_IRQ_DELIVERY_FLAG.store(true"));
        assert!(abi.contains("crate::arch::x86_64::interrupts::without_interrupts"));
        let smp = read_anchor(SMP);
        assert!(smp.contains("lapic_write(0xF0, spurious | (1 << 8) | 0xFF);"));
        let tlb = read_anchor(TLB);
        for n in [
            "PUBLISH_SEQ",
            "TLB_ACK_DEADLINE_TSC",
            "fn mark_tlb_cpu_offline",
        ] {
            assert!(tlb.contains(n), "tlb honest-negative drifted: {n}");
        }
        let idt = read_anchor(IDT);
        for n in [
            "super::timer::timer_tick()",
            "crate::mm::tlb::handle_tlb_shootdown_ipi();",
            "crate::sched::scheduler::handle_pull_task_ipi();",
            "crate::sched::scheduler::yield_now_from_ipi();", /* Re-aim integrator post-#775: vec250 healed */
        ] {
            assert!(idt.contains(n), "idt dispatch arm drifted: {n}");
        }
        let it = read_anchor(INTERRUPTS);
        assert!(it.contains("emergency_write"));
        let io = read_anchor(IOAPIC);
        assert!(io.contains("IOAPIC_LOCK.lock()"));
        let sched = read_anchor(SCHED);
        assert!(sched.contains("core::arch::asm!(\"sti\", \"hlt\""));
    }

    /// The census numbers re-derived live at the pin point -- the
    /// asserted equals the live recount including this lane's own
    /// admits (+1 row, +1 decl, +this file's defect sites).
    /// Re-aim (s06/mem): re-derived at the S06 tip -- 1,307 rows /
    /// 1,529 decls / 1,717 + own / 177,232 kernel loc.
    #[test]
    fn census_re_derived_at_pin_point() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307,
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_529 -> 1_530 */,
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches("fn defect_").count();
            }
        }
        let mine = read_anchor(SELF_RS).matches("fn defect_").count();
        assert_eq!(mine, 12, "10 defect pins + 2 self-referential needles");
        // Re-aim (s06/mem): sibling base 1_717 (live 1,729 total - own 12).
        assert_eq!(sites, 1_717 + mine, "defect-site census drifted");
        assert_eq!(dir_loc("kernel/src"), 178_682 /* Re-aim (orch4-smprace): 177_881 -> 178_682 (SMP user placement: CALL fallback, park races, AP clock, reap sweep, TLB servicing mutex) */ /* Re-aim (orch4-nest): 177_869 -> 177_881 (nested Untyped refusal: +12 space.rs) */ /* Re-aim (orch4-pmut): 177_842 -> 177_869 (sub-Untyped retype arm: +27 space.rs) */ /* Re-aim (orch4-rewind): 177_780 -> 177_842 (Untyped rewind passo 1: +52 space.rs, +10 untyped.rs) */ /* Re-aim (orch4-l14): 177_694 -> 177_780 (lote 12-14: devhandle gate, soak-counters, RX drain guard) */ /* Re-aim (orch4-dev): 177_584 -> 177_694 (+103 space.rs, +7 helpers.rs) */ /* Re-aim (orch4): 177_572 -> 177_584 (host mask_unbound_irq_line stub: +7 irq_mask.rs, +5 abi.rs) */ /* Re-aim (p8): 177_554 -> 177_572 (+15 bootstrap_slot R2, +3 vmexit_stub cld) */ /* Re-aim (lane8): 177_232 -> 177_554 */, "kernel/src total loc");
    }

    /// Zero production bytes changed: the lane's authored window
    /// BASE..LANE_HEAD is confined to record surfaces (docs + tracker
    /// + pin + lib.rs + .gitignore + evidence + sidecar).
    #[test]
    fn window_diff_is_records_only() {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "records-pin commit must fill LANE_HEAD"
        );
        let root = repo_root();
        let out = Command::new("git")
            .args(["diff", "--name-only", BASE, LANE_HEAD])
            .current_dir(&root)
            .output()
            .expect("git diff");
        let names = String::from_utf8(out.stdout).expect("utf8");
        let allowed = [DOC, FINDINGS, TRACKER, SELF_RS, LIB, GITIGNORE];
        for line in names.lines() {
            assert!(
                allowed.contains(&line)
                    || line.starts_with("kernel/logs/audit-irq-ipi/")
                    || line == "kernel/logs/solo-integration/audit-irq-ipi.cmd.txt",
                "production byte drifted into the audit window: {line}"
            );
        }
    }

    /// Bookkeeping: TRACK-U END row + lib.rs x3 admits + .gitignore
    /// negations + evidence files; END asserts hatch on any successor
    /// landing.
    #[test]
    fn lane_records_admitted() {
        let track = read_anchor(TRACKER);
        assert!(
            track.contains("| audit-irq-ipi |"),
            "TRACK-U missing | audit-irq-ipi | END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_audit_irq_ipi\""),
            "lib.rs MODS missing r_audit_irq_ipi"
        );
        assert!(
            lib.contains("| audit-irq-ipi |"),
            "lib.rs ROWS missing | audit-irq-ipi |"
        );
        assert!(
            lib.contains("pub mod r_audit_irq_ipi;"),
            "lib.rs missing END decl pub mod r_audit_irq_ipi;"
        );
        assert!(
            track
                .lines()
                .last()
                .map(|l| l.starts_with("| audit-irq-ipi |") || crate::successor_admits(l))
                .unwrap_or(false),
            "TRACK-U last line is neither this lane's row nor a legal successor"
        );
        assert!(
            lib.lines()
                .rev()
                .find(|l| l.starts_with("pub mod "))
                .map(|l| l.trim() == "pub mod r_audit_irq_ipi;" || crate::successor_admits(l))
                .unwrap_or(false),
            "lib.rs last pub mod is neither this lane's decl nor a legal successor"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/audit-irq-ipi/**/*.log",
            "!kernel/logs/audit-irq-ipi/**/*.txt",
            "!kernel/logs/solo-integration/audit-irq-ipi.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore negation: {needle}");
        }
        let ev = anchor_path("kernel/logs/audit-irq-ipi");
        assert!(ev.is_dir(), "evidence dir exists");
        assert!(ev.join("sites.txt").exists());
        assert!(ev.join("census.txt").exists());
        assert!(ev.join("suite.log").exists());
    }

    /// US-ASCII on every file this lane adds (doc, pin, evidence,
    /// sidecar) -- the record contract is byte-clean.
    #[test]
    fn added_files_ascii() {
        for rel in [
            DOC,
            SELF_RS,
            "kernel/logs/audit-irq-ipi/sites.txt",
            "kernel/logs/audit-irq-ipi/census.txt",
            "kernel/logs/audit-irq-ipi/suite.log",
            "kernel/logs/solo-integration/audit-irq-ipi.cmd.txt",
        ] {
            let b =
                std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            assert!(b.iter().all(|&c| c < 0x80), "non-ASCII byte in {rel}");
        }
    }
}
