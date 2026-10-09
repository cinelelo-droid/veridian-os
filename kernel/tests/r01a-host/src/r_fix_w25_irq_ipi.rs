//! FIX leg -- lane `fix-w25-irq-ipi` healing the ten OPEN findings
//! F-IRQ-1..10 of `audit-irq-ipi` (verdict 0c/3M/4m/3n, doc
//! `docs/tracku/AUDIT_IRQ_IPI.md`, merged PR #772). This lane
//! branched off the `wave1/integration` tip `624d53a4e` (the audit
//! merge itself). The `defect_irqN_*` pins in
//! `kernel/tests/r01a-host/src/r_audit_irq_ipi.rs` assert the healed
//! shapes; this module re-derives the healed states host-side plus
//! door-reachability and regression guards. Zero edits to the audit
//! pin, audit doc, or findings ledger -- `AUDIT_FINDINGS.md` rows
//! stay OPEN for the integrator to flip at merge.
//!
//! Heals (production literals re-derived in the tests below):
//!
//!  F-IRQ-1 (M) -- every thread-side `BOUND_INTERRUPTS` hold now
//!     runs inside `without_interrupts` (the ORPHANED_MSI_ROUTES
//!     precedent): 4 sites in abi.rs, 3 in syscall/mod.rs, 7 in
//!     cap/space.rs, via `let mut <name> = || { ... }` + cfg dual-arm.
//!  F-IRQ-2 (M) -- `send_icr_atomic(apic_id, vector)`: the
//!     delivery-pending spin + ICR_HI/ICR_LO pair run inside
//!     `without_interrupts`; `send_ipi_to_logical` additionally wraps
//!     the `R02BI1_FROZEN_TOPOLOGY` resolve; all post-boot senders
//!     route through it.
//!  F-IRQ-3 (M) -- `unquarantine_tlb_cpu` re-onboards an evicted live
//!     CPU (ONLINE set -> full local `mov cr3` flush -> quarantine
//!     clear); `maybe_reonboard_tlb_cpu` is the LAPIC-tick pulse.
//!  F-IRQ-4 (m) -- the bind door refuses `irq == 0` (line 0 -> vector
//!     32 = the LAPIC timer arm).
//!  F-IRQ-5 (m) -- delivery band 168..=249 and spurious 255 get real
//!     IDT gates: inert ISR -> journaled-once diagnostic via
//!     `emergency_write` -> EOI -> return.
//!  F-IRQ-6 (m) -- arrival mask applies to level lines only, via the
//!     per-line `IRQ_LINE_LEVEL` record written at RTE program time.
//!  F-IRQ-7 (m) -- #GP/#PF debug prints + fatal dumps +
//!     `bounded_stack_dump` emit through `emergency_write_*`.
//!  F-IRQ-8 (n) -- the non-topology TLB sender writes
//!     `0x0000_4000 | TLB_IPI_VECTOR` under `without_interrupts`.
//!  F-IRQ-9 (n) -- `lapic_set_oneshot` writes the initial count
//!     before the LVT unmask; `set_oneshot` stores the timestamp
//!     after the arm commits.
//!  F-IRQ-10 (n) -- `configure_irq_shaped` pre-masks the line inside
//!     the hold before the RTE hi/lo pair; `send_ipi` is a real send.
//!
//! Expected-red verbatim pins (asserted in fix_doc_discloses):
//! `write_volatile(TLB_IPI_VECTOR)` (F-IRQ-8) and the `Phase 3` stub
//! text (F-IRQ-10) are gone by construction.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_irq_ipi.rs";
    /// The fix lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "a54312721571f1b41cabfd93324c6d4afca8d442";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`624d53a4e`, the
    /// w25-audit-irq-ipi merge).
    const LANE_FORK: &str = "624d53a4e";
    const ABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SYSMOD_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const SMP_RS: &str = "kernel/src/arch/x86_64/smp.rs";
    const ARCHMOD_RS: &str = "kernel/src/arch/x86_64/mod.rs";
    const IOAPIC_RS: &str = "kernel/src/arch/x86_64/ioapic.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";
    const INTS_RS: &str = "kernel/src/arch/x86_64/interrupts.rs";
    const TIMER_RS: &str = "kernel/src/arch/x86_64/timer.rs";
    const TLB_RS: &str = "kernel/src/mm/tlb.rs";
    const FIX_DOC: &str = "docs/tracku/FIX_IRQ_IPI.md";
    const AUDIT_DOC: &str = "docs/tracku/AUDIT_IRQ_IPI.md";
    const AUDIT_PIN: &str = "kernel/tests/r01a-host/src/r_audit_irq_ipi.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/fix-irq-ipi.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "fix-irq-ipi";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// Function body from `fn <name>` to its closing `\n}\n`
    /// (bounded slice -- the same window the defect pins cut).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let f = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
        let body = &src[f..];
        let end = body.find("\n}\n").map(|i| i + 3).unwrap_or(body.len());
        &body[..end]
    }

    // === F-IRQ-1 (M): thread-side BOUND_INTERRUPTS holds are
    //        IRQ-atomic; the ISR-side take stays bare.

    /// Every thread-side acquisition wraps in `without_interrupts`
    /// through the `let mut <name> = || { ... }` + cfg dual-arm
    /// idiom: 4 holds in abi.rs (evict sweep, unbind sweep, reap
    /// snapshot, per-bound evict), 3 in syscall/mod.rs (bind-door
    /// registry hold + two SYS_IRQ_ACK consults), 7 in cap/space.rs.
    /// The hardirq-side `trigger_hardware_interrupt` take stays bare.
    #[test]
    fn fix_irq1_thread_holds_wrapped() {
        let abi = read_anchor(ABI_RS);
        let sysmod = read_anchor(SYSMOD_RS);
        let space = read_anchor(SPACE_RS);
        let wrap = "crate::arch::x86_64::interrupts::without_interrupts(&mut";
        let abi_n = abi.matches(wrap).count();
        let mod_n = sysmod.matches(wrap).count();
        let space_n = space.matches(wrap).count();
        assert!(
            abi_n >= 4,
            "abi.rs carries {abi_n} wrapped BOUND_INTERRUPTS holds (want >= 4)"
        );
        assert!(
            mod_n >= 3,
            "syscall/mod.rs carries {mod_n} wrapped holds (want >= 3)"
        );
        assert!(
            space_n >= 7,
            "cap/space.rs carries {space_n} wrapped holds (want >= 7)"
        );
        // The host harness mounts no crate::arch -- every wrap pairs
        // a #[cfg(not(target_os = "none"))] bare-call arm.
        assert!(abi.contains("#[cfg(not(target_os = \"none\"))]"));
        assert!(sysmod.contains("#[cfg(not(target_os = \"none\"))]"));
        assert!(space.contains("#[cfg(not(target_os = \"none\"))]"));
        // ISR side unchanged: bare leaf-lock take, no masking wrapper.
        let isr = fn_body(&sysmod, "pub fn trigger_hardware_interrupt");
        assert!(
            isr.contains("BOUND_INTERRUPTS.lock()") && !isr.contains("without_interrupts"),
            "trigger_hardware_interrupt must stay a bare lock take"
        );
    }

    // === F-IRQ-2 (M): the IPI send sequence is IRQ-atomic.

    /// `send_icr_atomic` wraps the delivery-pending spin + ICR_HI +
    /// ICR_LO in `without_interrupts`; `send_ipi_to_logical` wraps the
    /// topology resolve + send; the three non-topology broadcast
    /// senders route through the helper.
    #[test]
    fn fix_irq2_send_path_atomic() {
        let smp = read_anchor(SMP_RS);
        let helper = fn_body(&smp, "pub(crate) unsafe fn send_icr_atomic");
        for needle in [
            "without_interrupts",
            "lapic_write(0x310, (apic_id as u32) << 24);",
            "lapic_write(0x300, 0x0000_4000 | vector as u32);",
        ] {
            assert!(helper.contains(needle), "send_icr_atomic missing {needle}");
        }
        let send = fn_body(&smp, "pub unsafe fn send_ipi_to_logical");
        assert!(
            send.contains("without_interrupts") && send.contains("send_icr_atomic"),
            "send_ipi_to_logical must wrap resolve+send IRQ-atomically"
        );
        for (fn_name, vec) in [
            (
                "fn send_preemption_ipi",
                "send_icr_atomic(cpu_id as u8, 250)",
            ),
            (
                "fn send_vcpu_kick_ipi",
                "send_icr_atomic(cpu_id as u8, VCPU_KICK_IPI_VECTOR)",
            ),
            (
                "fn send_pull_task_ipi",
                "send_icr_atomic(cpu_id as u8, 252)",
            ),
        ] {
            let body = fn_body(&smp, fn_name);
            assert!(
                body.contains(vec),
                "{fn_name} non-topology arm does not route through send_icr_atomic"
            );
        }
    }

    // === F-IRQ-3 (M): a quarantined-but-live CPU can re-onboard.

    /// `unquarantine_tlb_cpu` sets ONLINE before its own full TLB
    /// flush (same-value `mov cr3`) and clears the quarantine bit
    /// after; `maybe_reonboard_tlb_cpu` drives it from the LAPIC tick.
    /// `mark_tlb_cpu_offline`'s record-then-clear order is unchanged.
    #[test]
    fn fix_irq3_reonboard_door() {
        let tlb = read_anchor(TLB_RS);
        let body = fn_body(&tlb, "pub fn unquarantine_tlb_cpu");
        let set = pos(body, "ONLINE_TLB_CPUS.fetch_or(bit, Ordering::AcqRel)");
        let flush = pos(body, "mov cr3");
        let clear = pos(
            body,
            "QUARANTINED_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)",
        );
        let probe = pos(
            body,
            "QUARANTINED_TLB_CPUS.load(Ordering::Acquire) & bit == 0",
        );
        assert!(
            probe < set && set < flush && flush < clear,
            "re-onboard ordering broken: probe {probe} set {set} flush {flush} clear {clear}"
        );
        // The refusal is silent-false for a CPU never quarantined.
        assert!(
            body.contains("return false"),
            "unquarantine_tlb_cpu must refuse a not-quarantined cpu"
        );
        let pulse = fn_body(&tlb, "pub fn maybe_reonboard_tlb_cpu");
        assert!(
            pulse.contains("unquarantine_tlb_cpu(current_cpu_index())"),
            "the liveness pulse does not self-reenboard"
        );
        let timer = read_anchor(TIMER_RS);
        assert!(
            timer.contains("crate::mm::tlb::maybe_reonboard_tlb_cpu()"),
            "timer_tick lost the re-onboard pulse"
        );
        // Eviction stays record-then-clear.
        let mark = fn_body(&tlb, "fn mark_tlb_cpu_offline");
        let rec = pos(mark, "QUARANTINED_TLB_CPUS.fetch_or(bit, Ordering::AcqRel)");
        let clr = pos(mark, "ONLINE_TLB_CPUS.fetch_and(!bit, Ordering::AcqRel)");
        assert!(rec < clr, "mark_tlb_cpu_offline order lost");
    }

    // === F-IRQ-4 (m): irq 0 refused.

    /// The bind door rejects `irq == 0` between the MAX bound and the
    /// badge mint; the return is u64::MAX like the sibling refusals.
    #[test]
    fn fix_irq4_zero_refused() {
        let sysmod = read_anchor(SYSMOD_RS);
        let f = sysmod
            .find("SYS_INTERRUPT_BIND => {")
            .expect("bind door drifted");
        let w = &sysmod[f..f + 6_000];
        assert!(w.contains("irq == 0"), "the bind door must refuse irq == 0");
        let max = pos(w, "irq >= crate::arch::x86_64::ioapic::MAX_IRQ_LINE");
        let zero = pos(w, "irq == 0");
        let badge = pos(w, "let badge");
        assert!(
            max < zero && zero < badge,
            "irq==0 refusal must sit between the MAX bound and the badge mint"
        );
        let refuse = &w[zero..badge];
        assert!(
            refuse.contains("u64::MAX"),
            "irq==0 refusal must return u64::MAX"
        );
    }

    // === F-IRQ-5 (m): the delivery band is gated, fail-closed.

    /// Vectors 168..=249 and 255 have present IDT gates wired to inert
    /// ISRs; the dispatch arm journals once per vector through the
    /// lock-free emergency path and EOIs. The spurious programming
    /// stays 255.
    #[test]
    fn fix_irq5_stray_band_gated() {
        let idt = read_anchor(IDT_RS);
        for stub in ["isr_168", "isr_200", "isr_249", "isr_255"] {
            assert!(idt.contains(stub), "stray stub {stub} missing");
        }
        let f = idt
            .find("168..=249 | 255 => {")
            .expect("stray dispatch arm drifted");
        let w = &idt[f..f + 2_000];
        for needle in [
            "STRAY_VECTOR_LOGGED",
            "emergency_write_str",
            "emergency_write_hex",
            "0xB0 / 4",
        ] {
            assert!(w.contains(needle), "stray arm missing {needle}");
        }
        assert!(
            idt.contains("set(168 + i, stray_stubs[i], 0)") && idt.contains("set(255, isr_255, 0)"),
            "init must wire the stray band + 255"
        );
        // The spurious vector stays 255 (the stubs cover it) -- the
        // SVR literal is preserved, not reprogrammed.
        let smp = read_anchor(SMP_RS);
        assert!(
            smp.contains("lapic_write(0xF0, spurious | (1 << 8) | 0xFF);"),
            "SVR spurious-vector programming drifted"
        );
    }

    // === F-IRQ-6 (m): arrival mask applies to level lines only.

    /// `configure_irq_shaped` records the line's trigger shape in
    /// `IRQ_LINE_LEVEL`; the 33..=151 dispatch arm masks only when
    /// `line_is_level` holds. Edge lines stay unmasked so their
    /// latched edges survive.
    #[test]
    fn fix_irq6_level_only_mask() {
        let ioapic = read_anchor(IOAPIC_RS);
        assert!(
            ioapic.contains("static IRQ_LINE_LEVEL")
                && ioapic.contains("pub fn line_is_level(irq: u16) -> bool")
                && ioapic.contains("IRQ_LINE_LEVEL[usize::from(irq)].store(shape.level as u8"),
            "ioapic lost the per-line trigger-shape record"
        );
        let idt = read_anchor(IDT_RS);
        let f = idt.find("33..=151 => {").expect("IRQ arm drifted");
        let w = &idt[f..f + 1_400];
        let guard = pos(w, "if super::ioapic::line_is_level(u16::from(irq))");
        let mask = pos(w, "let _ = super::ioapic::mask(u16::from(irq));");
        assert!(
            guard < mask,
            "the arrival mask must sit inside the line_is_level guard"
        );
        // The queue+deliver path is preserved inside the arm.
        assert!(
            w.contains("crate::syscall::trigger_hardware_interrupt(irq);"),
            "the 33..=151 arm no longer queues the delivery"
        );
    }

    // === F-IRQ-7 (m): exception-context prints are lock-free.

    /// Neither handler uses `serial_println!` anywhere in its body;
    /// `[#GP DEBUG]`/`[#PF DEBUG]` markers persist verbatim, emitted
    /// through `emergency_write_*`; `bounded_stack_dump` is lock-free
    /// too.
    #[test]
    fn fix_irq7_exception_prints_lockfree() {
        // interrupts.rs is authored CRLF -- normalize so the
        // fn-body window finds its `\n}\n` close (\r is US-ASCII;
        // the whole-file byte-ASCII gate still runs on the raw bytes).
        let ints = read_anchor(INTS_RS).replace("\r\n", "\n");
        for sig in [
            "fn general_protection_handler",
            "fn page_fault_handler",
            "fn bounded_stack_dump",
        ] {
            let body = fn_body(&ints, sig);
            assert!(
                !body.contains("serial_println!"),
                "{sig} still prints through the SERIAL lock"
            );
        }
        let gp = fn_body(&ints, "fn general_protection_handler");
        let pf = fn_body(&ints, "fn page_fault_handler");
        for (body, marker) in [(gp, "[#GP DEBUG]"), (pf, "[#PF DEBUG]")] {
            assert!(
                body.contains(marker) && body.contains("emergency_write"),
                "{marker} must persist via emergency_write"
            );
        }
        let dump = fn_body(&ints, "fn bounded_stack_dump");
        assert!(
            dump.contains("emergency_write"),
            "bounded_stack_dump must be lock-free"
        );
    }

    // === F-IRQ-8 (n): the non-topology TLB sender asserts Level.

    /// `send_tlb_shootdown_ipi_apic` writes
    /// `0x0000_4000 | TLB_IPI_VECTOR` under `without_interrupts`; the
    /// bare-vector write is gone.
    #[test]
    fn fix_irq8_level_assert() {
        let tlb = read_anchor(TLB_RS);
        let body = fn_body(&tlb, "unsafe fn send_tlb_shootdown_ipi_apic");
        assert!(
            body.contains("0x0000_4000 | TLB_IPI_VECTOR"),
            "the ICR_LO write must carry Level-Assert"
        );
        assert!(
            body.contains("without_interrupts"),
            "the send pair must run IRQ-atomic"
        );
        assert!(
            !body.contains(".write_volatile(TLB_IPI_VECTOR)"),
            "the bare-vector write survived"
        );
    }

    // === F-IRQ-9 (n): count before unmask; timestamp after the arm.

    /// `lapic_set_oneshot` programs `0x380` (initial count) before
    /// `0x320` (LVT unmask); `set_oneshot` stores `LAST_ONESHOT_US`
    /// after the arm returns.
    #[test]
    fn fix_irq9_oneshot_order() {
        let smp = read_anchor(SMP_RS);
        let body = fn_body(&smp, "pub fn lapic_set_oneshot");
        let cnt = pos(body, "lapic_write(0x380, safe_count);");
        let lvt = pos(body, "lapic_write(0x320, 32);");
        assert!(
            cnt < lvt,
            "the initial count must program before the LVT unmask"
        );
        let m = read_anchor(ARCHMOD_RS);
        let set = fn_body(&m, "fn set_oneshot");
        let arm = pos(set, "smp::lapic_set_oneshot(micros);");
        let store = pos(
            set,
            "LAST_ONESHOT_US[cpu].store(micros, Ordering::Release);",
        );
        assert!(
            arm < store,
            "the timestamp must publish after the arm commits"
        );
    }

    // === F-IRQ-10 (n): masked RTE reprogram + a real send_ipi.

    /// `configure_irq_shaped` sets RTE bit 16 (mask) inside the same
    /// hold before the hi/lo pair; `X86InterruptController::send_ipi`
    /// resolves a `LogicalCpuId` and sends through the healed atomic
    /// paths -- the Phase-3 stub is gone.
    #[test]
    fn fix_irq10_masked_rte_real_ipi() {
        let ioapic = read_anchor(IOAPIC_RS);
        let body = fn_body(&ioapic, "fn configure_irq_shaped");
        let mask = pos(body, "current | (1 << 16)");
        let hi = pos(body, "write_register(ioapic, high_reg, high_value);");
        let lo = pos(body, "write_register(ioapic, low_reg, low_value);");
        assert!(
            mask < hi && hi < lo,
            "reprogram must be mask -> hi -> lo inside the hold"
        );
        assert!(
            body.contains("IOAPIC_LOCK.lock()"),
            "the RTE reprogram dropped the IOAPIC_LOCK hold"
        );
        let m = read_anchor(ARCHMOD_RS);
        assert!(
            !m.contains("Will be implemented properly in Phase 3"),
            "send_ipi is still the silent stub"
        );
        let send = fn_body(&m, "fn send_ipi");
        for needle in [
            "LogicalCpuId::try_new",
            "u8::try_from(target_cpu)",
            "smp::send_icr_atomic",
            "send_ipi_to_logical",
        ] {
            assert!(send.contains(needle), "send_ipi missing {needle}");
        }
    }

    // === Door reachability + regression guards: the healed surface
    //        still serves every caller.

    /// The syscall doors, dispatch arms, and queue flag the heals
    /// touch are all still wired: SYS_INTERRUPT_BIND/SYS_IRQ_ACK arms,
    /// the singleton-per-line dedupe, the u64::MAX refusal shape, the
    /// PENDING_IRQ_DELIVERY_FLAG queueing, and the vector dispatch arms
    /// (timer / TLB / preempt / pull / vcpu-kick) the stray band must
    /// not shadow.
    #[test]
    fn fix_doors_and_dispatch_intact() {
        let sysmod = read_anchor(SYSMOD_RS);
        for needle in [
            "SYS_INTERRUPT_BIND => {",
            "SYS_IRQ_ACK =>",
            "bound.irq == irq",
            "u64::MAX",
        ] {
            assert!(sysmod.contains(needle), "syscall door lost {needle}");
        }
        let abi = read_anchor(ABI_RS);
        assert!(
            abi.contains("PENDING_IRQ_DELIVERY_FLAG.store(true"),
            "the delivery queue flag is gone"
        );
        assert!(
            abi.contains("fn queue_pending_irq_delivery"),
            "queue_pending_irq_delivery is gone"
        );
        let idt = read_anchor(IDT_RS);
        for needle in [
            "32 => super::timer::timer_tick()",
            "crate::mm::tlb::handle_tlb_shootdown_ipi();",
            "yield_now_from_ipi()", /* Re-aim integrator post-#778: F-SCHED-4 arm text */
            "crate::sched::scheduler::handle_pull_task_ipi();",
            "254 => {",
        ] {
            assert!(idt.contains(needle), "IDT dispatch arm lost {needle}");
        }
        // The singleton dedupe is still the sharer policy authority.
        let sysmod2 = read_anchor(SYSMOD_RS);
        let f = sysmod2
            .find("SYS_INTERRUPT_BIND => {")
            .expect("bind door drifted");
        let w = &sysmod2[f..f + 9_000];
        assert!(
            w.contains("is already bound"),
            "the singleton-per-line dedupe was dropped"
        );
    }

    /// Audit-side surfaces carry zero lane bytes: the audit pin,
    /// audit doc, and findings ledger are untouched in the lane
    /// window (the ledger's F-IRQ rows stay OPEN for the integrator).
    #[test]
    fn fix_witness_surfaces_untouched() {
        for frozen in [AUDIT_PIN, AUDIT_DOC, LEDGER] {
            assert!(
                diff_names(LANE_FORK, &[frozen]).is_empty(),
                "lane window touched frozen surface {frozen}"
            );
        }
        let audit = read_anchor(AUDIT_PIN);
        assert!(
            !audit.contains(&format!("Re-aim ({MARK}")),
            "audit pin carries this lane's re-aim tag"
        );
    }

    /// The fix doc discloses every finding's heal plus the two
    /// expected-red verbatim pins.
    #[test]
    fn fix_doc_discloses() {
        let doc = read_anchor(FIX_DOC);
        for needle in [
            "F-IRQ-1",
            "F-IRQ-2",
            "F-IRQ-3",
            "F-IRQ-4",
            "F-IRQ-5",
            "F-IRQ-6",
            "F-IRQ-7",
            "F-IRQ-8",
            "F-IRQ-9",
            "F-IRQ-10",
            "without_interrupts",
            "send_icr_atomic",
            "unquarantine_tlb_cpu",
            "IRQ_LINE_LEVEL",
            "emergency_write",
            "0x0000_4000",
            "expected-red",
        ] {
            assert!(doc.contains(needle), "FIX_IRQ_IPI.md missing {needle}");
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself). Scope: kernel/src
    /// delta is exactly the ten-file heal set; the audit pin,
    /// audit doc, and ledger stay untouched.
    #[test]
    fn fix_window_scope() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        assert!(
            merge_base_of(LANE_FORK, LANE_HEAD).starts_with(LANE_FORK),
            "frozen window endpoints no longer base-consistent"
        );
        let mut ksrc = diff_names(LANE_FORK, &["kernel/src"]);
        ksrc.sort();
        let mut want: Vec<String> = [
            ABI_RS, SYSMOD_RS, SPACE_RS, SMP_RS, ARCHMOD_RS, IOAPIC_RS, IDT_RS, INTS_RS, TIMER_RS,
            TLB_RS,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        want.sort();
        assert_eq!(
            ksrc, want,
            "kernel/src delta beyond the granted heal set: {ksrc:?}"
        );
        let mut all = diff_names(LANE_FORK, &[]);
        all.sort();
        for f in &all {
            let declared = matches!(
                f.as_str(),
                FIX_DOC | SELF_RS | LIB_RS | TRACKER | GITIGNORE | SIDECAR
            ) || f.starts_with("kernel/logs/fix-irq-ipi/")
                || want.contains(f);
            assert!(declared, "undeclared surface in lane window: {f}");
        }
    }

    /// TRACK-U END row + lib.rs admits (sorted MODS, sorted ROWS,
    /// END decl), fix doc + sidecar present, .gitignore negations,
    /// gate evidence files, and ASCII on every authored surface.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| fix-irq-ipi |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "fix-irq-ipi");
        assert!(!my_row.is_empty(), "TRACK-U fix row missing");
        assert!(my_row.is_ascii(), "the fix ledger row is non-ASCII");
        // END-appended chronologically: after the audit lane's row.
        let audit_row = tracker_row(&ledger, "audit-irq-ipi");
        assert!(!audit_row.is_empty(), "audit row missing");
        assert!(
            line_idx(&ledger, "| fix-irq-ipi |") > line_idx(&ledger, "| audit-irq-ipi |"),
            "fix row not END-appended after the audit row"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_irq_ipi;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_irq_ipi;"),
            "fix decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_irq_ipi\""), "MODS admit absent");
        assert!(lib.contains("\"| fix-irq-ipi |\""), "ROWS admit absent");
        // Sorted MODS seat: r_fix_w25_ipc_signal_wake <
        // r_fix_w25_irq_ipi < r_fix_w25_irq_kick_wedge.
        let mine = line_idx(&lib, "\"r_fix_w25_irq_ipi\"");
        let prev = line_idx(&lib, "\"r_fix_w25_ipc_signal_wake\"");
        let next = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: | fabric-hygiene | < | fix-irq-ipi | <
        // | fp-rev-1 |.
        let rprev = line_idx(&lib, "\"| fabric-hygiene |\"");
        let rmine = line_idx(&lib, "\"| fix-irq-ipi |\"");
        let rnext = line_idx(&lib, "\"| fp-rev-1 |\"");
        assert!(rprev < rmine && rmine < rnext, "ROWS insert not sorted");
        assert!(anchor_path(FIX_DOC).exists(), "fix doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        // Whole-file ASCII on every surface this lane authored
        // (TRACKER/LIB carry pre-existing non-ASCII bytes --
        // line-level there).
        for path in [SELF_RS, FIX_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_irq_ipi") || l.contains("fix-irq-ipi"))
        {
            assert!(line.is_ascii(), "non-ASCII fix line in lib.rs");
        }
        for line in ledger.lines().filter(|l| l.contains("fix-irq-ipi")) {
            assert!(line.is_ascii(), "non-ASCII fix line in TRACK-U");
        }
        // Gate logs land under kernel/logs/fix-irq-ipi/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/fix-irq-ipi/suite.txt",
            "kernel/logs/fix-irq-ipi/cargo-check.txt",
            "kernel/logs/fix-irq-ipi/cargo-check-pci.txt",
            "kernel/logs/fix-irq-ipi/abi-freeze.txt",
            "kernel/logs/fix-irq-ipi/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/fix-irq-ipi/**/*.{log,txt}",
            "!kernel/logs/fix-irq-ipi/**/*.log",
            "!kernel/logs/fix-irq-ipi/**/*.txt",
            "!kernel/logs/solo-integration/fix-irq-ipi.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
