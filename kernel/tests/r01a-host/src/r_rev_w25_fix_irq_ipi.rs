//! r_rev_w25_fix_irq_ipi -- record pins for lane `rev-w25-fix-irq-ipi`:
//! the hostile independent review of the fix-w25-irq-ipi merge
//! `542ab16e7` onto `wave1/integration` (parents `ecb33d768`
//! integration-side, `8aaf5864d` lane tip; lane head
//! `a54312721571f1b41cabfd93324c6d4afca8d442`; audit base `0b13f4bd9`),
//! reviewed at merged tip `587ba8387`. Review doc
//! docs/tracku/reviews/w25-fix-irq-ipi.md; sidecar
//! kernel/logs/solo-integration/rev-w25-fix-irq-ipi.cmd.txt; evidence
//! kernel/logs/rev-w25-fix-irq-ipi/.
//!
//! Re-derivations (all green): merge identity (two-parent shape; every
//! tip->merge delta confined to records unions or integration-side
//! absorbed content -- the four drifted lane surfaces all carry
//! fix-w25-sched-smp / tagged re-aim attribution); all ten healed
//! shapes verified verbatim (14-of-15 BOUND_INTERRUPTS holds wrapped +
//! the ISR leaf bare, send_icr_atomic wrap + icr_wait_idle bool gate +
//! OfflineIcrTarget propagation + 5 routed call sites + INIT/SIPI-only
//! bare pairs, unquarantine ONLINE->flush->clear ordering + own-CPU
//! pulse, irq==0 refusal + 33..=151 band, 168..=249|255 journal-once
//! catch-all with no legit vector swallowed, level-only arrival mask,
//! #GP/#PF emergency-write conversion, Level-Assert TLB ICR,
//! count-before-unmask + post-arm LAST_ONESHOT_US, pre-masked RTE
//! reprogram + real send_ipi); abi-freeze PASS; census cells
//! re-derived live (1,194 rows / 1,407 decls / 1,301 defect sites /
//! 170,131 kernel/src loc / 25,770 audit scope).
//!
//! VERDICT: REVISE -- 0c/0M/1m/2n. Findings:
//!   F-IIRQ-REV-1 (m): the F-IRQ-7 emergency-write conversion stops at
//!     #GP/#PF/#NM -- locked `serial_println!` survives in thirteen
//!     exception handlers (#DE/#DB/#BP/#OF/#BR/#UD + six more) plus
//!     park_faulted/unhandled_interrupt/usercopy_recovery_self_test,
//!     so a synchronous fault inside a SERIAL hold (or a nested fault
//!     inside one of these very prints) still deadlocks with the
//!     console lock held; the fix doc's "no residual serial_println!
//!     in exception paths" is overbroad.
//!   F-IIRQ-REV-2 (n): send_tlb_shootdown_ipi_apic (tlb.rs:515) keeps
//!     an unbounded `while ... & (1 << 12) != 0 {}` delivery spin, now
//!     inside the lane's own without_interrupts wrap -- a wedged
//!     delivery bit parks the CPU at IF=0 forever (strictly worse than
//!     the pre-lane shape; the bounded icr_wait_idle precedent landed
//!     in the same merge).
//!   F-IIRQ-REV-3 (n): the F-IRQ-6 IRQ_LINE_LEVEL record at
//!     ioapic.rs:182 stores the new trigger shape BEFORE the
//!     IOAPIC_LOCK + without_interrupts hold that pre-masks and
//!     rewrites the RTE -- a runtime re-shape of a live unmasked line
//!     (bind door mod.rs:4857, cap/space.rs:4907/:5048, mod.rs:290/292)
//!     leaves a delivery window classified under the wrong shape.
//!
//! Lane contract: RECORD-ONLY. One expected-red `defect_*` pin per
//! finding asserts the FIXED state (red until a
//! `corr-w25-fix-irq-ipi-rev` leg heals it); the rest re-pin the
//! verified evidence. Zero kernel/src bytes.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_irq_ipi.rs";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTR_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const IOAPIC_RS: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const TIMER_RS: &str = "kernel/src/arch/x86_64/timer.rs";
    const ARCHMOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fix-irq-ipi.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-irq-ipi.cmd.txt";
    const FIX_MOD: &str = "kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs";

    const MERGE: &str = "542ab16e7";
    const LANE_TIP: &str = "8aaf5864d";

    /// wc-style line count under the merge26 convention: lossy decode,
    /// '\n' count +1 when the last line is unterminated.
    fn wc_loc(text: &str) -> usize {
        text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'))
    }

    fn dir_loc(dir: &Path) -> usize {
        let mut total = 0usize;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in fs::read_dir(&d).unwrap() {
                let p = entry.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|e| e == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    total += wc_loc(&String::from_utf8_lossy(&body));
                }
            }
        }
        total
    }

    /// The fn body enclosing byte offset `at` (or starting at `at`
    /// when `at` is the `fn ` keyword itself): from the enclosing
    /// `fn ` opener's line start to the next column-0 `}`. The
    /// production tree mixes LF and CRLF endings, so the boundary is
    /// `\n}` (endings-insensitive), not `\n}\n`.
    fn fn_body_at(text: &str, at: usize) -> &str {
        let upto = (at + 3).min(text.len());
        let fstart = text[..upto]
            .rfind("fn ")
            .map(|i| text[..i].rfind('\n').map(|j| j + 1).unwrap_or(i))
            .expect("enclosing fn");
        let fend = text[fstart..]
            .find("\n}")
            .map(|i| fstart + i + 2)
            .unwrap_or(text.len());
        &text[fstart..fend]
    }

    /// Merge identity: parents are (integration tip, lane tip); every
    /// lane-declared production/record surface is byte-identical
    /// tip-vs-merge OR carries integration-side attribution (the
    /// fix-w25-sched-smp heals absorbed on the first-parent side + the
    /// tagged fix-pin re-aim); every other tip->merge delta is a
    /// records union or first-parent content.
    #[test]
    fn merge_identity_and_window() {
        let out = Command::new("git")
            .args(["rev-list", "--parents", "-n1", MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git rev-list");
        let parents = String::from_utf8_lossy(&out.stdout);
        let cols: Vec<&str> = parents.split_whitespace().collect();
        assert_eq!(cols.len(), 3, "merge {MERGE} is not a two-parent merge");
        assert!(
            cols[2].starts_with(LANE_TIP),
            "second parent {} is not the lane tip {LANE_TIP}",
            cols[2]
        );

        // The integration-side production set (merge-base..first-parent).
        let first_parent = cols[1];
        let mb = Command::new("git")
            .args(["merge-base", LANE_TIP, first_parent])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base");
        let mb = String::from_utf8_lossy(&mb.stdout).trim().to_string();
        let int_side = Command::new("git")
            .args([
                "diff",
                "--name-only",
                &mb,
                first_parent,
                "--",
                "kernel/src/",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff int-side");
        let int_side: Vec<String> = String::from_utf8_lossy(&int_side.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();

        // Lane-declared surfaces: identical tip-vs-merge, or differ only
        // because the integration side already carried sibling-lane
        // heals on the same file (attribution pinned separately).
        let declared = [
            ABI_RS,
            SYSMOD_RS,
            SPACE_RS,
            SMP_RS,
            IDT_RS,
            INTR_RS,
            IOAPIC_RS,
            TIMER_RS,
            ARCHMOD_RS,
            TLB_RS,
            "docs/tracku/FIX_IRQ_IPI.md",
            FIX_MOD,
        ];
        for f in declared {
            let out = Command::new("git")
                .args(["diff", "--quiet", LANE_TIP, MERGE, "--", f])
                .current_dir(repo_root())
                .output()
                .expect("git diff");
            if !out.status.success() {
                if f == FIX_MOD {
                    // The fix pin's own drift is the tagged integrator
                    // re-aim literal -- pinned verbatim in
                    // integrator_heals_honest.
                    let d = Command::new("git")
                        .args(["diff", LANE_TIP, MERGE, "--", f])
                        .current_dir(repo_root())
                        .output()
                        .expect("git diff fixpin");
                    let d = String::from_utf8_lossy(&d.stdout);
                    assert!(
                        d.contains("Re-aim integrator post-#778"),
                        "fix-pin drift lacks the tagged re-aim attribution"
                    );
                } else {
                    assert!(
                        int_side.iter().any(|s| s == f),
                        "lane surface {f} drifted tip->merge without integration-side attribution"
                    );
                }
            }
        }

        // Every tip->merge kernel/src delta must be integration-side
        // content; everything else must be records surfaces.
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE, "--", "kernel/src/"])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            assert!(
                int_side.iter().any(|s| s == f),
                "merge grafts production change {f} not present integration-side"
            );
        }
        let out = Command::new("git")
            .args(["diff", "--name-only", LANE_TIP, MERGE])
            .current_dir(repo_root())
            .output()
            .expect("git diff names");
        let names = String::from_utf8_lossy(&out.stdout);
        for f in names.lines() {
            let ok = f == ".gitignore"
                || f == TRACKER
                || f == "conformance/abi-freeze-1.0.manifest.txt"
                || f.starts_with("docs/")
                || f.starts_with("kernel/logs/")
                || f.starts_with("kernel/tests/")
                || int_side.iter().any(|s| s == f);
            assert!(ok, "undisclosed graft in merge delta: {f}");
        }
    }

    /// F-IRQ-1: all fifteen BOUND_INTERRUPTS.lock() sites classified --
    /// fourteen thread-side holds inside without_interrupts, the one
    /// bare site is the ISR leaf trigger_hardware_interrupt.
    #[test]
    fn healed_irq1_bound_interrupts_wrapped() {
        let mut sites = 0u32;
        let mut bare: Vec<String> = Vec::new();
        for path in [ABI_RS, SYSMOD_RS, SPACE_RS] {
            let text = read_anchor(path);
            for (idx, _) in text.match_indices("BOUND_INTERRUPTS.lock()") {
                sites += 1;
                let body = fn_body_at(&text, idx);
                if !body.contains("without_interrupts") {
                    bare.push(format!("{path}@{idx}"));
                }
            }
        }
        assert_eq!(sites, 15, "BOUND_INTERRUPTS.lock() site census drifted");
        assert_eq!(
            bare.len(),
            1,
            "expected exactly one bare hold (the ISR leaf), got {bare:?}"
        );
        // The bare hold is the hardirq leaf: trigger_hardware_interrupt
        // runs inside interrupt dispatch at IF=0 -- taking the lock
        // there is the delivery itself, not a deadlock leg.
        let sys = read_anchor(SYSMOD_RS);
        let leaf = sys
            .find("BOUND_INTERRUPTS.lock()")
            .map(|_| ())
            .and_then(|_| {
                sys.match_indices("fn trigger_hardware_interrupt")
                    .next()
                    .map(|(i, _)| i)
            })
            .expect("trigger_hardware_interrupt");
        let leaf_body = fn_body_at(&sys, leaf + 5);
        assert!(
            leaf_body.contains("BOUND_INTERRUPTS.lock()")
                && !leaf_body.contains("without_interrupts"),
            "the ISR leaf lost its bare take or gained a wrap -- re-derive"
        );
    }

    /// F-IRQ-2: send_icr_atomic wraps the bounded wait + ICR_HI/LO pair
    /// in without_interrupts and returns bool; all five send sites route
    /// through it; OfflineIcrTarget propagates; the only remaining bare
    /// ICR pairs are INIT/SIPI in AP bring-up.
    #[test]
    fn healed_irq2_send_icr_atomic() {
        let smp = read_anchor(SMP_RS);
        let def = smp.find("fn send_icr_atomic").expect("helper");
        let body = fn_body_at(&smp, def);
        for needle in [
            "-> bool",
            "without_interrupts(||",
            "if !icr_wait_idle()",
            "return false",
            "lapic_write(0x310, (apic_id as u32) << 24)",
            "lapic_write(0x300, 0x0000_4000 | vector as u32)",
        ] {
            assert!(body.contains(needle), "send_icr_atomic missing {needle}");
        }
        // The bounded wait precedent: spin budget + wedge counter.
        for needle in [
            "fn icr_wait_idle() -> bool",
            "ICR_DELIVERY_SPIN_LIMIT",
            "ICR_DELIVERY_TIMEOUTS",
        ] {
            assert!(smp.contains(needle), "smp.rs missing {needle}");
        }
        // Five routed call sites (three broadcast arms +
        // send_ipi_to_logical + the trait send_ipi) -- def is 1 more.
        let mut calls = 0u32;
        for path in [SMP_RS, ARCHMOD_RS, TLB_RS, IDT_RS, INTR_RS, IOAPIC_RS] {
            calls += read_anchor(path).matches("send_icr_atomic(").count() as u32;
        }
        assert_eq!(calls, 6, "send_icr_atomic site census drifted");
        // OfflineIcrTarget propagation on wedge.
        let send_log = smp
            .find("fn send_ipi_to_logical")
            .expect("send_ipi_to_logical");
        let body = fn_body_at(&smp, send_log);
        assert!(
            body.contains("OfflineIcrTarget"),
            "OfflineIcrTarget arm missing"
        );
        // The only bare ICR_HI/LO pairs left are INIT (0x4500) / SIPI
        // (0x4600|0x08) in AP bring-up -- pre-IDT, interrupt-atomic
        // scoping is vacuous there.
        for (idx, _) in smp.match_indices("lapic_write(0x310") {
            let tail = &smp[idx..idx + 200.min(smp.len() - idx)];
            let body = fn_body_at(&smp, idx);
            assert!(
                tail.contains("expected_apic_id << 24") || body.contains("fn send_icr_atomic"),
                "non-bringup ICR_HI write at smp.rs@{idx}: {tail}"
            );
        }
        for (idx, _) in smp.match_indices("lapic_write(0x300") {
            let tail = &smp[idx..idx + 200.min(smp.len() - idx)];
            let body = fn_body_at(&smp, idx);
            assert!(
                tail.contains("0x00004500")
                    || tail.contains("0x00004600")
                    || body.contains("fn send_icr_atomic"),
                "non-bringup ICR_LO write at smp.rs@{idx}: {tail}"
            );
        }
    }

    /// F-IRQ-3: unquarantine ordering ONLINE set -> local CR3 flush ->
    /// quarantine clear; the pulse runs on the quarantined CPU's own
    /// LAPIC tick.
    #[test]
    fn healed_irq3_unquarantine_ordering() {
        let tlb = read_anchor(TLB_RS);
        let f = tlb.find("fn unquarantine_tlb_cpu").expect("unquarantine");
        let body = fn_body_at(&tlb, f);
        let online = body
            .find("ONLINE_TLB_CPUS.fetch_or(bit")
            .expect("online set");
        let flush = body.find("mov cr3").expect("local flush");
        let clear = body
            .find("QUARANTINED_TLB_CPUS.fetch_and(!bit")
            .expect("quarantine clear");
        assert!(
            online < flush && flush < clear,
            "ordering drifted: set {online} < flush {flush} < clear {clear}"
        );
        // The pulse fires on each CPU's own tick -- a wedged CPU never
        // ticks, so the heal always runs on the right CPU.
        let pulse = tlb.find("fn maybe_reonboard_tlb_cpu").expect("pulse");
        let pbody = fn_body_at(&tlb, pulse);
        assert!(
            pbody.contains("unquarantine_tlb_cpu(current_cpu_index())"),
            "pulse lost the self-CPU binding"
        );
        let timer = read_anchor(TIMER_RS);
        assert!(
            timer.contains("crate::mm::tlb::maybe_reonboard_tlb_cpu();"),
            "timer tick lost the reonboard pulse"
        );
    }

    /// F-IRQ-4: the bind door refuses irq == 0 (the LAPIC-timer-alias
    /// line) and the 120-line band admits exactly vectors 33..=151.
    #[test]
    fn healed_irq4_bind_door() {
        let sys = read_anchor(SYSMOD_RS);
        let door = sys.find("if irq == 0").expect("irq==0 refusal");
        let tail = &sys[door..door + 700.min(sys.len() - door)];
        for needle in ["IRQ 0 aliases the LAPIC timer vector", "return u64::MAX"] {
            assert!(tail.contains(needle), "bind door missing {needle}");
        }
        // The band bound: 120 lines -> vectors 33..=151.
        for needle in ["MAX_IRQ_LINE"] {
            assert!(sys.contains(needle), "syscall/mod.rs missing {needle}");
        }
        let ioapic = read_anchor(IOAPIC_RS);
        for needle in ["MAX_IRQ_LINE", "IOREDTBL_BASE", "0x100"] {
            assert!(
                ioapic.contains(needle),
                "ioapic.rs missing {needle} -- the 120-line band bound drifted"
            );
        }
    }

    /// F-IRQ-5: the 168..=249|255 catch-all journals once per vector
    /// through the lock-free emergency path, EOI, return -- and no
    /// legit vector (250/251/252/253/254) is swallowed.
    #[test]
    fn healed_irq5_catchall() {
        let idt = read_anchor(IDT_RS);
        let arm = idt.find("168..=249 | 255 =>").expect("catch-all arm");
        let window = &idt[arm..arm + 1600.min(idt.len() - arm)];
        for needle in [
            "STRAY_VECTOR_LOGGED",
            "emergency_write_str",
            "emergency_write_hex",
            "write_volatile(0)", // EOI
        ] {
            assert!(window.contains(needle), "catch-all arm missing {needle}");
        }
        assert!(
            !window.contains("halt_loop"),
            "catch-all still falls into halt_loop"
        );
        for needle in ["250 =>", "251 =>", "252 =>", "253 =>", "254 =>"] {
            assert!(idt.contains(needle), "legit vector arm {needle} swallowed");
        }
    }

    /// F-IRQ-6: the ISR consults IRQ_LINE_LEVEL and masks on arrival
    /// only for level lines, before trigger + EOI.
    #[test]
    fn healed_irq6_level_mask() {
        let idt = read_anchor(IDT_RS);
        let consult = idt
            .find("super::ioapic::line_is_level(u16::from(irq))")
            .expect("level consult");
        let window = &idt[consult..consult + 400.min(idt.len() - consult)];
        for needle in [
            "super::ioapic::mask(u16::from(irq))",
            "trigger_hardware_interrupt(irq)",
        ] {
            assert!(window.contains(needle), "level-mask arm missing {needle}");
        }
        assert!(
            window.find("super::ioapic::mask").unwrap()
                < window.find("trigger_hardware_interrupt(irq)").unwrap(),
            "level-line mask must precede the trigger"
        );
        let ioapic = read_anchor(IOAPIC_RS);
        assert!(
            ioapic.contains("IRQ_LINE_LEVEL") && ioapic.contains("line_is_level"),
            "IRQ_LINE_LEVEL record/consult missing"
        );
    }

    /// F-IRQ-7: #GP/#PF/bounded_stack_dump are fully emergency_write --
    /// zero serial_println! inside their bodies.
    #[test]
    fn healed_irq7_gp_pf_emergency() {
        let intr = read_anchor(INTR_RS);
        for f in [
            "fn bounded_stack_dump",
            "fn general_protection_handler",
            "fn page_fault_handler",
        ] {
            let at = intr.find(f).unwrap_or_else(|| panic!("missing {f}"));
            let body = fn_body_at(&intr, at);
            assert!(
                !body.contains("serial_println!"),
                "{f} still prints through the locked path"
            );
        }
        assert!(
            intr.contains("emergency_write_str") && intr.contains("emergency_write_hex"),
            "emergency_write path missing"
        );
    }

    /// F-IRQ-8: the non-topology TLB sender writes Level-Assert
    /// (0x0000_4000) under without_interrupts.
    #[test]
    fn healed_irq8_level_assert() {
        let tlb = read_anchor(TLB_RS);
        let f = tlb
            .find("fn send_tlb_shootdown_ipi_apic")
            .expect("non-topology sender");
        let body = fn_body_at(&tlb, f);
        for needle in ["without_interrupts", "0x0000_4000 | TLB_IPI_VECTOR"] {
            assert!(body.contains(needle), "TLB sender missing {needle}");
        }
    }

    /// F-IRQ-9: cancel the old arm, unmask, then start the new shot.
    #[test]
    fn healed_irq9_oneshot() {
        let smp = read_anchor(SMP_RS);
        let f = smp.find("fn lapic_set_oneshot").expect("set_oneshot");
        let body = fn_body_at(&smp, f);
        let count = body
            .find("lapic_write(0x380, safe_count)")
            .expect("count write");
        let unmask = body.find("lapic_write(0x320, 32);").expect("LVT unmask");
        let mask = body.find("lapic_write(0x320, 32 | (1 << 16))").expect("mask");
        let stop = body.find("lapic_write(0x380, 0)").expect("stop old count");
        assert!(mask < stop && stop < unmask && unmask < count,
            "cancel stale counts before unmasking; short new shots must not expire masked");
        let arch = read_anchor(ARCHMOD_RS);
        let arm = arch.find("lapic_set_oneshot(micros)").expect("arm");
        let store = arch
            .find("LAST_ONESHOT_US[cpu].store(micros, Ordering::Release)")
            .expect("post-arm store");
        assert!(
            arm < store,
            "LAST_ONESHOT_US must store after the arm commits"
        );
    }

    /// F-IRQ-10: configure_irq_shaped pre-masks bit 16 inside the hold
    /// before the hi->lo RTE pair; X86InterruptController::send_ipi is
    /// real (resolves LogicalCpuId, routes through send_icr_atomic).
    #[test]
    fn healed_irq10_premask_send_ipi() {
        let ioapic = read_anchor(IOAPIC_RS);
        let f = ioapic.find("fn configure_irq_shaped").expect("shaped");
        let body = fn_body_at(&ioapic, f);
        for needle in [
            "without_interrupts",
            "IOAPIC_LOCK.lock()",
            "current | (1 << 16)",
            "write_register(ioapic, high_reg, high_value)",
            "write_register(ioapic, low_reg, low_value)",
        ] {
            assert!(
                body.contains(needle),
                "configure_irq_shaped missing {needle}"
            );
        }
        let mask = body.find("current | (1 << 16)").unwrap();
        let hi = body
            .find("write_register(ioapic, high_reg, high_value)")
            .unwrap();
        assert!(mask < hi, "pre-mask must precede the hi write");
        let arch = read_anchor(ARCHMOD_RS);
        let s = arch.find("fn send_ipi").expect("send_ipi");
        let sbody = fn_body_at(&arch, s);
        for needle in [
            "LogicalCpuId::try_new",
            "send_ipi_to_logical(logical, vector)",
            "send_icr_atomic(logical.index() as u8, vector)",
        ] {
            assert!(sbody.contains(needle), "send_ipi missing {needle}");
        }
        assert!(
            !sbody.contains("not implemented") && !sbody.contains("unimplemented"),
            "send_ipi still a stub"
        );
    }

    /// Integrator heals on lane surfaces carry honest attribution:
    /// fix-w25-sched-smp comment tags on the production drifts + the
    /// tagged re-aim literal inside the fix pin itself.
    #[test]
    fn integrator_heals_honest() {
        let smp = read_anchor(SMP_RS);
        let idt = read_anchor(IDT_RS);
        let intr = read_anchor(INTR_RS);
        let fixpin = read_anchor(FIX_MOD);
        for (text, needle) in [
            (&smp, "fix-w25-sched-smp (F-SCHED-6)"),
            (&idt, "fix-w25-sched-smp (F-SCHED-4)"),
            (&idt, "yield_now_from_ipi()"),
            (&intr, "fix-w25-sched-smp (F-SCHED-5)"),
            (&fixpin, "Re-aim integrator post-#778"),
        ] {
            assert!(text.contains(needle), "attribution missing: {needle}");
        }
    }

    /// The abi-freeze gate passes at the merged tip (the lane's
    /// amendment row honestly records 2 body drifts + 1 tail drop).
    #[test]
    fn abi_freeze_gate_passed() {
        let out = Command::new("bash")
            .arg("tools/check-abi-freeze.sh")
            .current_dir(repo_root())
            .output()
            .expect("abi-freeze run");
        let txt = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "abi-freeze gate red at merged tip:\n{txt}"
        );
        assert!(
            txt.contains("amendment-backed") || txt.contains("no surface drift"),
            "abi-freeze output shape: {txt}"
        );
    }

    /// Census cells recomputed live at this tip under this pin's own
    /// conventions: TRACK-U rows (with this row), `pub mod ` decls in
    /// lib.rs (with this decl), `fn defect_` text sites under
    /// kernel/tests/r01a-host/src (with this pin's three), kernel/src
    /// wc-metric loc, and the audit's 15-file SCOPE sum.
    #[test]
    fn census_cells_live_at_merge() {
        let tracker = read_anchor(TRACKER);
        let rows = tracker.lines().filter(|l| l.starts_with("| ")).count();
        assert_eq!(rows, 1_197, "TRACK-U row census drifted"); /* Re-aim (corr-w25-fix-irq-ipi-rev): +1 END row at corr head */
        let lib = read_anchor(LIB_RS);
        let decls = lib.lines().filter(|l| l.starts_with("pub mod ")).count();
        assert_eq!(decls, 1_410, "lib.rs decl census drifted"); /* Re-aim (corr-w25-fix-irq-ipi-rev): +1 pub mod decl at corr head */
        let mut sites = 0usize;
        let mut stack = vec![repo_root().join("kernel/tests/r01a-host/src")];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map(|x| x == "rs").unwrap_or(false) {
                    let body = fs::read(&p).unwrap();
                    sites += String::from_utf8_lossy(&body).matches("fn defect_").count();
                }
            }
        }
        assert_eq!(sites, 1_318, "defect-site census drifted");
        let loc = dir_loc(&repo_root().join("kernel/src"));
        assert_eq!(loc, 171_037, "kernel/src loc census drifted"); /* Re-aim (corr-w25-fix-irq-ipi-rev): +67 loc over the three F-IIRQ heals at corr head */
        let scope: usize = [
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
        ]
        .iter()
        .map(|f| wc_loc(&read_anchor(f)))
        .sum();
        assert_eq!(scope, 26_190, "audit scope census drifted"); /* Re-aim (corr-w25-fix-irq-ipi-rev): +67 in the 15-file audit scope (interrupts/ioapic/smp/tlb heals) at corr head */
    }

    /// This review's own bookkeeping: sorted MODS admit + pair-adjacent
    /// ROWS admit + END decl, review doc + sidecar present, .gitignore
    /// brace line + unbraced twins + sidecar negation, TRACK-U END row.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            successor_admits("pub mod r_rev_w25_fix_irq_ipi;"),
            "sorted MODS admit missing"
        );
        assert!(
            successor_admits("| rev-w25-fix-irq-ipi |"),
            "ROWS admit missing"
        );
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        assert_eq!(
            idx("\"| rev-w25-fix-irq-ipi |\""),
            idx("\"| fix-irq-ipi |\"") + 1,
            "rev ROWS row not pair-adjacent after the impl row"
        );
        assert!(
            lib.contains("pub mod r_rev_w25_fix_irq_ipi;"),
            "END decl missing"
        );
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(
            last_decl == "pub mod r_rev_w25_fix_irq_ipi;" || crate::successor_admits(last_decl),
            "rev decl is not END-admitted: {last_decl}"
        );
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| rev-w25-fix-irq-ipi |"),
            "TRACK-U rev row missing"
        );
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w25-fix-irq-ipi/**/*.{log,txt}",
            "!kernel/logs/rev-w25-fix-irq-ipi/**/*.log",
            "!kernel/logs/rev-w25-fix-irq-ipi/**/*.txt",
            "!kernel/logs/solo-integration/rev-w25-fix-irq-ipi.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [REVIEW_DOC, SIDECAR, SELF_RS] {
            assert!(
                repo_root().join(path).exists(),
                "lane surface missing: {path}"
            );
        }
    }

    /// F-IIRQ-REV-1 (m): the F-IRQ-7 conversion stops at #GP/#PF/#NM --
    /// locked `serial_println!` survives in thirteen exception handlers
    /// (#DE/#DB/#BP/#OF/#BR/#UD's 22-print dump and more) plus
    /// park_faulted/unhandled_interrupt/usercopy_recovery_self_test.
    /// A synchronous fault inside a SERIAL hold (or a nested fault
    /// inside one of these prints) deadlocks with the console lock
    /// held, wedging serial output for every CPU. FIXED: zero
    /// `serial_println!` inside interrupts.rs handler bodies.
    #[test]
    fn defect_m_iirq_rev1_locked_exception_prints() {
        let intr = read_anchor(INTR_RS);
        let mut hits = Vec::new();
        for (idx, _) in intr.match_indices("serial_println!") {
            // Only macro calls inside a fn body count (comments naming
            // the macro are fine -- they carry no lock).
            let fstart = intr[..idx].rfind("fn ").unwrap_or(0);
            let fname = &intr[fstart..fstart + 120.min(intr.len() - fstart)];
            if fname.contains("handler")
                || fname.contains("park_faulted")
                || fname.contains("unhandled_interrupt")
                || fname.contains("usercopy_recovery_self_test")
            {
                hits.push(idx);
            }
        }
        assert!(
            hits.is_empty(),
            "F-IIRQ-REV-1 unhealed: {} locked serial_println! sites remain inside \
             exception handlers -- the F-IRQ-7 deadlock mechanism survives on \
             every vector except #GP/#PF/#NM: {hits:?}",
            hits.len()
        );
    }

    /// F-IIRQ-REV-2 (n): send_tlb_shootdown_ipi_apic keeps an unbounded
    /// `while ... & (1 << 12) != 0 {}` delivery spin, now inside the
    /// lane's own without_interrupts wrap -- a wedged delivery bit
    /// parks the CPU at IF=0 forever. FIXED: the spin is bounded and
    /// counted (the icr_wait_idle precedent).
    #[test]
    fn defect_n_iirq_rev2_tlb_sender_unbounded_spin() {
        let tlb = read_anchor(TLB_RS);
        let f = tlb
            .find("fn send_tlb_shootdown_ipi_apic")
            .expect("non-topology sender");
        let body = fn_body_at(&tlb, f);
        assert!(
            !body.contains("while lapic.add(0x300 / 4).read_volatile() & (1 << 12) != 0 {}"),
            "F-IIRQ-REV-2 unhealed: the non-topology TLB sender still spins \
             unbounded on the ICR delivery bit -- inside without_interrupts, so \
             a wedge parks the CPU at IF=0 forever"
        );
        assert!(
            body.contains("icr_wait_idle"),
            "F-IIRQ-REV-2 unhealed: the sender does not use the bounded \
             icr_wait_idle wait"
        );
    }

    /// F-IIRQ-REV-3 (n): IRQ_LINE_LEVEL[irq].store at ioapic.rs:182
    /// precedes the IOAPIC_LOCK + without_interrupts hold that pre-masks
    /// and rewrites the RTE -- a runtime re-shape of a live unmasked
    /// line leaves a delivery window classified under the wrong trigger
    /// shape. FIXED: the record lands inside the hold after the pre-mask.
    #[test]
    fn defect_n_iirq_rev3_line_level_before_mask() {
        let ioapic = read_anchor(IOAPIC_RS);
        let f = ioapic.find("fn configure_irq_shaped").expect("shaped");
        let body = fn_body_at(&ioapic, f);
        let store = body
            .find("IRQ_LINE_LEVEL[usize::from(irq)].store")
            .expect("level record");
        let hold = body.find("IOAPIC_LOCK.lock()").expect("hold");
        let premask = body.find("current | (1 << 16)").expect("pre-mask");
        assert!(
            store > premask && premask > hold,
            "F-IIRQ-REV-3 unhealed: IRQ_LINE_LEVEL records the new shape \
             outside the masked reprogram window (store {store} must sit \
             after the pre-mask {premask} inside the hold {hold})"
        );
    }

    /// Added-file hygiene: this lane's own authored surfaces are
    /// US-ASCII (em-dashes are written `--`).
    #[test]
    fn added_files_ascii() {
        for path in [SELF_RS, REVIEW_DOC, SIDECAR] {
            let body =
                fs::read(repo_root().join(path)).unwrap_or_else(|_| panic!("missing {path}"));
            assert!(
                body.iter().all(|b| b.is_ascii()),
                "non-ASCII byte in {path}"
            );
        }
    }
}
